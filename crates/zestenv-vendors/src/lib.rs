pub mod cache;
pub mod downloader;
pub mod model;
pub mod provider;
pub mod providers;

pub use cache::{VendorCache, VendorSyncProgress};
pub use downloader::{download_and_install, resolve_terminal_install_command};
pub use model::{
    compare_versions, sort_versions_latest_to_oldest, sort_versions_oldest_to_latest,
    ArchiveType, DownloadProgress, VendorCategory, VendorMetadata, VendorRelease,
};
pub use provider::{VendorProvider, VendorRegistry};

#[cfg(test)]
mod tests {
    use super::*;
    use zestenv_core::{ArchKind, LaragonLayout, OsKind, TargetPlatform, VendorId};

    #[test]
    fn test_sort_versions_latest_to_oldest() {
        let mut releases = vec![
            VendorRelease {
                version: "22.11.0".into(),
                release_date: None,
                lts: true,
                eol: false,
                download_url: None,
                checksum_sha256: None,
                archive_type: ArchiveType::TarGz,
                terminal_command: None,
            },
            VendorRelease {
                version: "0.10.48".into(),
                release_date: None,
                lts: false,
                eol: true,
                download_url: None,
                checksum_sha256: None,
                archive_type: ArchiveType::TarGz,
                terminal_command: None,
            },
            VendorRelease {
                version: "18.20.4".into(),
                release_date: None,
                lts: true,
                eol: false,
                download_url: None,
                checksum_sha256: None,
                archive_type: ArchiveType::TarGz,
                terminal_command: None,
            },
        ];

        sort_versions_latest_to_oldest(&mut releases);
        let ordered: Vec<&str> = releases.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(ordered, vec!["22.11.0", "18.20.4", "0.10.48"]);
    }

    #[test]
    fn test_registry_has_all_17_vendors() {
        let reg = VendorRegistry::new();
        assert_eq!(reg.list_vendors().len(), 17);
    }

    #[test]
    fn test_terminal_install_command_generation() {
        let layout = LaragonLayout::new("/tmp/zestenv-test");
        let rel = VendorRelease {
            version: "22.0.0".into(),
            release_date: None,
            lts: true,
            eol: false,
            download_url: Some("https://nodejs.org/dist/v22.0.0/node-v22.0.0-linux-x64.tar.xz".into()),
            checksum_sha256: None,
            archive_type: ArchiveType::TarXz,
            terminal_command: None,
        };
        let cmd = resolve_terminal_install_command(
            &layout,
            VendorId::Nodejs,
            &rel,
            TargetPlatform {
                os: OsKind::Linux,
                arch: ArchKind::X86_64,
            },
        )
        .unwrap();
        assert!(cmd.contains("tar -xJ"));
        assert!(cmd.contains("nodejs-22.0.0"));
    }

    #[test]
    fn test_vendor_cache_roundtrip() {
        let tmp = tempfile::TempDir::new().unwrap();
        let cache_path = tmp.path().join("vendor-cache.json");
        let mut cache = VendorCache::default();
        cache.versions.insert(
            VendorId::Nodejs,
            vec![VendorRelease {
                version: "22.11.0".into(),
                release_date: Some("2024-10-29".into()),
                lts: true,
                eol: false,
                download_url: None,
                checksum_sha256: None,
                archive_type: ArchiveType::TarXz,
                terminal_command: None,
            }],
        );
        cache.save(&cache_path).unwrap();

        let loaded = VendorCache::load(&cache_path);
        assert_eq!(loaded.versions.get(&VendorId::Nodejs).unwrap().len(), 1);
        assert!(!loaded.is_complete_for_all_vendors());
    }
}
