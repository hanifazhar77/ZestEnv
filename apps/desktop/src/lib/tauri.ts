import { invoke } from '@tauri-apps/api/core';

export interface VendorMetadata {
  id: string;
  display_name: string;
  category: 'runtime' | 'web_server' | 'database' | 'tool';
  description: string;
  homepage: string;
}

export interface VendorRelease {
  version: string;
  release_date: string | null;
  lts: boolean;
  eol: boolean;
  download_url: string | null;
  checksum_sha256: string | null;
  archive_type: string;
  terminal_command: string | null;
}

export interface VendorCache {
  updated_at_epoch: number;
  versions: Record<string, VendorRelease[]>;
  errors: Record<string, string>;
}

export interface VendorSyncProgress {
  completed: number;
  total: number;
  vendor: string;
  version_count: number;
  from_cache: boolean;
  error: string | null;
}

export interface ServiceStatus {
  vendor: string;
  running: boolean;
  pid: number | null;
  port: number | null;
  version: string | null;
}

export interface DockerStatus {
  connected: boolean;
  server_version: string | null;
  containers_running: number;
  containers_total: number;
  images_count: number;
  error: string | null;
}

export interface ContainerInfo {
  id: string;
  names: string[];
  image: string;
  state: string;
  status: string;
  ports: string[];
}

export interface KeyValueItem {
  key: string;
  value: string;
  enabled: boolean;
}

export interface BruRequest {
  id: string;
  name: string;
  seq: number;
  file_path: string;
  method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD' | 'OPTIONS';
  url: string;
  body_mode: string;
  body: string;
  headers: KeyValueItem[];
  query: KeyValueItem[];
  auth: {
    mode: string;
    bearer_token: string | null;
    basic_username: string | null;
    basic_password: string | null;
  };
  vars_pre: KeyValueItem[];
  vars_post: KeyValueItem[];
  assertions: KeyValueItem[];
  script_pre: string;
  script_post: string;
  tests: string;
  docs: string;
}

export interface ApiResponse {
  status: number;
  status_text: string;
  duration_ms: number;
  size_bytes: number;
  headers: Record<string, string>;
  body: string;
  assertions: { expression: string; expected: string; actual: string; passed: boolean }[];
  test_output: string[];
}

export interface RemoteServerProfile {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
  ssh_key_path: string | null;
  remote_project_path: string;
  remote_env_file: string;
  linked_bruno_collection: string | null;
}

export interface RemoteConnectionStatus {
  server_id: string;
  reachable: boolean;
  hostname: string | null;
  os_info: string | null;
  error: string | null;
}

export interface TunnelInfo {
  id: string;
  server_id: string;
  local_port: number;
  remote_host: string;
  remote_port: number;
  active: boolean;
}

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error(`Tauri runtime not detected for command: ${cmd}`);
  }
  return invoke<T>(cmd, args);
}
