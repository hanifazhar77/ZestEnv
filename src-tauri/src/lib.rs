use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, State};
use tokio::sync::RwLock;
use zestenv_api::{
    execute_request, generate_markdown_docs, load_collection, parse_bru_file, serialize_bru_file,
    ApiResponse, BruCollection, BruRequest,
};
use zestenv_core::{LaragonLayout, TargetPlatform, VendorId, ZestEnvConfig};
use zestenv_docker::{ContainerInfo, DockerManager, DockerStatus, ImageInfo, NetworkInfo, VolumeInfo};
use zestenv_services::{
    render_bruno_env_file, sync_virtual_hosts, RemoteConnectionStatus, RemoteServerManager,
    RemoteServerProfile, ServiceStatus, ServiceSupervisor, TerminalManager, TunnelInfo, VirtualHost,
};
use zestenv_vendors::{
    download_and_install, resolve_terminal_install_command, VendorCache, VendorMetadata,
    VendorRegistry, VendorRelease,
};

pub struct AppState {
    pub layout: Arc<RwLock<LaragonLayout>>,
    pub config: Arc<RwLock<ZestEnvConfig>>,
    pub vendors: Arc<VendorRegistry>,
    pub vendor_cache: Arc<RwLock<VendorCache>>,
    pub services: Arc<ServiceSupervisor>,
    pub terminal: Arc<TerminalManager>,
    pub docker: Arc<DockerManager>,
    pub remote: Arc<RemoteServerManager>,
}

impl AppState {
    pub fn initialize() -> Self {
        let layout = LaragonLayout::new(LaragonLayout::default_root());
        let _ = layout.init_directories();
        let config = ZestEnvConfig::load_or_create(&layout.config_file()).unwrap_or_default();
        let vendor_cache = VendorCache::load(&layout.vendor_cache_file());
        Self {
            layout: Arc::new(RwLock::new(layout)),
            config: Arc::new(RwLock::new(config)),
            vendors: Arc::new(VendorRegistry::new()),
            vendor_cache: Arc::new(RwLock::new(vendor_cache)),
            services: Arc::new(ServiceSupervisor::new()),
            terminal: Arc::new(TerminalManager::new()),
            docker: Arc::new(DockerManager::new()),
            remote: Arc::new(RemoteServerManager::new()),
        }
    }
}

#[tauri::command]
async fn get_environment_info(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let layout = state.layout.read().await;
    let config = state.config.read().await;
    Ok(serde_json::json!({
        "root": layout.root().to_string_lossy(),
        "platform": TargetPlatform::current(),
        "config": *config,
    }))
}

#[tauri::command]
async fn list_vendors(state: State<'_, AppState>) -> Result<Vec<VendorMetadata>, String> {
    Ok(state.vendors.list_vendors())
}

#[tauri::command]
async fn get_cached_vendor_versions(
    state: State<'_, AppState>,
) -> Result<VendorCache, String> {
    Ok(state.vendor_cache.read().await.clone())
}

#[tauri::command]
async fn load_all_vendor_versions(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    force_refresh: bool,
) -> Result<HashMap<VendorId, Vec<VendorRelease>>, String> {
    let cache_path = state.layout.read().await.vendor_cache_file();
    let mut cache = state.vendor_cache.write().await;
    state
        .vendors
        .fetch_all_versions_with_progress(
            TargetPlatform::current(),
            &mut cache,
            &cache_path,
            force_refresh,
            |progress| {
                let _ = app.emit("vendor://sync-progress", progress);
            },
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_vendor_versions(
    state: State<'_, AppState>,
    vendor: VendorId,
    force_refresh: Option<bool>,
) -> Result<Vec<VendorRelease>, String> {
    let force = force_refresh.unwrap_or(false);
    if !force {
        let cache = state.vendor_cache.read().await;
        if let Some(list) = cache.versions.get(&vendor) {
            return Ok(list.clone());
        }
    }
    let list = state
        .vendors
        .fetch_versions(vendor, TargetPlatform::current())
        .await
        .map_err(|e| e.to_string())?;
    let cache_path = state.layout.read().await.vendor_cache_file();
    let mut cache = state.vendor_cache.write().await;
    cache.platform = Some(TargetPlatform::current());
    cache.versions.insert(vendor, list.clone());
    let _ = cache.save(&cache_path);
    Ok(list)
}

#[tauri::command]
async fn list_installed_vendor_versions(
    state: State<'_, AppState>,
    vendor: VendorId,
) -> Result<Vec<String>, String> {
    let layout = state.layout.read().await;
    layout
        .list_installed_versions(vendor)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_vendor_release(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    vendor: VendorId,
    release: VendorRelease,
) -> Result<String, String> {
    let layout = state.layout.read().await.clone();
    let path = download_and_install(
        state.vendors.client(),
        &layout,
        vendor,
        &release,
        |progress| {
            let _ = app.emit("vendor://download-progress", progress);
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    {
        let mut cfg = state.config.write().await;
        cfg.active_versions.insert(vendor, release.version.clone());
        let _ = cfg.save(&layout.config_file());
    }
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_vendor_terminal_command(
    state: State<'_, AppState>,
    vendor: VendorId,
    release: VendorRelease,
) -> Result<String, String> {
    let layout = state.layout.read().await;
    resolve_terminal_install_command(&layout, vendor, &release, TargetPlatform::current())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_active_vendor_version(
    state: State<'_, AppState>,
    vendor: VendorId,
    version: String,
) -> Result<(), String> {
    let layout = state.layout.read().await;
    let mut cfg = state.config.write().await;
    cfg.active_versions.insert(vendor, version);
    cfg.save(&layout.config_file()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_service_statuses(state: State<'_, AppState>) -> Result<Vec<ServiceStatus>, String> {
    let cfg = state.config.read().await;
    Ok(state.services.list_statuses(&cfg).await)
}

#[tauri::command]
async fn start_service(
    state: State<'_, AppState>,
    vendor: VendorId,
    args: Vec<String>,
) -> Result<ServiceStatus, String> {
    let layout = state.layout.read().await;
    let cfg = state.config.read().await;
    state
        .services
        .start_service(&layout, &cfg, vendor, args)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_service(state: State<'_, AppState>, vendor: VendorId) -> Result<(), String> {
    state
        .services
        .stop_service(vendor)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sync_vhosts(state: State<'_, AppState>) -> Result<Vec<VirtualHost>, String> {
    let layout = state.layout.read().await;
    let cfg = state.config.read().await;
    sync_virtual_hosts(&layout, &cfg).map_err(|e| e.to_string())
}

#[tauri::command]
async fn spawn_terminal(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let layout = state.layout.read().await;
    let cfg = state.config.read().await;
    let path_env = ServiceSupervisor::build_isolated_path(&layout, &cfg);
    let sid = state
        .terminal
        .spawn_session(
            Some(layout.www_dir().to_string_lossy().to_string()),
            Some(path_env),
        )
        .map_err(|e| e.to_string())?;

    let mut rx = state.terminal.subscribe();
    let app_handle = app.clone();
    let target_sid = sid.clone();
    tokio::spawn(async move {
        while let Ok(evt) = rx.recv().await {
            if evt.session_id == target_sid {
                let _ = app_handle.emit("terminal://output", evt);
            }
        }
    });

    Ok(sid)
}

#[tauri::command]
async fn write_terminal(
    state: State<'_, AppState>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    state
        .terminal
        .write_input(&session_id, &data)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn docker_status(state: State<'_, AppState>) -> Result<DockerStatus, String> {
    Ok(state.docker.status().await)
}

#[tauri::command]
async fn docker_list_containers(
    state: State<'_, AppState>,
    all: bool,
) -> Result<Vec<ContainerInfo>, String> {
    state
        .docker
        .list_containers(all)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn docker_container_action(
    state: State<'_, AppState>,
    id: String,
    action: String,
) -> Result<(), String> {
    match action.as_str() {
        "start" => state.docker.start_container(&id).await,
        "stop" => state.docker.stop_container(&id).await,
        "restart" => state.docker.restart_container(&id).await,
        "remove" => state.docker.remove_container(&id, true).await,
        _ => Err(anyhow::anyhow!("Unknown action: {}", action)),
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn docker_list_images(state: State<'_, AppState>) -> Result<Vec<ImageInfo>, String> {
    state.docker.list_images().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn docker_list_volumes(state: State<'_, AppState>) -> Result<Vec<VolumeInfo>, String> {
    state.docker.list_volumes().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn docker_list_networks(state: State<'_, AppState>) -> Result<Vec<NetworkInfo>, String> {
    state.docker.list_networks().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_load_collection(path: String) -> Result<BruCollection, String> {
    load_collection(&PathBuf::from(path)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_execute_request(
    request: BruRequest,
    env_vars: HashMap<String, String>,
) -> Result<ApiResponse, String> {
    execute_request(&request, &env_vars)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_save_request(request: BruRequest) -> Result<(), String> {
    let content = serialize_bru_file(&request);
    std::fs::write(&request.file_path, content).map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_parse_bru(content: String, file_path: String) -> Result<BruRequest, String> {
    parse_bru_file(&content, &file_path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn api_generate_docs(collection: BruCollection) -> Result<String, String> {
    Ok(generate_markdown_docs(&collection))
}

#[tauri::command]
async fn remote_list_servers(state: State<'_, AppState>) -> Result<Vec<RemoteServerProfile>, String> {
    let layout = state.layout.read().await;
    RemoteServerManager::load_profiles(&layout.usr_dir()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn remote_save_server(
    state: State<'_, AppState>,
    profile: RemoteServerProfile,
) -> Result<Vec<RemoteServerProfile>, String> {
    let layout = state.layout.read().await;
    let mut list = RemoteServerManager::load_profiles(&layout.usr_dir()).map_err(|e| e.to_string())?;
    if let Some(existing) = list.iter_mut().find(|s| s.id == profile.id) {
        *existing = profile;
    } else {
        list.push(profile);
    }
    RemoteServerManager::save_profiles(&layout.usr_dir(), &list).map_err(|e| e.to_string())?;
    Ok(list)
}

#[tauri::command]
async fn remote_delete_server(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<RemoteServerProfile>, String> {
    let layout = state.layout.read().await;
    let mut list = RemoteServerManager::load_profiles(&layout.usr_dir()).map_err(|e| e.to_string())?;
    list.retain(|s| s.id != id);
    RemoteServerManager::save_profiles(&layout.usr_dir(), &list).map_err(|e| e.to_string())?;
    Ok(list)
}

#[tauri::command]
async fn remote_test_connection(
    state: State<'_, AppState>,
    profile: RemoteServerProfile,
) -> Result<RemoteConnectionStatus, String> {
    Ok(state.remote.test_connection(&profile).await)
}

#[tauri::command]
async fn remote_pull_env(
    state: State<'_, AppState>,
    profile: RemoteServerProfile,
    sync_to_bruno_env: bool,
) -> Result<HashMap<String, String>, String> {
    let vars = state
        .remote
        .pull_remote_env(&profile)
        .await
        .map_err(|e| e.to_string())?;
    if sync_to_bruno_env {
        let layout = state.layout.read().await;
        let env_dir = layout.collections_dir().join("environments");
        std::fs::create_dir_all(&env_dir).map_err(|e| e.to_string())?;
        let env_file = env_dir.join(format!("{}.bru", profile.name.to_lowercase().replace(' ', "-")));
        std::fs::write(env_file, render_bruno_env_file(&vars)).map_err(|e| e.to_string())?;
    }
    Ok(vars)
}

#[tauri::command]
async fn remote_start_tunnel(
    state: State<'_, AppState>,
    profile: RemoteServerProfile,
    local_port: u16,
    remote_host: String,
    remote_port: u16,
) -> Result<TunnelInfo, String> {
    state
        .remote
        .start_tunnel(&profile, local_port, remote_host, remote_port)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn remote_stop_tunnel(
    state: State<'_, AppState>,
    tunnel_id: String,
) -> Result<(), String> {
    state
        .remote
        .stop_tunnel(&tunnel_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn remote_list_tunnels(state: State<'_, AppState>) -> Result<Vec<TunnelInfo>, String> {
    Ok(state.remote.list_tunnels().await)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = AppState::initialize();
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_environment_info,
            list_vendors,
            get_cached_vendor_versions,
            load_all_vendor_versions,
            fetch_vendor_versions,
            list_installed_vendor_versions,
            install_vendor_release,
            get_vendor_terminal_command,
            set_active_vendor_version,
            list_service_statuses,
            start_service,
            stop_service,
            sync_vhosts,
            spawn_terminal,
            write_terminal,
            docker_status,
            docker_list_containers,
            docker_container_action,
            docker_list_images,
            docker_list_volumes,
            docker_list_networks,
            api_load_collection,
            api_execute_request,
            api_save_request,
            api_parse_bru,
            api_generate_docs,
            remote_list_servers,
            remote_save_server,
            remote_delete_server,
            remote_test_connection,
            remote_pull_env,
            remote_start_tunnel,
            remote_stop_tunnel,
            remote_list_tunnels,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZestEnv Tauri application");
}
