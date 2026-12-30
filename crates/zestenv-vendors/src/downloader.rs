use crate::model::{build_portable_terminal_command, ArchiveType, DownloadProgress, VendorRelease};
use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use zestenv_core::{LaragonLayout, TargetPlatform, VendorId};

/// Downloads and extracts a vendor release into `bin/<vendor>/<vendor>-<version>/`.
pub async fn download_and_install<F>(
    client: &reqwest::Client,
    layout: &LaragonLayout,
    vendor: VendorId,
    release: &VendorRelease,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(DownloadProgress) + Send,
{
    let url = release
        .download_url
        .as_deref()
        .ok_or_else(|| anyhow!("No direct download URL for {} {}; use terminal command instead", vendor, release.version))?;

    let dest_dir = layout.vendor_version_dir(vendor, &release.version);
    if dest_dir.exists() {
        std::fs::remove_dir_all(&dest_dir)?;
    }
    std::fs::create_dir_all(&dest_dir)?;
    std::fs::create_dir_all(layout.tmp_dir().join("downloads"))?;

    let archive_path = layout
        .tmp_dir()
        .join("downloads")
        .join(format!("{}-{}.archive", vendor.dir_name(), release.version));

    let resp = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("Failed to request {}", url))?
        .error_for_status()
        .with_context(|| format!("HTTP error downloading {}", url))?;

    let total_bytes = resp.content_length();
    let mut stream = resp.bytes_stream();
    let mut file = File::create(&archive_path)?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        on_progress(DownloadProgress {
            vendor,
            version: release.version.clone(),
            stage: "downloading".into(),
            bytes_downloaded: downloaded,
            total_bytes,
            message: None,
        });
    }
    file.flush()?;
    drop(file);

    if let Some(expected) = &release.checksum_sha256 {
        on_progress(DownloadProgress {
            vendor,
            version: release.version.clone(),
            stage: "verifying".into(),
            bytes_downloaded: downloaded,
            total_bytes,
            message: Some("Verifying SHA-256 checksum".into()),
        });
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&archive_path);
            return Err(anyhow!(
                "Checksum mismatch for {} {}: expected {}, got {}",
                vendor,
                release.version,
                expected,
                actual
            ));
        }
    }

    on_progress(DownloadProgress {
        vendor,
        version: release.version.clone(),
        stage: "extracting".into(),
        bytes_downloaded: downloaded,
        total_bytes,
        message: Some(format!("Extracting to {}", dest_dir.display())),
    });

    extract_archive(&archive_path, &dest_dir, release.archive_type, vendor)?;
    let _ = std::fs::remove_file(&archive_path);

    on_progress(DownloadProgress {
        vendor,
        version: release.version.clone(),
        stage: "completed".into(),
        bytes_downloaded: downloaded,
        total_bytes,
        message: Some("Installed successfully".into()),
    });

    Ok(dest_dir)
}

pub fn resolve_terminal_install_command(
    layout: &LaragonLayout,
    vendor: VendorId,
    release: &VendorRelease,
    platform: TargetPlatform,
) -> Result<String> {
    let dest_dir = layout.vendor_version_dir(vendor, &release.version);
    if let Some(cmd) = &release.terminal_command {
        return Ok(cmd.clone());
    }
    if let Some(url) = &release.download_url {
        return Ok(build_portable_terminal_command(
            vendor,
            &release.version,
            url,
            release.archive_type,
            &dest_dir.to_string_lossy(),
            platform,
        ));
    }
    Err(anyhow!(
        "No download URL or terminal command available for {} {}",
        vendor,
        release.version
    ))
}

fn extract_archive(
    archive_path: &Path,
    dest_dir: &Path,
    archive_type: ArchiveType,
    vendor: VendorId,
) -> Result<()> {
    match archive_type {
        ArchiveType::Zip => {
            let file = File::open(archive_path)?;
            let mut archive = zip::ZipArchive::new(file)?;
            archive.extract(dest_dir)?;
            flatten_single_root_dir(dest_dir)?;
        }
        ArchiveType::TarGz => {
            let file = File::open(archive_path)?;
            let gz = flate2::read::GzDecoder::new(file);
            let mut tar = tar::Archive::new(gz);
            tar.unpack(dest_dir)?;
            flatten_single_root_dir(dest_dir)?;
        }
        ArchiveType::TarXz => {
            let file = File::open(archive_path)?;
            let xz = xz2::read::XzDecoder::new(file);
            let mut tar = tar::Archive::new(xz);
            tar.unpack(dest_dir)?;
            flatten_single_root_dir(dest_dir)?;
        }
        ArchiveType::Binary => {
            let bin_dir = dest_dir.join("bin");
            std::fs::create_dir_all(&bin_dir)?;
            let target_name = if cfg!(windows) {
                format!("{}.exe", vendor.dir_name())
            } else {
                vendor.dir_name().to_string()
            };
            let target_path = bin_dir.join(target_name);
            std::fs::copy(archive_path, &target_path)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&target_path)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&target_path, perms)?;
            }
        }
        ArchiveType::TerminalArchive => {
            return Err(anyhow!("TerminalArchive must be executed via integrated terminal"));
        }
    }
    Ok(())
}

/// If extraction produced a single wrapper folder (e.g. `node-v22.0.0-linux-x64/`), move its contents up.
fn flatten_single_root_dir(dest_dir: &Path) -> Result<()> {
    let entries: Vec<_> = std::fs::read_dir(dest_dir)?.collect::<std::result::Result<Vec<_>, _>>()?;
    if entries.len() == 1 && entries[0].file_type()?.is_dir() {
        let inner = entries[0].path();
        for child in std::fs::read_dir(&inner)? {
            let child = child?;
            let target = dest_dir.join(child.file_name());
            std::fs::rename(child.path(), target)?;
        }
        let _ = std::fs::remove_dir(&inner);
    }
    Ok(())
}
