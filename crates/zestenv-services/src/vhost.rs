use serde::{Deserialize, Serialize};
use std::path::Path;
use zestenv_core::{LaragonLayout, ZestEnvConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualHost {
    pub project_name: String,
    pub domain: String,
    pub root_path: String,
    pub ssl_enabled: bool,
}

/// Scans `www/` and generates Nginx & Caddy virtual host configs in `etc/`.
pub fn sync_virtual_hosts(
    layout: &LaragonLayout,
    config: &ZestEnvConfig,
) -> anyhow::Result<Vec<VirtualHost>> {
    let projects = layout.discover_www_projects()?;
    let mut vhosts = Vec::new();
    let mut caddy_blocks = Vec::new();

    std::fs::create_dir_all(layout.nginx_sites_dir())?;
    std::fs::create_dir_all(layout.caddy_dir())?;

    for (name, path) in projects {
        let domain = format!("{}.{}", name, config.domain_suffix);
        let doc_root = if path.join("public").exists() {
            path.join("public")
        } else {
            path.clone()
        };

        let doc_root_str = doc_root.to_string_lossy().to_string();
        let nginx_conf = render_nginx_vhost(&domain, &doc_root_str, config, layout.ssl_dir().as_path());
        std::fs::write(
            layout.nginx_sites_dir().join(format!("{}.conf", domain)),
            nginx_conf,
        )?;

        caddy_blocks.push(render_caddy_vhost(&domain, &doc_root_str, config));

        vhosts.push(VirtualHost {
            project_name: name,
            domain,
            root_path: doc_root_str,
            ssl_enabled: config.auto_ssl,
        });
    }

    std::fs::write(
        layout.caddy_dir().join("Caddyfile"),
        caddy_blocks.join("\n\n"),
    )?;

    Ok(vhosts)
}

pub fn render_nginx_vhost(
    domain: &str,
    doc_root: &str,
    config: &ZestEnvConfig,
    ssl_dir: &Path,
) -> String {
    let cert = ssl_dir.join(format!("wildcard.{}.crt", config.domain_suffix));
    let key = ssl_dir.join(format!("wildcard.{}.key", config.domain_suffix));
    format!(
        r#"server {{
    listen {http_port};
    listen {https_port} ssl;
    server_name {domain};

    root "{doc_root}";
    index index.php index.html index.htm;

    ssl_certificate "{cert}";
    ssl_certificate_key "{key}";

    location / {{
        try_files $uri $uri/ /index.php?$query_string;
    }}

    location ~ \.php$ {{
        fastcgi_pass 127.0.0.1:9000;
        fastcgi_index index.php;
        include fastcgi_params;
        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;
    }}
}}
"#,
        http_port = config.ports.http,
        https_port = config.ports.https,
        domain = domain,
        doc_root = doc_root.replace('\\', "/"),
        cert = cert.to_string_lossy().replace('\\', "/"),
        key = key.to_string_lossy().replace('\\', "/"),
    )
}

pub fn render_caddy_vhost(domain: &str, doc_root: &str, config: &ZestEnvConfig) -> String {
    format!(
        r#"http://{domain}:{http_port} {{
    root * "{doc_root}"
    file_server
    php_fastcgi 127.0.0.1:9000
}}"#,
        domain = domain,
        http_port = config.ports.http,
        doc_root = doc_root.replace('\\', "/"),
    )
}
