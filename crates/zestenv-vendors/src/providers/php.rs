use crate::model::{
    sort_versions_oldest_to_latest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct PhpProvider;

#[derive(Deserialize)]
struct PhpCycle {
    latest: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(default)]
    eol: serde_json::Value,
}

#[async_trait]
impl VendorProvider for PhpProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Php,
            display_name: "PHP".into(),
            category: VendorCategory::Runtime,
            description: "Popular general-purpose scripting language for web development".into(),
            homepage: "https://www.php.net".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles: Vec<PhpCycle> = client
            .get("https://endoflife.date/api/php.json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let is_eol = matches!(&c.eol, serde_json::Value::Bool(true));
                let (url, archive_type, terminal_cmd) = match (platform.os, platform.arch) {
                    (OsKind::Windows, ArchKind::X86_64) => (
                        Some(format!(
                            "https://windows.php.net/downloads/releases/archives/php-{}-nts-Win32-vs16-x64.zip",
                            ver
                        )),
                        ArchiveType::Zip,
                        None,
                    ),
                    (OsKind::Linux, ArchKind::X86_64) => (
                        Some(format!(
                            "https://dl.static-php.dev/static-php-cli/common/php-{}-cli-linux-x86_64.tar.gz",
                            ver
                        )),
                        ArchiveType::TarGz,
                        None,
                    ),
                    (OsKind::Linux, ArchKind::Aarch64) => (
                        Some(format!(
                            "https://dl.static-php.dev/static-php-cli/common/php-{}-cli-linux-aarch64.tar.gz",
                            ver
                        )),
                        ArchiveType::TarGz,
                        None,
                    ),
                    (OsKind::MacOs, ArchKind::Aarch64) => (
                        Some(format!(
                            "https://dl.static-php.dev/static-php-cli/common/php-{}-cli-macos-aarch64.tar.gz",
                            ver
                        )),
                        ArchiveType::TarGz,
                        None,
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("mise install php@{}", ver)),
                    ),
                };

                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: false,
                    eol: is_eol,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type,
                    terminal_command: terminal_cmd,
                })
            })
            .collect();

        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}
