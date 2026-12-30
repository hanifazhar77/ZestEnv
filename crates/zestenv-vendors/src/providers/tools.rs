use crate::model::{
    sort_versions_oldest_to_latest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

#[derive(Deserialize)]
struct EolCycle {
    latest: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(default)]
    eol: serde_json::Value,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    published_at: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub struct RubyProvider;

#[async_trait]
impl VendorProvider for RubyProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Ruby,
            display_name: "Ruby".into(),
            category: VendorCategory::Runtime,
            description: "Dynamic, open source programming language".into(),
            homepage: "https://www.ruby-lang.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles: Vec<EolCycle> = client
            .get("https://endoflife.date/api/ruby.json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        Some(format!(
                            "https://github.com/oneclick/rubyinstaller2/releases/download/RubyInstaller-{}-1/rubyinstaller-{}-1-x64.7z",
                            ver, ver
                        )),
                        ArchiveType::TerminalArchive,
                        Some(format!("mise install ruby@{}", ver)),
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("mise install ruby@{}", ver)),
                    ),
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: false,
                    eol: matches!(&c.eol, serde_json::Value::Bool(true)),
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct RustProvider;

#[async_trait]
impl VendorProvider for RustProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Rust,
            display_name: "Rust".into(),
            category: VendorCategory::Runtime,
            description: "Rust toolchain via official rust-lang releases".into(),
            homepage: "https://www.rust-lang.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        _platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        #[derive(Deserialize)]
        struct GhTag {
            name: String,
        }
        let tags: Vec<GhTag> = client
            .get("https://api.github.com/repos/rust-lang/rust/tags?per_page=100")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter(|t| t.name.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .map(|t| VendorRelease {
                version: t.name.clone(),
                release_date: None,
                lts: false,
                eol: false,
                download_url: None,
                checksum_sha256: None,
                archive_type: ArchiveType::TerminalArchive,
                terminal_command: Some(format!("rustup toolchain install {}", t.name)),
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct ComposerProvider;

#[async_trait]
impl VendorProvider for ComposerProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Composer,
            display_name: "Composer".into(),
            category: VendorCategory::Tool,
            description: "Dependency Manager for PHP".into(),
            homepage: "https://getcomposer.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        _platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        #[derive(Deserialize)]
        struct ComposerVersions {
            stable: Vec<ComposerEntry>,
        }
        #[derive(Deserialize)]
        struct ComposerEntry {
            version: String,
            path: String,
        }
        let data: ComposerVersions = client
            .get("https://getcomposer.org/versions")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = data
            .stable
            .into_iter()
            .map(|e| VendorRelease {
                version: e.version,
                release_date: None,
                lts: true,
                eol: false,
                download_url: Some(format!("https://getcomposer.org{}", e.path)),
                checksum_sha256: None,
                archive_type: ArchiveType::Binary,
                terminal_command: None,
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct MailpitProvider;

#[async_trait]
impl VendorProvider for MailpitProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Mailpit,
            display_name: "Mailpit".into(),
            category: VendorCategory::Tool,
            description: "Email & SMTP testing tool with web UI".into(),
            homepage: "https://mailpit.axllent.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let gh: Vec<GhRelease> = client
            .get("https://api.github.com/repos/axllent/mailpit/releases?per_page=100")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let os_slug = match platform.os {
            OsKind::Windows => "windows",
            OsKind::MacOs => "darwin",
            OsKind::Linux => "linux",
        };
        let arch_slug = match platform.arch {
            ArchKind::X86_64 => "amd64",
            ArchKind::Aarch64 => "arm64",
        };

        let mut releases: Vec<VendorRelease> = gh
            .into_iter()
            .map(|r| {
                let ver = r.tag_name.trim_start_matches('v').to_string();
                let asset = r
                    .assets
                    .into_iter()
                    .find(|a| a.name.contains(os_slug) && a.name.contains(arch_slug));
                let at = if platform.os == OsKind::Windows {
                    ArchiveType::Zip
                } else {
                    ArchiveType::TarGz
                };
                VendorRelease {
                    version: ver,
                    release_date: r.published_at,
                    lts: false,
                    eol: false,
                    download_url: asset.map(|a| a.browser_download_url),
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: None,
                }
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct MinioProvider;

#[async_trait]
impl VendorProvider for MinioProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Minio,
            display_name: "MinIO".into(),
            category: VendorCategory::Tool,
            description: "High-performance S3-compatible object storage".into(),
            homepage: "https://min.io".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let gh: Vec<GhRelease> = client
            .get("https://api.github.com/repos/minio/minio/releases?per_page=50")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let (os_slug, arch_slug, ext) = match (platform.os, platform.arch) {
            (OsKind::Windows, _) => ("windows", "amd64", ".exe"),
            (OsKind::MacOs, ArchKind::X86_64) => ("darwin", "amd64", ""),
            (OsKind::MacOs, ArchKind::Aarch64) => ("darwin", "arm64", ""),
            (OsKind::Linux, ArchKind::X86_64) => ("linux", "amd64", ""),
            (OsKind::Linux, ArchKind::Aarch64) => ("linux", "arm64", ""),
        };

        let mut releases: Vec<VendorRelease> = gh
            .into_iter()
            .map(|r| {
                let ver = r.tag_name.clone();
                let url = format!(
                    "https://dl.min.io/server/minio/release/{}-{}/archive/minio.{}{}",
                    os_slug, arch_slug, ver, ext
                );
                VendorRelease {
                    version: ver,
                    release_date: r.published_at,
                    lts: false,
                    eol: false,
                    download_url: Some(url),
                    checksum_sha256: None,
                    archive_type: ArchiveType::Binary,
                    terminal_command: None,
                }
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}
