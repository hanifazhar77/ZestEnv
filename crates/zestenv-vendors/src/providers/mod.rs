pub mod databases;
pub mod golang;
pub mod java;
pub mod nodejs;
pub mod php;
pub mod python;
pub mod tools;
pub mod webservers;

use anyhow::Result;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct GhTagEntry {
    pub name: String,
}

/// Fetches real-time version tags from a GitHub repository (up to 100 latest tags).
pub async fn fetch_github_tags(
    client: &reqwest::Client,
    owner_repo: &str,
) -> Result<Vec<String>> {
    let url = format!("https://api.github.com/repos/{}/tags?per_page=100", owner_repo);
    let tags: Vec<GhTagEntry> = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(tags.into_iter().map(|t| t.name).collect())
}
