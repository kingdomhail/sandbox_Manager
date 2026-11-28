use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::models::{Environment, HyperVVm, LiveStatus, SharedFolder, VmRunState};

/// Ngăn tiến trình console tạo cửa sổ đen.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Chỉ hai tiến trình này được phép kill khi tắt Sandbox.
/// Không bao giờ truyền `vmmem` / `vmmem.exe` vào taskkill.
const SANDBOX_KILL_IMAGES: &[&str] = &["WindowsSandbox.exe", "WindowsSandboxClient.exe"];

pub fn run_hidden(program: &str, args: &[String]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not run {program}: {e}"))?;
    let stdout = decode_output(&output.stdout);
    let stderr = decode_output(&output.stderr);
    if output.status.success() {
        Ok(stdout)
    } else {
        let mut combined = String::new();
        if !stderr.trim().is_empty() {
            combined.push_str(stderr.trim());
        }
        if !stdout.trim().is_empty() {
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(stdout.trim());
        }
        if combined.is_empty() {
            combined = format!("exit code {:?}", output.status.code());
        }
        Err(format!("{program}: {combined}"))
    }
}

pub fn powershell(body: &str) -> Result<String, String> {
    let script = format!(
        "$OutputEncoding = New-Object System.Text.UTF8Encoding $false\r\n[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false\r\n{body}"
    );
    let encoded = base64_encode(&utf16_le_bytes(&script));
    run_hidden(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-EncodedCommand".to_string(),
            encoded,
        ],
    )
}

pub fn sandbox_feature_enabled() -> Result<bool, String> {
    let text = powershell(
        r#"
$feature = Get-WindowsOptionalFeature -Online -FeatureName 'Containers-DisposableClientVM'
if ($feature.State.ToString() -eq 'Enabled') { 'Enabled' } else { 'Disabled' }
"#,
    )?;
    interpret_feature_state(&text)
}

fn interpret_feature_state(text: &str) -> Result<bool, String> {
    let line = text
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or("")
        .to_ascii_lowercase();
    match line.as_str() {
        "enabled" => Ok(true),
        "disabled" => Ok(false),
        _ => Err(format!(
            "Could not read the Windows Sandbox feature state: {}",
            truncate(text, 200)
        )),
    }
}

pub fn enable_sandbox_feature() -> Result<String, String> {
    powershell(
        r#"
Enable-WindowsOptionalFeature -Online -FeatureName 'Containers-DisposableClientVM' -All -NoRestart | Out-Null
'OK'
"#,
    )
}

pub fn list_hyperv_vms() -> Result<Vec<HyperVVm>, String> {
    let text = powershell(
        r#"
$vms = @(Get-VM | ForEach-Object {
    [PSCustomObject]@{
        Name = [string]$_.Name
        State = $_.State.ToString()
        MemoryMB = [int64]($_.MemoryStartup / 1MB)
    }
})
if ($vms.Count -eq 0) { '[]' } else { $vms | ConvertTo-Json -Compress -Depth 4 }
"#,
    )?;
    parse_hyperv_list(&text)
}

pub fn poll_status() -> Result<LiveStatus, String> {
    let text = powershell(
        r#"
$sandboxRunning = $false
if (Get-Process -Name 'WindowsSandbox' -ErrorAction SilentlyContinue) { $sandboxRunning = $true }
$vms = @()
try {
    if (Get-Command Get-VM -ErrorAction SilentlyContinue) {
        $vms = @(Get-VM -ErrorAction Stop | ForEach-Object {
            [PSCustomObject]@{
                Name = [string]$_.Name
                Running = ($_.State.ToString() -eq 'Running')
            }
        })
    }
} catch {
    $vms = @()
}
[PSCustomObject]@{
    SandboxRunning = [bool]$sandboxRunning
    Vms = @($vms)
} | ConvertTo-Json -Compress -Depth 4
"#,
    )?;
    parse_live_status(&text)
}

pub fn start_hyperv(name: &str) -> Result<(), String> {
    let quoted = quote_vm_name(name)?;
    powershell(&format!("Start-VM -Name {quoted}\r\n'OK'"))?;
    Ok(())
}

pub fn stop_hyperv(name: &str) -> Result<(), String> {
    let quoted = quote_vm_name(name)?;
    powershell(&format!("Stop-VM -Name {quoted} -TurnOff -Force\r\n'OK'"))?;
    Ok(())
}

pub fn launch_sandbox(env: &Environment, folders: &[SharedFolder]) -> Result<(), String> {
    validate_github(&env.github_repo_url)?;
    for folder in folders {
        let path = Path::new(folder.host_path.trim());
        if !path.is_absolute() {
            return Err(format!("Path must be absolute: {}", folder.host_path));
        }
        if !path.is_dir() {
            return Err(format!("Folder does not exist: {}", folder.host_path));
        }
    }

    let keep = ensure_keep_dirs(env.id)?;
    let shares = plan_shares(folders);
    let base = sandbox_temp_dir(env.id);
    let bootstrap = base.join("bootstrap");
    std::fs::create_dir_all(&bootstrap)
        .map_err(|e| format!("Could not create the temporary folder: {e}"))?;
    write_ps1(&bootstrap.join("setup.ps1"), &build_setup_script(env, &shares)?)?;

    let wsb_path = base.join("config.wsb");
    let xml = build_wsb(env, &shares, &bootstrap, &keep)?;
    std::fs::write(&wsb_path, xml.as_bytes()).map_err(|e| format!("Could not write the .wsb file: {e}"))?;

    let sandbox_exe = windows_dir().join("System32").join("WindowsSandbox.exe");
    if !sandbox_exe.exists() {
        return Err(
            "WindowsSandbox.exe was not found. Enable Windows Sandbox and restart if you just turned it on."
                .into(),
        );
    }

    Command::new(&sandbox_exe)
        .arg(&wsb_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not start Windows Sandbox: {e}"))?;
    Ok(())
}

pub fn stop_sandbox(_env_id: i64) -> Result<(), String> {
    for image in SANDBOX_KILL_IMAGES {
        assert_safe_image(image);
        let _ = run_hidden(
            "taskkill.exe",
            &["/F".to_string(), "/IM".to_string(), (*image).to_string()],
        );
    }
    if sandbox_process_running()? {
        return Err(
            "Could not stop Windows Sandbox. WindowsSandbox.exe is still running.".into(),
        );
    }
    Ok(())
}

pub fn persistent_data_dir(env_id: i64) -> Result<PathBuf, String> {
    let db_path = crate::db::database_path()?;
    let parent = db_path
        .parent()
        .ok_or("Could not find the folder that contains the database")?;
    Ok(parent.join("sandbox_data").join(env_id.to_string()))
}

pub fn wipe_sandbox_data(env_id: i64) -> Result<(), String> {
    if sandbox_process_running()? {
        return Err("Stop the sandbox before deleting saved data.".into());
    }
    let root = persistent_data_dir(env_id)?;
    if root.exists() {
        std::fs::remove_dir_all(&root)
            .map_err(|e| format!("Could not delete saved data: {e}"))?;
    }
    let _ = std::fs::remove_dir_all(sandbox_temp_dir(env_id));
    Ok(())
}

pub fn sandbox_process_running() -> Result<bool, String> {
    let output = run_hidden(
        "tasklist.exe",
        &[
            "/FI".to_string(),
            "IMAGENAME eq WindowsSandbox.exe".to_string(),
            "/NH".to_string(),
        ],
    )?;
    Ok(output.to_ascii_lowercase().contains("windowssandbox.exe"))
}

fn assert_safe_image(image: &str) {
    assert!(
        SANDBOX_KILL_IMAGES.contains(&image),
        "refusing to kill a process outside the allowlist"
    );
    let lower = image.to_ascii_lowercase();
    assert!(
        !lower.contains("vmmem"),
        "refusing to kill vmmem"
    );
}

fn sandbox_temp_dir(env_id: i64) -> PathBuf {
    std::env::temp_dir().join("SandboxManager").join(env_id.to_string())
}

fn windows_dir() -> PathBuf {
    std::env::var("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows"))
}

fn write_ps1(path: &Path, content: &str) -> Result<(), String> {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend(content.as_bytes());
    std::fs::write(path, bytes).map_err(|e| format!("Could not write setup.ps1: {e}"))
}

struct KeepDirs {
    desktop: PathBuf,
    documents: PathBuf,
    downloads: PathBuf,
    chrome_profile: PathBuf,
    cache: PathBuf,
}

struct MappedShare {
    host_path: String,
    guest_name: String,
    read_only: bool,
}

fn ensure_keep_dirs(env_id: i64) -> Result<KeepDirs, String> {
    let root = persistent_data_dir(env_id)?;
    let dirs = KeepDirs {
        desktop: root.join("Desktop"),
        documents: root.join("Documents"),
        downloads: root.join("Downloads"),
        chrome_profile: root.join("ChromeProfile"),
        cache: root.join("Cache"),
    };
    for path in [
        &dirs.desktop,
        &dirs.documents,
        &dirs.downloads,
        &dirs.chrome_profile,
        &dirs.cache,
    ] {
        std::fs::create_dir_all(path)
            .map_err(|e| format!("Could not create {}: {e}", path.display()))?;
    }
    Ok(dirs)
}

fn plan_shares(folders: &[SharedFolder]) -> Vec<MappedShare> {
    let mut used = HashSet::new();
    folders
        .iter()
        .enumerate()
        .map(|(index, folder)| MappedShare {
            host_path: folder.host_path.trim().to_string(),
            guest_name: unique_folder_name(&folder.host_path, index, &mut used),
            read_only: folder.read_only,
        })
        .collect()
}

fn build_wsb(
    env: &Environment,
    shares: &[MappedShare],
    bootstrap: &Path,
    keep: &KeepDirs,
) -> Result<String, String> {
    let memory = env.memory_mb.clamp(2048, 16384);
    let mut xml = String::new();
    xml.push_str("<Configuration>\r\n");
    xml.push_str(&format!("  <VGpu>{}</VGpu>\r\n", enable_disable(env.vgpu_enabled)));
    xml.push_str("  <Networking>Enable</Networking>\r\n");
    xml.push_str(&format!(
        "  <AudioInput>{}</AudioInput>\r\n",
        enable_disable(!env.disable_av)
    ));
    xml.push_str(&format!(
        "  <VideoInput>{}</VideoInput>\r\n",
        enable_disable(!env.disable_av)
    ));
    xml.push_str(&format!(
        "  <ProtectedClient>{}</ProtectedClient>\r\n",
        enable_disable(env.protected_client)
    ));
    xml.push_str(&format!(
        "  <ClipboardRedirection>{}</ClipboardRedirection>\r\n",
        if env.disable_clipboard { "Disable" } else { "Enable" }
    ));
    xml.push_str(&format!("  <MemoryInMB>{memory}</MemoryInMB>\r\n"));
    xml.push_str("  <MappedFolders>\r\n");
    push_mapped(&mut xml, &keep.desktop, r"C:\Users\WDAGUtilityAccount\Desktop", false);
    push_mapped(&mut xml, &keep.documents, r"C:\Users\WDAGUtilityAccount\Documents", false);
    push_mapped(&mut xml, &keep.downloads, r"C:\Users\WDAGUtilityAccount\Downloads", false);
    push_mapped(
        &mut xml,
        &keep.chrome_profile,
        r"C:\Users\WDAGUtilityAccount\AppData\Local\Google",
        false,
    );
    push_mapped(&mut xml, &keep.cache, r"C:\SandboxCache", false);
    for share in shares {
        let guest = format!(r"C:\Shares\{}", share.guest_name);
        push_mapped(&mut xml, Path::new(&share.host_path), &guest, share.read_only);
    }
    push_mapped(&mut xml, bootstrap, r"C:\SandboxBootstrap", true);
    xml.push_str("  </MappedFolders>\r\n");
    xml.push_str("  <LogonCommand>\r\n");
    xml.push_str("    <Command>powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\\SandboxBootstrap\\setup.ps1</Command>\r\n");
    xml.push_str("  </LogonCommand>\r\n");
    xml.push_str("</Configuration>\r\n");
    Ok(xml)
}

fn push_mapped(xml: &mut String, host: &Path, guest: &str, read_only: bool) {
    xml.push_str("    <MappedFolder>\r\n");
    xml.push_str(&format!(
        "      <HostFolder>{}</HostFolder>\r\n",
        xml_escape(&host.display().to_string())
    ));
    xml.push_str(&format!(
        "      <SandboxFolder>{}</SandboxFolder>\r\n",
        xml_escape(guest)
    ));
    xml.push_str(&format!(
        "      <ReadOnly>{}</ReadOnly>\r\n",
        if read_only { "true" } else { "false" }
    ));
    xml.push_str("    </MappedFolder>\r\n");
}

fn build_setup_script(env: &Environment, shares: &[MappedShare]) -> Result<String, String> {
    let mut lines = vec!["$ErrorActionPreference = 'Continue'".to_string()];
    if !shares.is_empty() {
        lines.push(share_shortcut_script(shares));
    }
    if env.isolate_lan {
        lines.push(
            r#"
$ranges = @('192.168.0.0/16','10.0.0.0/8','172.16.0.0/12')
foreach ($range in $ranges) {
    $rule = "SandboxManager Block $range"
    netsh advfirewall firewall delete rule name="$rule" | Out-Null
    netsh advfirewall firewall add rule name="$rule" dir=out action=block remoteip=$range profile=any | Out-Null
}
"#
            .trim()
            .to_string(),
        );
    }
    if env.auto_install_chrome {
        lines.push(
            r#"
$live = 'C:\Program Files\Google\Chrome'
$chromeExe = Join-Path $live 'Application\chrome.exe'
$stored = 'C:\SandboxCache\ChromeApp'
$storedExe = Join-Path $stored 'Application\chrome.exe'
$installer = 'C:\SandboxCache\ChromeStandaloneSetup64.exe'
if ((Test-Path $storedExe) -and -not (Test-Path $chromeExe)) {
    New-Item -ItemType Directory -Force -Path 'C:\Program Files\Google' | Out-Null
    Copy-Item -Path $stored -Destination $live -Recurse -Force
}
if (-not (Test-Path $chromeExe)) {
    try {
        if (-not (Test-Path $installer)) {
            Invoke-WebRequest -Uri 'https://dl.google.com/chrome/install/ChromeStandaloneSetup64.exe' -OutFile $installer -UseBasicParsing
        }
        Start-Process -FilePath $installer -ArgumentList '/silent','/install' -Wait
    } catch {
        Write-Output $_
    }
}
if (Test-Path $chromeExe) {
    & robocopy $live $stored /E /NFL /NDL /NJH /NJS /nc /ns /np | Out-Null
    $lnkPath = Join-Path $env:USERPROFILE 'Desktop\Google Chrome.lnk'
    if (-not (Test-Path $lnkPath)) {
        $shell = New-Object -ComObject WScript.Shell
        $lnk = $shell.CreateShortcut($lnkPath)
        $lnk.TargetPath = $chromeExe
        $lnk.Save()
    }
}
"#
            .trim()
            .to_string(),
        );
    }
    let repo = env.github_repo_url.trim();
    if !repo.is_empty() {
        let urls = github_zip_urls(repo)?;
        let url_list = urls
            .iter()
            .map(|url| ps_quote(url))
            .collect::<Vec<_>>()
            .join(", ");
        let folder = repo_folder_name(repo);
        lines.push(format!(
            r#"
$dest = Join-Path $env:USERPROFILE 'Desktop\{folder}'
$existing = @()
if (Test-Path -LiteralPath $dest) {{
    $existing = @(Get-ChildItem -LiteralPath $dest -Force -ErrorAction SilentlyContinue)
}}
if ($existing.Count -eq 0) {{
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $zip = 'C:\SandboxCache\repo.zip'
    $urls = @({url_list})
    foreach ($u in $urls) {{
        try {{
            Invoke-WebRequest -Uri $u -OutFile $zip -UseBasicParsing
            Expand-Archive -Path $zip -DestinationPath $dest -Force
            break
        }} catch {{
            Write-Output $_
        }}
    }}
}}
"#
        ));
    }
    if lines.len() == 1 {
        lines.push("Write-Output 'SandboxManager ready'".to_string());
    }
    Ok(lines.join("\r\n"))
}

fn share_shortcut_script(shares: &[MappedShare]) -> String {
    let mut script = String::from("$shell = New-Object -ComObject WScript.Shell\r\n");
    for share in shares {
        let target = ps_quote(&format!(r"C:\Shares\{}", share.guest_name));
        let lnk = ps_quote(&format!(
            r"C:\Users\WDAGUtilityAccount\Desktop\{}.lnk",
            share.guest_name
        ));
        script.push_str(&format!(
            "if (-not (Test-Path -LiteralPath {lnk})) {{\r\n  $sc = $shell.CreateShortcut({lnk})\r\n  $sc.TargetPath = {target}\r\n  $sc.Save()\r\n}}\r\n"
        ));
    }
    script
}

fn validate_github(url: &str) -> Result<(), String> {
    if url.trim().is_empty() {
        return Ok(());
    }
    github_zip_urls(url.trim()).map(|_| ())
}

fn github_zip_urls(url: &str) -> Result<Vec<String>, String> {
    let trimmed = url.trim().trim_end_matches('/');
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("GitHub link must start with http:// or https://".into());
    }
    if trimmed.chars().any(|c| c.is_control() || matches!(c, '\'' | '"' | '`' | '$')) {
        return Err("GitHub link contains an unsupported character".into());
    }
    let without_git = trimmed.trim_end_matches(".git");
    if let Some((base, branch)) = without_git.split_once("/tree/") {
        let branch = branch.split(['/', '?', '#']).next().unwrap_or(branch);
        if branch.is_empty() {
            return Err("GitHub branch is not valid".into());
        }
        return Ok(vec![format!(
            "{}/archive/refs/heads/{}.zip",
            base.trim_end_matches('/'),
            branch
        )]);
    }
    let base = without_git.trim_end_matches('/');
    Ok(vec![
        format!("{base}/archive/refs/heads/main.zip"),
        format!("{base}/archive/refs/heads/master.zip"),
    ])
}

fn repo_folder_name(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let base = trimmed.split("/tree/").next().unwrap_or(trimmed);
    let name = base.rsplit('/').next().unwrap_or("repo");
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean.is_empty() { "repo".to_string() } else { clean }
}

fn enable_disable(enabled: bool) -> &'static str {
    if enabled { "Enable" } else { "Disable" }
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sanitize_folder(path: &str, index: usize) -> String {
    let raw = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']).to_string();
    if clean.is_empty() || clean.eq_ignore_ascii_case("bootstrap") {
        format!("folder{}", index + 1)
    } else {
        clean
    }
}

fn unique_folder_name(path: &str, index: usize, used: &mut HashSet<String>) -> String {
    let base = sanitize_folder(path, index);
    let mut name = base.clone();
    let mut n = 2u32;
    while used.contains(&name.to_lowercase()) {
        name = format!("{base}-{n}");
        n += 1;
    }
    used.insert(name.to_lowercase());
    name
}

fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn quote_vm_name(name: &str) -> Result<String, String> {
    if name.trim().is_empty() || name.chars().any(|c| c.is_control()) {
        return Err("Hyper-V virtual machine name is not valid".into());
    }
    Ok(ps_quote(name))
}

fn parse_hyperv_list(text: &str) -> Result<Vec<HyperVVm>, String> {
    let json = extract_json(text);
    if json.is_empty() {
        return Ok(Vec::new());
    }
    let value: Value = serde_json::from_str(json).map_err(|e| {
        format!("Could not read Hyper-V JSON: {e}. Data: {}", truncate(json, 300))
    })?;
    Ok(values_of(&value).into_iter().filter_map(vm_from_value).collect())
}

fn parse_live_status(text: &str) -> Result<LiveStatus, String> {
    let json = extract_json(text);
    let value: Value = serde_json::from_str(json).map_err(|e| {
        format!("Could not read status: {e}. Data: {}", truncate(json, 300))
    })?;
    let sandbox_running = value
        .get("SandboxRunning")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let vms = value
        .get("Vms")
        .map(values_of)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let name = item.get("Name")?.as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let running = match item.get("Running")? {
                Value::Bool(v) => *v,
                Value::String(s) => s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("Running"),
                _ => false,
            };
            Some(VmRunState { name, running })
        })
        .collect();
    Ok(LiveStatus { sandbox_running, vms })
}

fn vm_from_value(value: &Value) -> Option<HyperVVm> {
    let name = value.get("Name")?.as_str()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let state = value
        .get("State")
        .and_then(Value::as_str)
        .unwrap_or("Off")
        .to_string();
    let memory_mb = value.get("MemoryMB").map(json_i64).unwrap_or(0).max(0);
    Some(HyperVVm { name, state, memory_mb })
}

fn values_of(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![value],
        Value::Null => Vec::new(),
        _ => Vec::new(),
    }
}

fn json_i64(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_u64().map(|v| v as i64))
            .or_else(|| number.as_f64().map(|v| v as i64))
            .unwrap_or(0),
        Value::String(text) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn extract_json(text: &str) -> &str {
    let text = text.trim().trim_start_matches('\u{feff}');
    let Some(start) = text.find(['{', '[']) else {
        return "";
    };
    let slice = &text[start..];
    let end = slice.rfind(['}', ']']).map(|index| index + 1).unwrap_or(slice.len());
    &slice[..end]
}

fn truncate(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn decode_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        return String::from_utf16_lossy(&utf16_units(&bytes[2..])).trim_start_matches('\u{feff}').to_string();
    }
    let sample = bytes.iter().take(32).copied().collect::<Vec<_>>();
    let odd_zeros = sample.iter().skip(1).step_by(2).all(|byte| *byte == 0);
    if sample.len() >= 4 && odd_zeros && sample.iter().step_by(2).any(|byte| *byte != 0) {
        return String::from_utf16_lossy(&utf16_units(bytes));
    }
    String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string()
}

fn utf16_units(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks(2)
        .filter_map(|chunk| {
            if chunk.len() == 2 {
                Some(u16::from_le_bytes([chunk[0], chunk[1]]))
            } else {
                None
            }
        })
        .collect()
}

fn utf16_le_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut index = 0;
    while index + 3 <= data.len() {
        let n = ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8) | (data[index + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        index += 3;
    }
    match data.len() - index {
        1 => {
            let n = (data[index] as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"h"), "aA==");
        assert_eq!(base64_encode(b"he"), "aGU=");
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
    }

    #[test]
    fn decodes_utf16_bom() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "OK".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_output(&bytes), "OK");
    }

    #[test]
    fn github_main_and_branch() {
        let urls = github_zip_urls("https://github.com/rust-lang/cargo.git").unwrap();
        assert_eq!(urls[0], "https://github.com/rust-lang/cargo/archive/refs/heads/main.zip");
        assert_eq!(urls[1], "https://github.com/rust-lang/cargo/archive/refs/heads/master.zip");
        let branch = github_zip_urls("https://github.com/rust-lang/cargo/tree/dev").unwrap();
        assert_eq!(branch, vec!["https://github.com/rust-lang/cargo/archive/refs/heads/dev.zip".to_string()]);
    }

    #[test]
    fn xml_escapes_paths() {
        assert_eq!(xml_escape(r#"C:\A & B"<C>"#), r"C:\A &amp; B&quot;&lt;C&gt;");
    }

    #[test]
    fn kill_allowlist_excludes_vmmem() {
        assert!(!SANDBOX_KILL_IMAGES.iter().any(|name| name.to_ascii_lowercase().contains("vmmem")));
        assert_eq!(SANDBOX_KILL_IMAGES.len(), 2);
    }

    #[test]
    fn feature_state_does_not_treat_disabled_as_enabled() {
        assert!(!interpret_feature_state("Disabled\r\n").unwrap());
        assert!(interpret_feature_state("Enabled").unwrap());
        assert!(interpret_feature_state("something else").is_err());
    }

    #[test]
    fn parses_single_object_or_array() {
        let one = parse_hyperv_list(r#"{"Name":"Win11","State":"Running","MemoryMB":4096}"#).unwrap();
        assert_eq!(one.len(), 1);
        assert!(one[0].is_running());
        let many = parse_hyperv_list(
            r#"[{"Name":"A","State":"Off","MemoryMB":2048},{"Name":"B","State":"Running","MemoryMB":8192.0}]"#,
        )
        .unwrap();
        assert_eq!(many.len(), 2);
        assert!(!many[0].is_running());
        assert_eq!(many[1].memory_mb, 8192);
    }
}
