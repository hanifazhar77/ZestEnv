use serde::{Deserialize, Serialize};
use zestenv_core::{TargetPlatform, VendorId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorCategory {
    Runtime,
    WebServer,
    Database,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveType {
    Zip,
    TarGz,
    TarXz,
    Binary,
    TerminalArchive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorRelease {
    pub version: String,
    pub release_date: Option<String>,
    pub lts: bool,
    pub eol: bool,
    pub download_url: Option<String>,
    pub checksum_sha256: Option<String>,
    pub archive_type: ArchiveType,
    /// Optional cross-platform terminal command to fetch & extract portable archive
    pub terminal_command: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorMetadata {
    pub id: VendorId,
    pub display_name: String,
    pub category: VendorCategory,
    pub description: String,
    pub homepage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub vendor: VendorId,
    pub version: String,
    pub stage: String, // "downloading" | "verifying" | "extracting" | "completed" | "error"
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub message: Option<String>,
}

/// Sorts releases from oldest to newest using semver-aware comparison.
pub fn sort_versions_oldest_to_latest(releases: &mut [VendorRelease]) {
    releases.sort_by(|a, b| compare_versions(&a.version, &b.version));
}

/// Sorts releases from latest to oldest (descending) using semver-aware comparison.
pub fn sort_versions_latest_to_oldest(releases: &mut [VendorRelease]) {
    releases.sort_by(|a, b| compare_versions(&b.version, &a.version));
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (u64, u64, u64, String) {
        let clean = s.trim_start_matches('v').trim_start_matches("go");
        let mut parts = clean.split(['.', '-', '+']);
        let maj = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        let min = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        let pat = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        (maj, min, pat, clean.to_string())
    };
    parse(a).cmp(&parse(b))
}

pub fn build_portable_terminal_command(
    vendor: VendorId,
    version: &str,
    url: &str,
    archive_type: ArchiveType,
    dest_dir: &str,
    platform: TargetPlatform,
) -> String {
    let safe_dest = dest_dir.replace('"', "\\\"");
    match platform.os {
        zestenv_core::OsKind::Windows => match archive_type {
            ArchiveType::Zip => format!(
                "powershell -NoProfile -Command \"New-Item -ItemType Directory -Force -Path '{safe_dest}' | Out-Null; $tmp = Join-Path $env:TEMP '{v}_{ver}.zip'; Invoke-WebRequest -Uri '{url}' -OutFile $tmp; Expand-Archive -Path $tmp -DestinationPath '{safe_dest}' -Force; Remove-Item $tmp\"",
                v = vendor.dir_name(),
                ver = version
            ),
            _ => format!(
                "mkdir -p \"{safe_dest}\" && curl -fsSL \"{url}\" -o \"{safe_dest}/archive\" && tar -xf \"{safe_dest}/archive\" -C \"{safe_dest}\" --strip-components=1"
            ),
        },
        zestenv_core::OsKind::MacOs | zestenv_core::OsKind::Linux => match archive_type {
            ArchiveType::Zip => format!(
                "mkdir -p \"{safe_dest}\" && tmp=$(mktemp -t zestenv.XXXXXX.zip) && curl -fL --progress-bar \"{url}\" -o \"$tmp\" && unzip -q -o \"$tmp\" -d \"{safe_dest}\" && rm -f \"$tmp\""
            ),
            ArchiveType::TarGz => format!(
                "mkdir -p \"{safe_dest}\" && curl -fL --progress-bar \"{url}\" | tar -xz -C \"{safe_dest}\" --strip-components=1"
            ),
            ArchiveType::TarXz => format!(
                "mkdir -p \"{safe_dest}\" && curl -fL --progress-bar \"{url}\" | tar -xJ -C \"{safe_dest}\" --strip-components=1"
            ),
            ArchiveType::Binary => format!(
                "mkdir -p \"{safe_dest}/bin\" && curl -fL --progress-bar \"{url}\" -o \"{safe_dest}/bin/{}\" && chmod +x \"{safe_dest}/bin/{}\"",
                vendor.dir_name(),
                vendor.dir_name()
            ),
            ArchiveType::TerminalArchive => url.to_string(),
        },
    }
}
