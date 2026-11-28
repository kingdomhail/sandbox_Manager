use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnvType {
    #[serde(rename = "SANDBOX")]
    Sandbox,
    #[serde(rename = "HYPERV")]
    HyperV,
}

impl EnvType {
    pub fn parse(value: &str) -> Self {
        if value.eq_ignore_ascii_case("HYPERV") {
            Self::HyperV
        } else {
            Self::Sandbox
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sandbox => "Sandbox",
            Self::HyperV => "Hyper-V",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    pub id: i64,
    pub name: String,
    pub env_type: EnvType,
    pub hyperv_vm_name: Option<String>,
    pub description: String,
    pub memory_mb: i64,
    pub vgpu_enabled: bool,
    pub isolate_lan: bool,
    pub disable_clipboard: bool,
    pub protected_client: bool,
    pub disable_av: bool,
    pub auto_install_chrome: bool,
    pub github_repo_url: String,
    pub run_count: i64,
    pub last_run_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedFolder {
    pub id: i64,
    pub env_id: i64,
    pub host_path: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionLog {
    pub id: i64,
    pub env_id: i64,
    pub action: String,
    pub details: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HyperVVm {
    pub name: String,
    pub state: String,
    pub memory_mb: i64,
}

impl HyperVVm {
    pub fn is_running(&self) -> bool {
        self.state.eq_ignore_ascii_case("Running")
    }
}

#[derive(Debug, Clone)]
pub struct VmRunState {
    pub name: String,
    pub running: bool,
}

#[derive(Debug, Clone)]
pub struct LiveStatus {
    pub sandbox_running: bool,
    pub vms: Vec<VmRunState>,
}
