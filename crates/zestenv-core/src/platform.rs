use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsKind {
    Windows,
    MacOs,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchKind {
    X86_64,
    Aarch64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetPlatform {
    pub os: OsKind,
    pub arch: ArchKind,
}

impl TargetPlatform {
    pub fn current() -> Self {
        let os = match std::env::consts::OS {
            "windows" => OsKind::Windows,
            "macos" => OsKind::MacOs,
            _ => OsKind::Linux,
        };
        let arch = match std::env::consts::ARCH {
            "aarch64" | "arm64" => ArchKind::Aarch64,
            _ => ArchKind::X86_64,
        };
        Self { os, arch }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum VendorId {
    Php,
    Nodejs,
    Python,
    Go,
    Rust,
    Ruby,
    Java,
    Nginx,
    Apache,
    Caddy,
    Mysql,
    Mariadb,
    Postgresql,
    Redis,
    Composer,
    Mailpit,
    Minio,
}

impl VendorId {
    pub fn all() -> &'static [VendorId] {
        &[
            VendorId::Php,
            VendorId::Nodejs,
            VendorId::Python,
            VendorId::Go,
            VendorId::Rust,
            VendorId::Ruby,
            VendorId::Java,
            VendorId::Nginx,
            VendorId::Apache,
            VendorId::Caddy,
            VendorId::Mysql,
            VendorId::Mariadb,
            VendorId::Postgresql,
            VendorId::Redis,
            VendorId::Composer,
            VendorId::Mailpit,
            VendorId::Minio,
        ]
    }

    pub fn dir_name(&self) -> &'static str {
        match self {
            VendorId::Php => "php",
            VendorId::Nodejs => "nodejs",
            VendorId::Python => "python",
            VendorId::Go => "go",
            VendorId::Rust => "rust",
            VendorId::Ruby => "ruby",
            VendorId::Java => "java",
            VendorId::Nginx => "nginx",
            VendorId::Apache => "apache",
            VendorId::Caddy => "caddy",
            VendorId::Mysql => "mysql",
            VendorId::Mariadb => "mariadb",
            VendorId::Postgresql => "postgresql",
            VendorId::Redis => "redis",
            VendorId::Composer => "composer",
            VendorId::Mailpit => "mailpit",
            VendorId::Minio => "minio",
        }
    }
}

impl fmt::Display for VendorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.dir_name())
    }
}
