use crate::platform::{OsKind, TargetPlatform, VendorId};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaragonLayout {
    pub root: PathBuf,
}

impl LaragonLayout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn default_root() -> PathBuf {
        match TargetPlatform::current().os {
            OsKind::Windows => PathBuf::from(r"C:\zestenv"),
            OsKind::MacOs | OsKind::Linux => dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("zestenv"),
        }
    }

    pub fn bin_root(&self) -> PathBuf {
        self.root.join("bin")
    }

    pub fn vendor_dir(&self, vendor: VendorId) -> PathBuf {
        self.bin_root().join(vendor.dir_name())
    }

    pub fn vendor_version_dir(&self, vendor: VendorId, version: &str) -> PathBuf {
        self.vendor_dir(vendor)
            .join(format!("{}-{}", vendor.dir_name(), version))
    }

    pub fn etc_dir(&self) -> PathBuf {
        self.root.join("etc")
    }

    pub fn ssl_dir(&self) -> PathBuf {
        self.etc_dir().join("ssl")
    }

    pub fn nginx_sites_dir(&self) -> PathBuf {
        self.etc_dir().join("nginx").join("sites-enabled")
    }

    pub fn apache_sites_dir(&self) -> PathBuf {
        self.etc_dir().join("apache2").join("sites-enabled")
    }

    pub fn caddy_dir(&self) -> PathBuf {
        self.etc_dir().join("caddy")
    }

    pub fn usr_dir(&self) -> PathBuf {
        self.root.join("usr")
    }

    pub fn config_file(&self) -> PathBuf {
        self.usr_dir().join("zestenv.toml")
    }

    pub fn sites_file(&self) -> PathBuf {
        self.usr_dir().join("sites.json")
    }

    pub fn vendor_cache_file(&self) -> PathBuf {
        self.usr_dir().join("vendor-cache.json")
    }

    pub fn www_dir(&self) -> PathBuf {
        self.root.join("www")
    }

    pub fn data_dir(&self) -> PathBuf {
        self.root.join("data")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.root.join("tmp")
    }

    pub fn collections_dir(&self) -> PathBuf {
        self.root.join("collections")
    }

    /// Initializes the complete Laragon-compatible folder hierarchy.
    pub fn init_directories(&self) -> Result<()> {
        let base_dirs = [
            self.bin_root(),
            self.etc_dir(),
            self.ssl_dir(),
            self.nginx_sites_dir(),
            self.apache_sites_dir(),
            self.caddy_dir(),
            self.etc_dir().join("php"),
            self.etc_dir().join("templates"),
            self.usr_dir(),
            self.www_dir(),
            self.data_dir(),
            self.data_dir().join("mysql"),
            self.data_dir().join("mariadb"),
            self.data_dir().join("postgresql"),
            self.data_dir().join("redis"),
            self.data_dir().join("minio"),
            self.tmp_dir(),
            self.tmp_dir().join("downloads"),
            self.tmp_dir().join("logs"),
            self.tmp_dir().join("pids"),
            self.collections_dir(),
        ];

        for dir in &base_dirs {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Failed to create directory: {}", dir.display()))?;
        }

        for vendor in VendorId::all() {
            let vdir = self.vendor_dir(*vendor);
            std::fs::create_dir_all(&vdir)
                .with_context(|| format!("Failed to create vendor dir: {}", vdir.display()))?;
        }

        Ok(())
    }

    /// Lists installed versions for a given vendor inside `bin/<vendor>/`.
    pub fn list_installed_versions(&self, vendor: VendorId) -> Result<Vec<String>> {
        let dir = self.vendor_dir(vendor);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let prefix = format!("{}-", vendor.dir_name());
        let mut versions = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    let ver = name.strip_prefix(&prefix).unwrap_or(name).to_string();
                    versions.push(ver);
                }
            }
        }
        versions.sort();
        Ok(versions)
    }

    /// Scans `www/` for project directories.
    pub fn discover_www_projects(&self) -> Result<Vec<(String, PathBuf)>> {
        let www = self.www_dir();
        if !www.exists() {
            return Ok(Vec::new());
        }
        let mut projects = Vec::new();
        for entry in std::fs::read_dir(www)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    if !name.starts_with('.') {
                        projects.push((name.to_string(), entry.path()));
                    }
                }
            }
        }
        projects.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(projects)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}
