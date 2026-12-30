use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::{Child, Command};
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteServerProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_key_path: Option<String>,
    pub remote_project_path: String,
    pub remote_env_file: String,
    pub linked_bruno_collection: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteConnectionStatus {
    pub server_id: String,
    pub reachable: bool,
    pub hostname: Option<String>,
    pub os_info: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelInfo {
    pub id: String,
    pub server_id: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub active: bool,
}

pub struct RemoteServerManager {
    tunnels: Arc<RwLock<HashMap<String, (TunnelInfo, Child)>>>,
}

impl RemoteServerManager {
    pub fn new() -> Self {
        Self {
            tunnels: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn load_profiles(usr_dir: &Path) -> Result<Vec<RemoteServerProfile>> {
        let path = usr_dir.join("servers.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let raw = std::fs::read_to_string(&path)?;
        let list: Vec<RemoteServerProfile> = serde_json::from_str(&raw)?;
        Ok(list)
    }

    pub fn save_profiles(usr_dir: &Path, profiles: &[RemoteServerProfile]) -> Result<()> {
        std::fs::create_dir_all(usr_dir)?;
        let path = usr_dir.join("servers.json");
        let json = serde_json::to_string_pretty(profiles)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    fn base_ssh_args(profile: &RemoteServerProfile) -> Vec<String> {
        let mut args = vec![
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-o".to_string(),
            "ConnectTimeout=6".to_string(),
            "-p".to_string(),
            profile.port.to_string(),
        ];
        if let Some(key) = &profile.ssh_key_path {
            if !key.trim().is_empty() {
                args.push("-i".to_string());
                args.push(key.clone());
            }
        }
        args.push(format!("{}@{}", profile.username, profile.host));
        args
    }

    pub async fn test_connection(&self, profile: &RemoteServerProfile) -> RemoteConnectionStatus {
        let mut args = Self::base_ssh_args(profile);
        args.push("hostname && uname -sr".to_string());

        match Command::new("ssh").args(&args).output().await {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut lines = text.lines();
                let hostname = lines.next().map(|s| s.trim().to_string());
                let os_info = lines.next().map(|s| s.trim().to_string());
                RemoteConnectionStatus {
                    server_id: profile.id.clone(),
                    reachable: true,
                    hostname,
                    os_info,
                    error: None,
                }
            }
            Ok(out) => RemoteConnectionStatus {
                server_id: profile.id.clone(),
                reachable: false,
                hostname: None,
                os_info: None,
                error: Some(String::from_utf8_lossy(&out.stderr).trim().to_string()),
            },
            Err(e) => RemoteConnectionStatus {
                server_id: profile.id.clone(),
                reachable: false,
                hostname: None,
                os_info: None,
                error: Some(e.to_string()),
            },
        }
    }

    pub async fn pull_remote_env(
        &self,
        profile: &RemoteServerProfile,
    ) -> Result<HashMap<String, String>> {
        let remote_path = format!(
            "{}/{}",
            profile.remote_project_path.trim_end_matches('/'),
            profile.remote_env_file.trim_start_matches('/')
        );
        let mut args = Self::base_ssh_args(profile);
        args.push(format!("cat '{}'", remote_path.replace('\'', "'\\''")));

        let out = Command::new("ssh")
            .args(&args)
            .output()
            .await
            .context("Failed to execute ssh")?;
        if !out.status.success() {
            return Err(anyhow!(
                "Failed to read remote env {}: {}",
                remote_path,
                String::from_utf8_lossy(&out.stderr)
            ));
        }

        let content = String::from_utf8_lossy(&out.stdout);
        Ok(parse_dotenv(&content))
    }

    pub async fn start_tunnel(
        &self,
        profile: &RemoteServerProfile,
        local_port: u16,
        remote_host: String,
        remote_port: u16,
    ) -> Result<TunnelInfo> {
        let mut args = vec![
            "-N".to_string(),
            "-o".to_string(),
            "ExitOnForwardFailure=yes".to_string(),
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-p".to_string(),
            profile.port.to_string(),
            "-L".to_string(),
            format!("127.0.0.1:{}:{}:{}", local_port, remote_host, remote_port),
        ];
        if let Some(key) = &profile.ssh_key_path {
            if !key.trim().is_empty() {
                args.push("-i".to_string());
                args.push(key.clone());
            }
        }
        args.push(format!("{}@{}", profile.username, profile.host));

        let child = Command::new("ssh")
            .args(&args)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to start SSH tunnel")?;

        let id = Uuid::new_v4().to_string();
        let info = TunnelInfo {
            id: id.clone(),
            server_id: profile.id.clone(),
            local_port,
            remote_host,
            remote_port,
            active: true,
        };

        self.tunnels.write().await.insert(id, (info.clone(), child));
        Ok(info)
    }

    pub async fn stop_tunnel(&self, tunnel_id: &str) -> Result<()> {
        if let Some((_, mut child)) = self.tunnels.write().await.remove(tunnel_id) {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        Ok(())
    }

    pub async fn list_tunnels(&self) -> Vec<TunnelInfo> {
        let mut guard = self.tunnels.write().await;
        let mut result = Vec::new();
        for (info, child) in guard.values_mut() {
            let active = matches!(child.try_wait(), Ok(None));
            let mut copy = info.clone();
            copy.active = active;
            result.push(copy);
        }
        result
    }
}

impl Default for RemoteServerManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn parse_dotenv(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            map.insert(k.trim().to_string(), val);
        }
    }
    map
}

/// Formats environment variables as a Bruno `environments/<name>.bru` file.
pub fn render_bruno_env_file(vars: &HashMap<String, String>) -> String {
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort();
    let mut out = String::from("vars {\n");
    for k in keys {
        if let Some(v) = vars.get(k) {
            out.push_str(&format!("  {}: {}\n", k, v));
        }
    }
    out.push_str("}\n");
    out
}
