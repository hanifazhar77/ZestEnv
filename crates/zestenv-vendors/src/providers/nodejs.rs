use crate::model::{
    sort_versions_latest_to_oldest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct NodejsProvider;

#[derive(Deserialize)]
struct NodeDistEntry {
    version: String,
    date: String,
    #[serde(default)]
    lts: serde_json::Value,
}

#[async_trait]
impl VendorProvider for NodejsProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Nodejs,
            display_name: "Node.js".into(),
            category: VendorCategory::Runtime,
            description: "JavaScript runtime built on Chrome's V8 engine".into(),
            homepage: "https://nodejs.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let entries: Vec<NodeDistEntry> = client
            .get("https://nodejs.org/dist/index.json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let (os_slug, arch_slug, ext, archive_type) = match (platform.os, platform.arch) {
            (OsKind::Windows, ArchKind::X86_64) => ("win", "x64", "zip", ArchiveType::Zip),
            (OsKind::Windows, ArchKind::Aarch64) => ("win", "arm64", "zip", ArchiveType::Zip),
            (OsKind::MacOs, ArchKind::X86_64) => ("darwin", "x64", "tar.gz", ArchiveType::TarGz),
            (OsKind::MacOs, ArchKind::Aarch64) => ("darwin", "arm64", "tar.gz", ArchiveType::TarGz),
            (OsKind::Linux, ArchKind::X86_64) => ("linux", "x64", "tar.xz", ArchiveType::TarXz),
            (OsKind::Linux, ArchKind::Aarch64) => ("linux", "arm64", "tar.xz", ArchiveType::TarXz),
        };

        let mut releases: Vec<VendorRelease> = entries
            .into_iter()
            .map(|e| {
                let ver = e.version.trim_start_matches('v').to_string();
                let is_lts = match &e.lts {
                    serde_json::Value::Bool(b) => *b,
                    serde_json::Value::String(_) => true,
                    _ => false,
                };
                let url = format!(
                    "https://nodejs.org/dist/{v}/node-{v}-{os}-{arch}.{ext}",
                    v = e.version,
                    os = os_slug,
                    arch = arch_slug,
                    ext = ext
                );
                VendorRelease {
                    version: ver,
                    release_date: Some(e.date),
                    lts: is_lts,
                    eol: false,
                    download_url: Some(url),
                    checksum_sha256: None,
                    archive_type,
                    terminal_command: None,
                }
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
        Ok(releases)
    }
}
