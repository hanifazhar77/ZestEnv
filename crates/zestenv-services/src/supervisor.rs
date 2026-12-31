use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, RwLock};
use zestenv_core::{LaragonLayout, VendorId, ZestEnvConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub vendor: VendorId,
    pub running: bool,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceLogLine {
    pub vendor: VendorId,
    pub stream: String, // "stdout" | "stderr"
    pub line: String,
}

pub struct ServiceSupervisor {
    processes: Arc<RwLock<HashMap<VendorId, Child>>>,
    logs: Arc<RwLock<HashMap<VendorId, Vec<String>>>>,
    log_tx: broadcast::Sender<ServiceLogLine>,
}

impl ServiceSupervisor {
    pub fn new() -> Self {
        let (log_tx, _) = broadcast::channel(512);
        Self {
            processes: Arc::new(RwLock::new(HashMap::new())),
            logs: Arc::new(RwLock::new(HashMap::new())),
            log_tx,
        }
    }

    pub fn subscribe_logs(&self) -> broadcast::Receiver<ServiceLogLine> {
        self.log_tx.subscribe()
    }

    pub fn is_port_available(port: u16) -> bool {
        TcpListener::bind(("127.0.0.1", port)).is_ok()
    }

    pub fn binary_names_for(vendor: VendorId) -> Vec<String> {
        let raw: Vec<&str> = match vendor {
            VendorId::Mysql => vec!["mysqld", "mysql"],
            VendorId::Mariadb => vec!["mariadbd", "mysqld", "mariadb"],
            VendorId::Postgresql => vec!["postgres", "pg_ctl"],
            VendorId::Redis => vec!["redis-server", "valkey-server"],
            VendorId::Apache => vec!["httpd", "apache2"],
            _ => vec![vendor.dir_name()],
        };
        raw.into_iter()
            .map(|name| {
                if cfg!(windows) {
                    format!("{}.exe", name)
                } else {
                    name.to_string()
                }
            })
            .collect()
    }

    pub fn resolve_binary_path(layout: &LaragonLayout, vendor: VendorId, version: &str) -> Option<PathBuf> {
        let base = layout.vendor_version_dir(vendor, version);
        for exe_name in Self::binary_names_for(vendor) {
            let candidates = [
                base.join("bin").join(&exe_name),
                base.join("sbin").join(&exe_name),
                base.join(&exe_name),
            ];
            if let Some(found) = candidates.into_iter().find(|p| p.exists()) {
                return Some(found);
            }
        }
        None
    }

    fn find_on_system_path(vendor: VendorId) -> Option<PathBuf> {
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            for exe_name in Self::binary_names_for(vendor) {
                let candidate = dir.join(&exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// Builds a PATH environment variable prepending all active vendor `bin/` directories.
    pub fn build_isolated_path(layout: &LaragonLayout, config: &ZestEnvConfig) -> String {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for (vendor, version) in &config.active_versions {
            let vdir = layout.vendor_version_dir(*vendor, version);
            if vdir.join("bin").exists() {
                dirs.push(vdir.join("bin"));
            }
            if vdir.exists() {
                dirs.push(vdir);
            }
        }
        let sep = if cfg!(windows) { ";" } else { ":" };
        let existing = std::env::var("PATH").unwrap_or_default();
        let mut joined: Vec<String> = dirs.into_iter().map(|p| p.to_string_lossy().to_string()).collect();
        if !existing.is_empty() {
            joined.push(existing);
        }
        joined.join(sep)
    }

    pub async fn start_service(
        &self,
        layout: &LaragonLayout,
        config: &ZestEnvConfig,
        vendor: VendorId,
        args: Vec<String>,
    ) -> anyhow::Result<ServiceStatus> {
        let installed = layout.list_installed_versions(vendor).unwrap_or_default();
        let active_version = config
            .active_versions
            .get(&vendor)
            .cloned()
            .or_else(|| installed.last().cloned());

        let (bin, version_label) = if let Some(ref ver) = active_version {
            if let Some(p) = Self::resolve_binary_path(layout, vendor, ver) {
                (p, ver.clone())
            } else if let Some(sys_p) = Self::find_on_system_path(vendor) {
                (sys_p, format!("{} (system)", ver))
            } else {
                return Err(anyhow::anyhow!(
                    "Binary {} {} tidak ditemukan di {}. Silakan install ulang di tab Vendors (API).",
                    vendor,
                    ver,
                    layout.vendor_version_dir(vendor, ver).display()
                ));
            }
        } else if let Some(sys_p) = Self::find_on_system_path(vendor) {
            (sys_p, "system".to_string())
        } else {
            return Err(anyhow::anyhow!(
                "Belum ada versi {} yang terinstall/aktif. Silakan install di tab Vendors (API) terlebih dahulu.",
                vendor
            ));
        };

        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .env("PATH", Self::build_isolated_path(layout, config))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn()?;
        let pid = child.id();

        if let Some(stdout) = child.stdout.take() {
            let tx = self.log_tx.clone();
            let logs = self.logs.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let mut guard = logs.write().await;
                    let buf = guard.entry(vendor).or_default();
                    buf.push(line.clone());
                    if buf.len() > 500 {
                        buf.drain(0..100);
                    }
                    let _ = tx.send(ServiceLogLine {
                        vendor,
                        stream: "stdout".into(),
                        line,
                    });
                }
            });
        }

        if let Some(stderr) = child.stderr.take() {
            let tx = self.log_tx.clone();
            let logs = self.logs.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let mut guard = logs.write().await;
                    let buf = guard.entry(vendor).or_default();
                    buf.push(line.clone());
                    if buf.len() > 500 {
                        buf.drain(0..100);
                    }
                    let _ = tx.send(ServiceLogLine {
                        vendor,
                        stream: "stderr".into(),
                        line,
                    });
                }
            });
        }

        self.processes.write().await.insert(vendor, child);

        Ok(ServiceStatus {
            vendor,
            running: true,
            pid,
            port: None,
            version: Some(version_label),
        })
    }

    pub async fn stop_service(&self, vendor: VendorId) -> anyhow::Result<()> {
        if let Some(mut child) = self.processes.write().await.remove(&vendor) {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> anyhow::Result<()> {
        let keys: Vec<VendorId> = self.processes.read().await.keys().copied().collect();
        for k in keys {
            self.stop_service(k).await?;
        }
        Ok(())
    }

    pub async fn list_statuses(&self, config: &ZestEnvConfig) -> Vec<ServiceStatus> {
        let mut procs = self.processes.write().await;
        let managed = [
            (VendorId::Nginx, Some(config.ports.http)),
            (VendorId::Apache, Some(config.ports.http)),
            (VendorId::Caddy, Some(config.ports.http)),
            (VendorId::Mysql, Some(config.ports.mysql)),
            (VendorId::Mariadb, Some(config.ports.mariadb)),
            (VendorId::Postgresql, Some(config.ports.postgresql)),
            (VendorId::Redis, Some(config.ports.redis)),
            (VendorId::Mailpit, Some(config.ports.mailpit_http)),
            (VendorId::Minio, Some(config.ports.minio_api)),
        ];

        let mut statuses = Vec::new();
        for (vendor, port) in managed {
            let (running, pid) = if let Some(child) = procs.get_mut(&vendor) {
                match child.try_wait() {
                    Ok(None) => (true, child.id()),
                    _ => (false, None),
                }
            } else {
                (false, None)
            };
            statuses.push(ServiceStatus {
                vendor,
                running,
                pid,
                port,
                version: config.active_versions.get(&vendor).cloned(),
            });
        }
        statuses
    }

    pub async fn get_logs(&self, vendor: VendorId) -> Vec<String> {
        self.logs
            .read()
            .await
            .get(&vendor)
            .cloned()
            .unwrap_or_default()
    }
}

impl Default for ServiceSupervisor {
    fn default() -> Self {
        Self::new()
    }
}
