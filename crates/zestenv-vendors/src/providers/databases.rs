use crate::model::{
    sort_versions_oldest_to_latest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use zestenv_core::{OsKind, TargetPlatform, VendorId};

#[derive(Deserialize)]
struct EolCycle {
    latest: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(default)]
    eol: serde_json::Value,
    #[serde(default)]
    lts: serde_json::Value,
}

async fn fetch_eol_cycles(client: &reqwest::Client, product: &str) -> Result<Vec<EolCycle>> {
    let url = format!("https://endoflife.date/api/{}.json", product);
    Ok(client.get(url).send().await?.error_for_status()?.json().await?)
}

pub struct MysqlProvider;

#[async_trait]
impl VendorProvider for MysqlProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Mysql,
            display_name: "MySQL".into(),
            category: VendorCategory::Database,
            description: "MySQL relational database server".into(),
            homepage: "https://dev.mysql.com".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles = fetch_eol_cycles(client, "mysql").await?;
        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        Some(format!(
                            "https://dev.mysql.com/get/Downloads/MySQL-{}/mysql-{}-winx64.zip",
                            ver.split('.').take(2).collect::<Vec<_>>().join("."),
                            ver
                        )),
                        ArchiveType::Zip,
                        None,
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("docker pull mysql:{} || mise install mysql@{}", ver, ver)),
                    ),
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: matches!(&c.lts, serde_json::Value::Bool(true)),
                    eol: matches!(&c.eol, serde_json::Value::Bool(true)),
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct MariadbProvider;

#[derive(Deserialize)]
struct MariaDbSeriesResp {
    major_releases: Vec<MariaDbSeries>,
}

#[derive(Deserialize)]
struct MariaDbSeries {
    release_id: String,
    release_status: Option<String>,
}

#[async_trait]
impl VendorProvider for MariadbProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Mariadb,
            display_name: "MariaDB".into(),
            category: VendorCategory::Database,
            description: "Open source relational database via MariaDB REST API".into(),
            homepage: "https://mariadb.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let resp: MariaDbSeriesResp = client
            .get("https://downloads.mariadb.org/rest-api/mariadb/")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let mut releases: Vec<VendorRelease> = resp
            .major_releases
            .into_iter()
            .map(|r| {
                let is_lts = r
                    .release_status
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().contains("stable"));
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        Some(format!(
                            "https://downloads.mariadb.org/rest-api/mariadb/{}/mariadb-{}-winx64.zip",
                            r.release_id, r.release_id
                        )),
                        ArchiveType::Zip,
                        None,
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!(
                            "docker pull mariadb:{} || echo 'Install MariaDB {} via system package/brew'",
                            r.release_id, r.release_id
                        )),
                    ),
                };
                VendorRelease {
                    version: r.release_id,
                    release_date: None,
                    lts: is_lts,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                }
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct PostgresqlProvider;

#[async_trait]
impl VendorProvider for PostgresqlProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Postgresql,
            display_name: "PostgreSQL".into(),
            category: VendorCategory::Database,
            description: "Advanced open-source relational database".into(),
            homepage: "https://www.postgresql.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles = fetch_eol_cycles(client, "postgresql").await?;
        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        Some(format!(
                            "https://get.enterprisedb.com/postgresql/postgresql-{}-1-windows-x64-binaries.zip",
                            ver
                        )),
                        ArchiveType::Zip,
                        None,
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("mise install postgres@{} || docker pull postgres:{}", ver, ver)),
                    ),
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: matches!(&c.lts, serde_json::Value::Bool(true)),
                    eol: matches!(&c.eol, serde_json::Value::Bool(true)),
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}

pub struct RedisProvider;

#[async_trait]
impl VendorProvider for RedisProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Redis,
            display_name: "Redis".into(),
            category: VendorCategory::Database,
            description: "In-memory data structure store & cache".into(),
            homepage: "https://redis.io".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let cycles = fetch_eol_cycles(client, "redis").await?;
        let mut releases: Vec<VendorRelease> = cycles
            .into_iter()
            .filter_map(|c| {
                let ver = c.latest?;
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("docker pull redis:{}", ver)),
                    ),
                    _ => (
                        Some(format!(
                            "https://download.redis.io/releases/redis-{}.tar.gz",
                            ver
                        )),
                        ArchiveType::TarGz,
                        Some(format!("mise install redis@{} || docker pull redis:{}", ver, ver)),
                    ),
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: c.release_date,
                    lts: matches!(&c.lts, serde_json::Value::Bool(true)),
                    eol: matches!(&c.eol, serde_json::Value::Bool(true)),
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();
        sort_versions_oldest_to_latest(&mut releases);
        Ok(releases)
    }
}
