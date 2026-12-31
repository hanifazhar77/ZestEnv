use crate::model::VendorRelease;
use crate::provider::VendorRegistry;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use zestenv_core::{TargetPlatform, VendorId};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VendorCache {
    pub updated_at_epoch: u64,
    pub platform: Option<TargetPlatform>,
    pub versions: HashMap<VendorId, Vec<VendorRelease>>,
    pub errors: HashMap<VendorId, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorSyncProgress {
    pub completed: usize,
    pub total: usize,
    pub vendor: VendorId,
    pub version_count: usize,
    pub from_cache: bool,
    pub error: Option<String>,
}

impl VendorCache {
    pub fn load(path: &Path) -> Self {
        if !path.exists() {
            return Self::default();
        }
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn is_complete_for_all_vendors(&self) -> bool {
        VendorId::all()
            .iter()
            .all(|v| self.versions.contains_key(v))
    }
}

impl VendorRegistry {
    /// Fetches versions for all vendors (oldest -> latest), using `cache` unless `force_refresh` is true.
    /// Emits progress after each vendor finishes and persists the updated cache to `cache_path`.
    pub async fn fetch_all_versions_with_progress<F>(
        &self,
        platform: TargetPlatform,
        cache: &mut VendorCache,
        cache_path: &Path,
        force_refresh: bool,
        mut on_progress: F,
    ) -> Result<HashMap<VendorId, Vec<VendorRelease>>>
    where
        F: FnMut(VendorSyncProgress) + Send,
    {
        let all_vendors = VendorId::all();
        let total = all_vendors.len();

        let platform_matches = cache.platform == Some(platform);
        if !force_refresh && platform_matches && cache.is_complete_for_all_vendors() {
            for (idx, vendor) in all_vendors.iter().enumerate() {
                let count = cache.versions.get(vendor).map(|v| v.len()).unwrap_or(0);
                on_progress(VendorSyncProgress {
                    completed: idx + 1,
                    total,
                    vendor: *vendor,
                    version_count: count,
                    from_cache: true,
                    error: cache.errors.get(vendor).cloned(),
                });
            }
            return Ok(cache.versions.clone());
        }

        let mut completed = 0usize;
        let mut join_set = tokio::task::JoinSet::new();

        for &vendor in all_vendors {
            // If not force_refresh and this vendor is already cached for this platform, reuse it
            if !force_refresh && platform_matches {
                if let Some(existing) = cache.versions.get(&vendor) {
                    completed += 1;
                    on_progress(VendorSyncProgress {
                        completed,
                        total,
                        vendor,
                        version_count: existing.len(),
                        from_cache: true,
                        error: None,
                    });
                    continue;
                }
            }

            let client = self.client().clone();
            let provider = self.get_provider(vendor);
            join_set.spawn(async move {
                match provider {
                    Some(p) => match p.fetch_versions(&client, platform).await {
                        Ok(list) => (vendor, Ok(list)),
                        Err(e) => (vendor, Err(e.to_string())),
                    },
                    None => (vendor, Err(format!("Unknown vendor: {}", vendor))),
                }
            });
        }

        while let Some(res) = join_set.join_next().await {
            completed += 1;
            match res {
                Ok((vendor, Ok(list))) => {
                    let count = list.len();
                    cache.versions.insert(vendor, list);
                    cache.errors.remove(&vendor);
                    on_progress(VendorSyncProgress {
                        completed,
                        total,
                        vendor,
                        version_count: count,
                        from_cache: false,
                        error: None,
                    });
                }
                Ok((vendor, Err(err))) => {
                    cache.errors.insert(vendor, err.clone());
                    on_progress(VendorSyncProgress {
                        completed,
                        total,
                        vendor,
                        version_count: cache.versions.get(&vendor).map(|v| v.len()).unwrap_or(0),
                        from_cache: false,
                        error: Some(err),
                    });
                }
                Err(join_err) => {
                    let _ = join_err;
                }
            }
        }

        cache.platform = Some(platform);
        cache.updated_at_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = cache.save(cache_path);

        Ok(cache.versions.clone())
    }
}
