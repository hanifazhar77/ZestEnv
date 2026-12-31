use crate::model::{
    sort_versions_latest_to_oldest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct GolangProvider;

#[derive(Deserialize)]
struct GoRelease {
    version: String,
    stable: bool,
    files: Vec<GoFile>,
}

#[derive(Deserialize)]
struct GoFile {
    filename: String,
    os: String,
    arch: String,
    sha256: String,
    kind: String,
}

#[async_trait]
impl VendorProvider for GolangProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Go,
            display_name: "Go".into(),
            category: VendorCategory::Runtime,
            description: "The Go programming language".into(),
            homepage: "https://go.dev".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let entries: Vec<GoRelease> = client
            .get("https://go.dev/dl/?mode=json&include=all")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let target_os = match platform.os {
            OsKind::Windows => "windows",
            OsKind::MacOs => "darwin",
            OsKind::Linux => "linux",
        };
        let target_arch = match platform.arch {
            ArchKind::X86_64 => "amd64",
            ArchKind::Aarch64 => "arm64",
        };

        let mut releases = Vec::new();
        for entry in entries {
            let ver = entry.version.trim_start_matches("go").to_string();
            let matching_file = entry
                .files
                .into_iter()
                .find(|f| f.kind == "archive" && f.os == target_os && f.arch == target_arch);

            let (download_url, checksum, archive_type) = if let Some(f) = matching_file {
                let at = if f.filename.ends_with(".zip") {
                    ArchiveType::Zip
                } else {
                    ArchiveType::TarGz
                };
                (
                    Some(format!("https://go.dev/dl/{}", f.filename)),
                    Some(f.sha256),
                    at,
                )
            } else {
                (None, None, ArchiveType::TarGz)
            };

            releases.push(VendorRelease {
                version: ver,
                release_date: None,
                lts: entry.stable,
                eol: false,
                download_url,
                checksum_sha256: checksum,
                archive_type,
                terminal_command: None,
            });
        }

        sort_versions_latest_to_oldest(&mut releases);
        Ok(releases)
    }
}
