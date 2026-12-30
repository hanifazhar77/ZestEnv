use crate::model::{
    sort_versions_oldest_to_latest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct PythonProvider;

#[derive(Deserialize)]
struct EndOfLifeCycle {
    #[serde(rename = "latest")]
    latest: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(default)]
    eol: serde_json::Value,
    #[serde(default)]
    lts: serde_json::Value,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[async_trait]
impl VendorProvider for PythonProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Python,
            display_name: "Python".into(),
            category: VendorCategory::Runtime,
            description: "Python portable standalone builds".into(),
            homepage: "https://www.python.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles: Vec<EndOfLifeCycle> = client
            .get("https://endoflife.date/api/python.json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        // Also fetch latest portable standalone release assets from astral-sh/python-build-standalone
        let latest_assets: Vec<GhAsset> = match client
            .get("https://api.github.com/repos/astral-sh/python-build-standalone/releases/latest")
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                resp.json::<GhRelease>().await.map(|r| r.assets).unwrap_or_default()
            }
            _ => Vec::new(),
        };

        let target_triple = match (platform.os, platform.arch) {
            (OsKind::Windows, ArchKind::X86_64) => "x86_64-pc-windows-msvc",
            (OsKind::Windows, ArchKind::Aarch64) => "aarch64-pc-windows-msvc",
            (OsKind::MacOs, ArchKind::X86_64) => "x86_64-apple-darwin",
            (OsKind::MacOs, ArchKind::Aarch64) => "aarch64-apple-darwin",
            (OsKind::Linux, ArchKind::X86_64) => "x86_64-unknown-linux-gnu",
            (OsKind::Linux, ArchKind::Aarch64) => "aarch64-unknown-linux-gnu",
        };

        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let prefix = format!("cpython-{}+", ver);
                let matched_asset = latest_assets.iter().find(|a| {
                    a.name.starts_with(&prefix)
                        && a.name.contains(target_triple)
                        && a.name.contains("install_only.tar.gz")
                });
                let is_eol = match &c.eol {
                    serde_json::Value::Bool(b) => *b,
                    serde_json::Value::String(_) => false,
                    _ => false,
                };
                let is_lts = matches!(&c.lts, serde_json::Value::Bool(true));
                let terminal_cmd = if matched_asset.is_none() {
                    Some(format!("mise install python@{} || uv python install {}", ver, ver))
                } else {
                    None
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: is_lts,
                    eol: is_eol,
                    download_url: matched_asset.map(|a| a.browser_download_url.clone()),
                    checksum_sha256: None,
                    archive_type: if matched_asset.is_some() {
                        ArchiveType::TarGz
                    } else {
                        ArchiveType::TerminalArchive
                    },
                    terminal_command: terminal_cmd,
                })
            })
            .collect();

        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}
