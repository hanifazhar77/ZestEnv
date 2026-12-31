use crate::model::{
    sort_versions_latest_to_oldest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use crate::providers::fetch_github_tags;
use anyhow::Result;
use async_trait::async_trait;
use zestenv_core::{ArchKind, OsKind, TargetPlatform, VendorId};

pub struct PhpProvider;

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
        let tags = fetch_github_tags(client, "php/php-src").await?;

        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter_map(|tag| {
                let ver = tag.strip_prefix("php-")?.to_string();
                if !ver.chars().next().is_some_and(|c| c.is_ascii_digit())
                    || ver.contains("RC")
                    || ver.contains("alpha")
                    || ver.contains("beta")
                {
                    return None;
                }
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
                    release_date: None,
                    lts: false,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type,
                    terminal_command: terminal_cmd,
                })
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
        Ok(releases)
    }
}
