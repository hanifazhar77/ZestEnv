use crate::platform::{OsKind, TargetPlatform};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const START_MARKER: &str = "# >>> zestenv-managed start >>>";
const END_MARKER: &str = "# <<< zestenv-managed end <<<";

pub fn system_hosts_path() -> PathBuf {
    match TargetPlatform::current().os {
        OsKind::Windows => PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts"),
        OsKind::MacOs | OsKind::Linux => PathBuf::from("/etc/hosts"),
    }
}

/// Renders a clean `# zestenv-managed` hosts block into the given hosts file content.
pub fn render_hosts_content(existing: &str, domains: &[String]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut inside_block = false;

    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed == START_MARKER {
            inside_block = true;
            continue;
        }
        if trimmed == END_MARKER {
            inside_block = false;
            continue;
        }
        if !inside_block {
            lines.push(line.to_string());
        }
    }

    // Remove trailing empty lines before appending our block
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }

    if !domains.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(START_MARKER.to_string());
        for domain in domains {
            lines.push(format!("127.0.0.1\t{}", domain));
            lines.push(format!("::1\t\t{}", domain));
        }
        lines.push(END_MARKER.to_string());
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn update_hosts_file(path: &Path, domains: &[String]) -> Result<()> {
    let existing = if path.exists() {
        std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read hosts file: {}", path.display()))?
    } else {
        String::new()
    };
    let updated = render_hosts_content(&existing, domains);
    std::fs::write(path, updated)
        .with_context(|| format!("Failed to write hosts file (may require elevated privileges): {}", path.display()))?;
    Ok(())
}
