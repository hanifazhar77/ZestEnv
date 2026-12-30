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

pub struct NginxProvider;

#[async_trait]
impl VendorProvider for NginxProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Nginx,
            display_name: "Nginx".into(),
            category: VendorCategory::WebServer,
            description: "High-performance HTTP & reverse proxy server".into(),
            homepage: "https://nginx.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles: Vec<EolCycle> = client
            .get("https://endoflife.date/api/nginx.json")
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
                        Some(format!("https://nginx.org/download/nginx-{}.zip", ver)),
                        ArchiveType::Zip,
                        None,
                    ),
                    _ => (
                        Some(format!("https://nginx.org/download/nginx-{}.tar.gz", ver)),
                        ArchiveType::TarGz,
                        Some(format!("mise install nginx@{} || docker pull nginx:{}", ver, ver)),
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

pub struct ApacheProvider;

#[async_trait]
impl VendorProvider for ApacheProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Apache,
            display_name: "Apache HTTP Server".into(),
            category: VendorCategory::WebServer,
            description: "Apache httpd web server".into(),
            homepage: "https://httpd.apache.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        _platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles: Vec<EolCycle> = client
            .get("https://endoflife.date/api/apache.json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                Some(VendorRelease {
                    version: ver.clone(),
                    release_date: c.release_date,
                    lts: false,
                    eol: matches!(&c.eol, serde_json::Value::Bool(true)),
                    download_url: Some(format!(
                        "https://archive.apache.org/dist/httpd/httpd-{}.tar.gz",
                        ver
                    )),
                    checksum_sha256: None,
                    archive_type: ArchiveType::TarGz,
                    terminal_command: Some(format!("docker pull httpd:{}", ver)),
                })
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct CaddyProvider;

#[async_trait]
impl VendorProvider for CaddyProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Caddy,
            display_name: "Caddy".into(),
            category: VendorCategory::WebServer,
            description: "Fast, multi-platform web server with automatic HTTPS".into(),
            homepage: "https://caddyserver.com".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let gh: Vec<GhRelease> = client
            .get("https://api.github.com/repos/caddyserver/caddy/releases?per_page=100")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let os_slug = match platform.os {
            OsKind::Windows => "windows",
            OsKind::MacOs => "mac",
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
                let asset = r.assets.into_iter().find(|a| {
                    a.name.contains(os_slug)
                        && a.name.contains(arch_slug)
                        && (a.name.ends_with(".tar.gz") || a.name.ends_with(".zip"))
                });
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
