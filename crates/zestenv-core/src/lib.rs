pub mod config;
pub mod hosts;
pub mod layout;
pub mod platform;
pub mod ssl;

pub use config::{PortConfig, ZestEnvConfig};
pub use layout::LaragonLayout;
pub use platform::{ArchKind, OsKind, TargetPlatform, VendorId};

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_laragon_layout_init_and_discovery() {
        let tmp = TempDir::new().unwrap();
        let layout = LaragonLayout::new(tmp.path());
        layout.init_directories().unwrap();

        assert!(layout.bin_root().exists());
        assert!(layout.etc_dir().exists());
        assert!(layout.usr_dir().exists());
        assert!(layout.www_dir().exists());
        assert!(layout.data_dir().exists());
        assert!(layout.tmp_dir().exists());
        assert!(layout.vendor_dir(VendorId::Php).exists());
        assert!(layout.vendor_dir(VendorId::Nodejs).exists());

        // Simulate installed vendor
        let php_dir = layout.vendor_version_dir(VendorId::Php, "8.3.14");
        std::fs::create_dir_all(&php_dir).unwrap();
        let versions = layout.list_installed_versions(VendorId::Php).unwrap();
        assert_eq!(versions, vec!["8.3.14".to_string()]);

        // Simulate www project
        std::fs::create_dir_all(layout.www_dir().join("myapp")).unwrap();
        let projects = layout.discover_www_projects().unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].0, "myapp");
    }

    #[test]
    fn test_hosts_render_idempotent() {
        let base = "127.0.0.1 localhost\n";
        let first = hosts::render_hosts_content(base, &["myapp.test".into(), "api.test".into()]);
        assert!(first.contains("127.0.0.1\tmyapp.test"));
        assert!(first.contains("127.0.0.1\tapi.test"));

        let second = hosts::render_hosts_content(&first, &["only.test".into()]);
        assert!(!second.contains("myapp.test"));
        assert!(second.contains("only.test"));
    }

    #[test]
    fn test_ssl_generation() {
        let tmp = TempDir::new().unwrap();
        let cert = ssl::ensure_local_ssl(tmp.path(), "test").unwrap();
        assert!(std::path::Path::new(&cert.cert_pem_path).exists());
        assert!(std::path::Path::new(&cert.key_pem_path).exists());
    }
}
