use crate::model::{VendorCategory, VendorMetadata, VendorRelease};
use crate::providers;
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use zestenv_core::{TargetPlatform, VendorId};

#[async_trait]
pub trait VendorProvider: Send + Sync {
    fn metadata(&self) -> VendorMetadata;
    async fn fetch_versions(
        &self,
        client: &reqwest::Client,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>>;
}

pub struct VendorRegistry {
    client: reqwest::Client,
    providers: HashMap<VendorId, Arc<dyn VendorProvider>>,
}

impl VendorRegistry {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ZestEnv/0.1.0 (https://github.com/zestenv/zestenv)")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("reqwest client");

        let mut providers: HashMap<VendorId, Arc<dyn VendorProvider>> = HashMap::new();
        let all: Vec<Arc<dyn VendorProvider>> = vec![
            Arc::new(providers::nodejs::NodejsProvider),
            Arc::new(providers::golang::GolangProvider),
            Arc::new(providers::python::PythonProvider),
            Arc::new(providers::php::PhpProvider),
            Arc::new(providers::java::JavaProvider),
            Arc::new(providers::databases::MysqlProvider),
            Arc::new(providers::databases::MariadbProvider),
            Arc::new(providers::databases::PostgresqlProvider),
            Arc::new(providers::databases::RedisProvider),
            Arc::new(providers::webservers::NginxProvider),
            Arc::new(providers::webservers::ApacheProvider),
            Arc::new(providers::webservers::CaddyProvider),
            Arc::new(providers::tools::RubyProvider),
            Arc::new(providers::tools::RustProvider),
            Arc::new(providers::tools::ComposerProvider),
            Arc::new(providers::tools::MailpitProvider),
            Arc::new(providers::tools::MinioProvider),
        ];

        for p in all {
            providers.insert(p.metadata().id, p);
        }

        Self { client, providers }
    }

    pub fn list_vendors(&self) -> Vec<VendorMetadata> {
        let mut list: Vec<VendorMetadata> = self.providers.values().map(|p| p.metadata()).collect();
        list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        list
    }

    pub fn list_by_category(&self, category: VendorCategory) -> Vec<VendorMetadata> {
        self.list_vendors()
            .into_iter()
            .filter(|v| v.category == category)
            .collect()
    }

    pub async fn fetch_versions(
        &self,
        vendor: VendorId,
        platform: TargetPlatform,
    ) -> Result<Vec<VendorRelease>> {
        let provider = self
            .providers
            .get(&vendor)
            .ok_or_else(|| anyhow!("Unknown vendor: {}", vendor))?;
        provider.fetch_versions(&self.client, platform).await
    }

    pub fn get_provider(&self, vendor: VendorId) -> Option<Arc<dyn VendorProvider>> {
        self.providers.get(&vendor).cloned()
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }
}

impl Default for VendorRegistry {
    fn default() -> Self {
        Self::new()
    }
}
