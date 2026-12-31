use crate::model::{
    sort_versions_latest_to_oldest, ArchiveType, VendorCategory, VendorMetadata, VendorRelease,
};
use crate::provider::VendorProvider;
use crate::providers::fetch_github_tags;
use anyhow::Result;
use async_trait::async_trait;
use zestenv_core::{OsKind, TargetPlatform, VendorId};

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
        let tags = fetch_github_tags(client, "mysql/mysql-server").await?;
        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter_map(|tag| {
                let ver = tag.strip_prefix("mysql-")?.to_string();
                if !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    return None;
                }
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
                    release_date: None,
                    lts: false,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
        Ok(releases)
    }
}

pub struct MariadbProvider;

#[async_trait]
impl VendorProvider for MariadbProvider {
    fn metadata(&self) -> VendorMetadata {
        VendorMetadata {
            id: VendorId::Mariadb,
            display_name: "MariaDB".into(),
            category: VendorCategory::Database,
            description: "Open source relational database".into(),
            homepage: "https://mariadb.org".into(),
        }
    }

    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let tags = fetch_github_tags(client, "MariaDB/server").await?;
        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter_map(|tag| {
                let ver = tag.strip_prefix("mariadb-")?.to_string();
                if !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    return None;
                }
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        Some(format!(
                            "https://downloads.mariadb.org/rest-api/mariadb/{}/mariadb-{}-winx64.zip",
                            ver, ver
                        )),
                        ArchiveType::Zip,
                        None,
                    ),
                    _ => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("docker pull mariadb:{}", ver)),
                    ),
                };
                Some(VendorRelease {
                    version: ver,
                    release_date: None,
                    lts: false,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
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
        let tags = fetch_github_tags(client, "postgres/postgres").await?;
        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter_map(|tag| {
                let rest = tag.strip_prefix("REL_")?;
                let ver = rest.replace('_', ".");
                if !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) || ver.contains("BETA") || ver.contains("RC") {
                    return None;
                }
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
                    release_date: None,
                    lts: false,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                })
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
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
        let tags = fetch_github_tags(client, "redis/redis").await?;
        let mut releases: Vec<VendorRelease> = tags
            .into_iter()
            .filter(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()) && !t.contains('-'))
            .map(|ver| {
                let (url, at, term) = match platform.os {
                    OsKind::Windows => (
                        None,
                        ArchiveType::TerminalArchive,
                        Some(format!("docker pull redis:{}", ver)),
                    ),
                    _ => (
                        Some(format!("https://download.redis.io/releases/redis-{}.tar.gz", ver)),
                        ArchiveType::TarGz,
                        Some(format!("mise install redis@{} || docker pull redis:{}", ver, ver)),
                    ),
                };
                VendorRelease {
                    version: ver,
                    release_date: None,
                    lts: false,
                    eol: false,
                    download_url: url,
                    checksum_sha256: None,
                    archive_type: at,
                    terminal_command: term,
                }
            })
            .collect();

        sort_versions_latest_to_oldest(&mut releases);
        Ok(releases)
    }
}
