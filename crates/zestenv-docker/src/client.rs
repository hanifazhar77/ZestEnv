use anyhow::{anyhow, Result};
use bollard::container::{
    ListContainersOptions, LogsOptions, RemoveContainerOptions, RestartContainerOptions,
    StartContainerOptions, StopContainerOptions,
};
use bollard::image::{CreateImageOptions, ListImagesOptions, RemoveImageOptions};
use bollard::network::ListNetworksOptions;
use bollard::volume::ListVolumesOptions;
use bollard::Docker;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerStatus {
    pub connected: bool,
    pub server_version: Option<String>,
    pub containers_running: i64,
    pub containers_total: i64,
    pub images_count: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerInfo {
    pub id: String,
    pub names: Vec<String>,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfo {
    pub id: String,
    pub repo_tags: Vec<String>,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub id: String,
    pub name: String,
    pub driver: String,
}

pub struct DockerManager {
    docker: Option<Docker>,
}

impl DockerManager {
    pub fn new() -> Self {
        let docker = Docker::connect_with_local_defaults().ok();
        Self { docker }
    }

    fn client(&self) -> Result<&Docker> {
        self.docker
            .as_ref()
            .ok_or_else(|| anyhow!("Docker daemon is not reachable"))
    }

    pub async fn status(&self) -> DockerStatus {
        let Ok(client) = self.client() else {
            return DockerStatus {
                connected: false,
                server_version: None,
                containers_running: 0,
                containers_total: 0,
                images_count: 0,
                error: Some("Docker socket/pipe not available".into()),
            };
        };

        match client.info().await {
            Ok(info) => DockerStatus {
                connected: true,
                server_version: info.server_version,
                containers_running: info.containers_running.unwrap_or(0),
                containers_total: info.containers.unwrap_or(0),
                images_count: info.images.unwrap_or(0),
                error: None,
            },
            Err(e) => DockerStatus {
                connected: false,
                server_version: None,
                containers_running: 0,
                containers_total: 0,
                images_count: 0,
                error: Some(e.to_string()),
            },
        }
    }

    pub async fn list_containers(&self, all: bool) -> Result<Vec<ContainerInfo>> {
        let opts = Some(ListContainersOptions::<String> {
            all,
            ..Default::default()
        });
        let list = self.client()?.list_containers(opts).await?;
        Ok(list
            .into_iter()
            .map(|c| {
                let ports = c
                    .ports
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|p| {
                        p.public_port
                            .map(|pub_p| format!("{}:{}", pub_p, p.private_port))
                    })
                    .collect();
                ContainerInfo {
                    id: c.id.unwrap_or_default(),
                    names: c.names.unwrap_or_default(),
                    image: c.image.unwrap_or_default(),
                    state: c.state.unwrap_or_default(),
                    status: c.status.unwrap_or_default(),
                    ports,
                }
            })
            .collect())
    }

    pub async fn start_container(&self, id: &str) -> Result<()> {
        self.client()?
            .start_container(id, None::<StartContainerOptions<String>>)
            .await?;
        Ok(())
    }

    pub async fn stop_container(&self, id: &str) -> Result<()> {
        self.client()?
            .stop_container(id, Some(StopContainerOptions { t: 10 }))
            .await?;
        Ok(())
    }

    pub async fn restart_container(&self, id: &str) -> Result<()> {
        self.client()?
            .restart_container(id, Some(RestartContainerOptions { t: 10 }))
            .await?;
        Ok(())
    }

    pub async fn remove_container(&self, id: &str, force: bool) -> Result<()> {
        self.client()?
            .remove_container(
                id,
                Some(RemoveContainerOptions {
                    force,
                    ..Default::default()
                }),
            )
            .await?;
        Ok(())
    }

    pub async fn container_logs(&self, id: &str, tail: usize) -> Result<Vec<String>> {
        let opts = Some(LogsOptions::<String> {
            stdout: true,
            stderr: true,
            tail: tail.to_string(),
            ..Default::default()
        });
        let mut stream = self.client()?.logs(id, opts);
        let mut lines = Vec::new();
        while let Some(item) = stream.next().await {
            if let Ok(log) = item {
                lines.push(log.to_string());
            }
        }
        Ok(lines)
    }

    pub async fn list_images(&self) -> Result<Vec<ImageInfo>> {
        let opts = Some(ListImagesOptions::<String>::default());
        let list = self.client()?.list_images(opts).await?;
        Ok(list
            .into_iter()
            .map(|i| ImageInfo {
                id: i.id,
                repo_tags: i.repo_tags,
                size: i.size,
            })
            .collect())
    }

    pub async fn pull_image(&self, image: &str) -> Result<()> {
        let opts = Some(CreateImageOptions {
            from_image: image,
            ..Default::default()
        });
        let mut stream = self.client()?.create_image(opts, None, None);
        while let Some(item) = stream.next().await {
            item?;
        }
        Ok(())
    }

    pub async fn remove_image(&self, id: &str, force: bool) -> Result<()> {
        self.client()?
            .remove_image(
                id,
                Some(RemoveImageOptions {
                    force,
                    ..Default::default()
                }),
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn list_volumes(&self) -> Result<Vec<VolumeInfo>> {
        let res = self
            .client()?
            .list_volumes(None::<ListVolumesOptions<String>>)
            .await?;
        Ok(res
            .volumes
            .unwrap_or_default()
            .into_iter()
            .map(|v| VolumeInfo {
                name: v.name,
                driver: v.driver,
                mountpoint: v.mountpoint,
            })
            .collect())
    }

    pub async fn list_networks(&self) -> Result<Vec<NetworkInfo>> {
        let filters: HashMap<String, Vec<String>> = HashMap::new();
        let list = self
            .client()?
            .list_networks(Some(ListNetworksOptions { filters }))
            .await?;
        Ok(list
            .into_iter()
            .map(|n| NetworkInfo {
                id: n.id.unwrap_or_default(),
                name: n.name.unwrap_or_default(),
                driver: n.driver.unwrap_or_default(),
            })
            .collect())
    }

    pub async fn compose_up(&self, project_dir: &Path) -> Result<String> {
        let out = Command::new("docker")
            .args(["compose", "up", "-d"])
            .current_dir(project_dir)
            .output()
            .await?;
        if !out.status.success() {
            return Err(anyhow!(
                "docker compose up failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub async fn compose_down(&self, project_dir: &Path) -> Result<String> {
        let out = Command::new("docker")
            .args(["compose", "down"])
            .current_dir(project_dir)
            .output()
            .await?;
        if !out.status.success() {
            return Err(anyhow!(
                "docker compose down failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }
}

impl Default for DockerManager {
    fn default() -> Self {
        Self::new()
    }
}
