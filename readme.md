# Sandbox Manager

Windows desktop app for managing **Windows Sandbox** profiles and **Hyper-V** virtual machines. The interface is Rust (`eframe` / `egui`). Profiles, shared folders, and session history are stored in SQLite next to the executable. There is no Node.js, React, or WebView inside the desktop app.

A separate Next.js site in [`client/`](client) is the public introduction page: [sandbox-manager-xi.vercel.app](https://sandbox-manager-xi.vercel.app/).

Source and Windows builds: [github.com/kingdomhail/sandbox_Manager](https://github.com/kingdomhail/sandbox_Manager). Release executables are attached to [GitHub Releases](https://github.com/kingdomhail/sandbox_Manager/releases).

## What it does

The window is a master-detail layout.

- The header shows whether Windows Sandbox is enabled, and can turn that optional feature on. It also syncs Hyper-V and creates a new Sandbox profile.
- The left column lists profiles, filters them (All, Sandbox, Hyper-V), and polls Running / Stopped about every 3 seconds.
- The right column edits the selected profile: name, description, RAM, security options, shared folders, and the 10 most recent start/stop logs.

**Start** launches the selected environment. **Stop** shuts it down and keeps saved data. **Delete saved data** and **Delete profile** are the only actions that remove Sandbox files kept by this app.

### Windows Sandbox

Starting a profile writes a `.wsb` file and launches `WindowsSandbox.exe`. Options stored on the profile:

- Memory from 2048 MB to 16384 MB
- LAN isolation: outbound firewall rules for `192.168.0.0/16`, `10.0.0.0/8`, and `172.16.0.0/12` (internet stays available)
- Clipboard lock, Protected Client, microphone/camera off, vGPU
- Optional silent Google Chrome install
- Optional GitHub repository download onto the Sandbox desktop (skipped on later launches if that folder already has files)

Stopping a Sandbox kills only `WindowsSandbox.exe` and `WindowsSandboxClient.exe`. It never kills `vmmem`.

Windows Sandbox itself discards the guest system disk when it closes. This app keeps a host folder so the parts you care about survive:

`sandbox_data/<profile-id>/` next to the executable

| Folder | Kept across Stop |
| --- | --- |
| `Desktop` | Desktop files, Chrome shortcut, downloaded repo |
| `Documents` | Documents |
| `Downloads` | Downloads |
| `ChromeProfile` | Chrome user data |
| `Cache` | Chrome installer and a copy of the Chrome program files, restored on the next launch |

Those directories are removed only by **Delete saved data** or **Delete profile**. Firewall rules live inside the guest, so they are applied again on each launch.

### Hyper-V

**Sync Hyper-V** imports machines from `Get-VM`. **Start** calls `Start-VM`. **Stop** calls `Stop-VM -TurnOff`. Deleting a profile removes the SQLite row only. The app does not call `Remove-VM`.

Sandbox-only controls (RAM slider, security checkboxes, shared folders) are read-only for Hyper-V rows.

## Data files

Created beside the executable:

- `sandbox_manager.db` — `environments`, `shared_folders`, `session_logs` (`PRAGMA foreign_keys = ON`)
- `sandbox_data/<id>/` — persisted Sandbox files described above

## Requirements

- 64-bit Windows 10 or Windows 11
- [Rust](https://rustup.rs/) with the MSVC toolchain
- Windows SDK (`rc.exe`), used by `build.rs` to embed an `requireAdministrator` manifest

The built `.exe` asks for administrator rights on every launch. PowerShell, `cmd`, `taskkill`, and `tasklist` are started with `CREATE_NO_WINDOW` so they do not flash a console.

Windows Sandbox and Hyper-V are optional Windows features. The app can enable Sandbox; a reboot may be required before it is usable.

## Build locally

Debug build:

```powershell
cargo build
```

Output: `target\debug\sandbox-manager.exe`

Release build (`lto`, `strip`, `opt-level = "z"`):

```powershell
cargo build --release
```

Output: `target\release\sandbox-manager.exe`

Run it (Windows will show a UAC prompt):

```powershell
cargo run --release
```

## GitHub Actions

[`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml) builds the release executable on `windows-latest` for [kingdomhail/sandbox_Manager](https://github.com/kingdomhail/sandbox_Manager).

- On every push to `main` or `master`, on pull requests, and when run manually, the workflow uploads `sandbox-manager.exe` as the artifact `sandbox-manager-windows`.
- Download it from the Actions run: **Artifacts** → `sandbox-manager-windows`. Runs are listed at [Actions](https://github.com/kingdomhail/sandbox_Manager/actions).
- Pushing a tag such as `v0.1.0` also attaches that exe to a [GitHub Release](https://github.com/kingdomhail/sandbox_Manager/releases).

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## Introduction site (Vercel)

The public page is [https://sandbox-manager-xi.vercel.app/](https://sandbox-manager-xi.vercel.app/). Source for that page lives in [`client/`](client) (Next.js, English). It does not ship inside the desktop executable.

From that folder:

```powershell
cd client
npm install
npm run dev
```

Production check:

```powershell
npm run build
```

On Vercel, import this repository and set **Root Directory** to `client`. Framework preset: Next.js. No environment variables are required.

## Layout

| Path | Role |
| --- | --- |
| `src/main.rs` | Window, Vietnamese-capable system font, light theme |
| `src/ui.rs` | Layout and actions |
| `src/db.rs` | SQLite |
| `src/system.rs` | Hidden Windows commands, `.wsb` files, persisted Sandbox data |
| `src/models.rs` | Data types |
| `client/` | Next.js introduction site |
| `.github/workflows/build-windows.yml` | Windows release build |
