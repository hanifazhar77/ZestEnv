pub mod client;

pub use client::{
    ContainerInfo, DockerManager, DockerStatus, ImageInfo, NetworkInfo, VolumeInfo,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_docker_manager_status_does_not_panic() {
        let mgr = DockerManager::new();
        let status = mgr.status().await;
        // Either connected (if daemon running) or clean error message
        assert!(status.connected || status.error.is_some());
    }
}
