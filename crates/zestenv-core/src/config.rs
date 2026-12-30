use crate::layout::LaragonLayout;
use crate::platform::VendorId;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortConfig {
    pub http: u16,
    pub https: u16,
    pub mysql: u16,
    pub mariadb: u16,
    pub postgresql: u16,
    pub redis: u16,
    pub mailpit_smtp: u16,
    pub mailpit_http: u16,
    pub minio_api: u16,
    pub minio_console: u16,
}

impl Default for PortConfig {
    fn default() -> Self {
        Self {
            http: 8080,
            https: 8443,
            mysql: 3306,
            mariadb: 3307,
            postgresql: 5432,
            redis: 6379,
            mailpit_smtp: 1025,
            mailpit_http: 8025,
            minio_api: 9000,
            minio_console: 9001,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZestEnvConfig {
    pub root_dir: String,
    pub domain_suffix: String,
    pub auto_virtual_hosts: bool,
    pub auto_ssl: bool,
    pub active_versions: HashMap<VendorId, String>,
    pub ports: PortConfig,
    pub preferred_webserver: VendorId,
    pub theme: String,
}

impl Default for ZestEnvConfig {
    fn default() -> Self {
        Self {
            root_dir: LaragonLayout::default_root().to_string_lossy().to_string(),
            domain_suffix: "test".to_string(),
            auto_virtual_hosts: true,
            auto_ssl: true,
            active_versions: HashMap::new(),
            ports: PortConfig::default(),
            preferred_webserver: VendorId::Nginx,
            theme: "dark".to_string(),
        }
    }
}

impl ZestEnvConfig {
    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let content = std::fs::read_to_string(path)
                .with_context(|| format!("Failed to read config: {}", path.display()))?;
            let cfg: Self = toml::from_str(&content)
                .with_context(|| format!("Failed to parse config TOML: {}", path.display()))?;
            Ok(cfg)
        } else {
            let cfg = Self::default();
            cfg.save(path)?;
            Ok(cfg)
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)
            .with_context(|| format!("Failed to write config: {}", path.display()))?;
        Ok(())
    }
}
