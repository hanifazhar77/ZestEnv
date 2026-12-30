pub mod remote;
pub mod supervisor;
pub mod terminal;
pub mod vhost;

pub use remote::{
    parse_dotenv, render_bruno_env_file, RemoteConnectionStatus, RemoteServerManager,
    RemoteServerProfile, TunnelInfo,
};
pub use supervisor::{ServiceLogLine, ServiceStatus, ServiceSupervisor};
pub use terminal::{TerminalManager, TerminalOutputEvent};
pub use vhost::{sync_virtual_hosts, VirtualHost};

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use zestenv_core::{LaragonLayout, ZestEnvConfig};

    #[test]
    fn test_sync_virtual_hosts() {
        let tmp = TempDir::new().unwrap();
        let layout = LaragonLayout::new(tmp.path());
        layout.init_directories().unwrap();
        std::fs::create_dir_all(layout.www_dir().join("blog/public")).unwrap();

        let cfg = ZestEnvConfig::default();
        let vhosts = sync_virtual_hosts(&layout, &cfg).unwrap();
        assert_eq!(vhosts.len(), 1);
        assert_eq!(vhosts[0].domain, "blog.test");
        assert!(layout.nginx_sites_dir().join("blog.test.conf").exists());
        assert!(layout.caddy_dir().join("Caddyfile").exists());
    }

    #[test]
    fn test_remote_dotenv_and_bruno_sync() {
        let env_raw = "# Server config\nAPP_ENV=production\nAPI_URL=\"https://api.prod.example.com\"\n";
        let parsed = parse_dotenv(env_raw);
        assert_eq!(parsed.get("APP_ENV").map(String::as_str), Some("production"));
        assert_eq!(
            parsed.get("API_URL").map(String::as_str),
            Some("https://api.prod.example.com")
        );

        let bru = render_bruno_env_file(&parsed);
        assert!(bru.contains("vars {"));
        assert!(bru.contains("API_URL: https://api.prod.example.com"));
    }

    #[test]
    fn test_remote_profile_persistence() {
        let tmp = TempDir::new().unwrap();
        let profile = RemoteServerProfile {
            id: "srv-1".into(),
            name: "Staging VPS".into(),
            host: "10.0.0.5".into(),
            port: 22,
            username: "deploy".into(),
            ssh_key_path: None,
            remote_project_path: "/var/www/app".into(),
            remote_env_file: ".env".into(),
            linked_bruno_collection: None,
        };
        RemoteServerManager::save_profiles(tmp.path(), &[profile]).unwrap();
        let loaded = RemoteServerManager::load_profiles(tmp.path()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Staging VPS");
    }
}
