use crate::model::{
    sort_versions_latest_to_oldest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct JavaProvider;

#[derive(Deserialize)]
struct AdoptiumReleases {
    available_releases: Vec<u32>,
    available_lts_releases: Vec<u32>,
}

#[async_trait]
impl VendorProvider for JavaProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Java,
            display_name: "Java (Temurin JDK)".into(),
            category: VendorCategory::Runtime,
            description: "Eclipse Temurin OpenJDK builds via Adoptium API".into(),
            homepage: "https://adoptium.net".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let info: AdoptiumReleases = client
            .get("https://api.adoptium.net/v3/info/available_releases")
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
            ArchKind::X86_64 => "x64",
            ArchKind::Aarch64 => "aarch64",
        };
        let archive_type = match platform.os {
            OsKind::Windows => ArchiveType::Zip,
            _ => ArchiveType::TarGz,
        };

        let mut releases: Vec<VendorRelease> = info
            .available_releases
            .into_iter()
            .map(|major| {
                let lts = info.available_lts_releases.contains(&major);
                let url = format!(
                    "https://api.adoptium.net/v3/binary/latest/{}/ga/{}/{}/jdk/hotspot/normal/eclipse",
                    major, os_slug, arch_slug
                );
                VendorRelease {
                    version: format!("{}.0.0", major),
                    release_date: None,
                    lts,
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
