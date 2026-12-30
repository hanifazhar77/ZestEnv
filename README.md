# ZestEnv

**ZestEnv** is a cross-platform (**Windows, macOS, Linux**) local development environment built with **Rust**, **Tauri v2**, and **React**, combining a Laragon-compatible workflow, universal vendor version management, Docker orchestration, remote server environment sync, and a **Bruno-powered API Studio**.

---

## Key Features

- **Laragon-Compatible Folder Structure**:
  Organizes your local stack into `bin/`, `etc/`, `usr/`, `www/`, `data/`, `tmp/`, and `collections/` (defaulting to `~/zestenv` on macOS/Linux and `C:\zestenv` on Windows).
- **Universal Vendor Version Manager (Oldest → Latest via API)**:
  Fetches available versions from official APIs across **17 vendors** (`PHP`, `Node.js`, `Python`, `Go`, `Rust`, `Ruby`, `Java`, `Nginx`, `Apache`, `Caddy`, `MySQL`, `MariaDB`, `PostgreSQL`, `Redis`, `Composer`, `Mailpit`, `MinIO`) and installs portable archives directly into `bin/<vendor>/<vendor>-<version>/` or via the integrated terminal.
- **Service Supervisor, Auto Virtual Hosts (`*.test`) & Local SSL**:
  Manages service lifecycles with isolated active-vendor `PATH`, live log streaming, automatic Nginx/Caddy vhost generation from `www/`, and local Root CA + wildcard `*.test` certificates (`rcgen`).
- **Docker Studio (`bollard`)**:
  Connects directly to the local Docker daemon to list, start, stop, restart, remove containers, inspect logs, manage images/volumes/networks, and run `docker compose` stacks.
- **Remote Server Environments**:
  Save SSH server profiles, test connectivity, pull `.env` files directly into Bruno `.bru` environments, and open local SSH port-forwarding tunnels.
- **Bruno-Powered API Studio**:
  Design, test, manage, and document APIs using Git-friendly `.bru` collections, variable interpolation, assertions, Markdown docs generation, and `@usebruno/converters` (Postman/OpenAPI).
- **Integrated Cross-Platform PTY Terminal**:
  Built-in terminal (`portable-pty`) preloaded with active vendor `PATH`s and live dashboard telemetry graphs + running logs.

---

## Architecture

```text
├── crates/
│   ├── zestenv-core/       # Laragon layout, TOML config, hosts file, local SSL CA
│   ├── zestenv-vendors/    # 17-vendor API indexers, downloader, portable extractor
│   ├── zestenv-services/   # Process supervisor, vhosts, PTY terminal, remote SSH/tunnels
│   ├── zestenv-docker/     # Docker Engine client (bollard) & Compose helper
│   ├── zestenv-api/        # Native .bru parser/serializer, reqwest runner, docs generator
│   └── zestenv-cli/        # Companion CLI
├── packages/
│   └── bruno-bridge/       # Node.js bridge for Bruno tests & Postman/OpenAPI converters
├── src-tauri/              # Tauri v2 host & IPC commands
└── apps/
    └── desktop/            # React + TypeScript + Vite + Tailwind CSS v4 UI
```

---

## Getting Started

### Prerequisites
- **Rust** (`1.75+` / `cargo`)
- **Node.js** (`20+`) & **pnpm** (`9+`)
- **Docker** (optional, for Docker Studio)

### Run Tests & Build

```bash
# Run Rust workspace unit tests
cargo test --workspace --exclude zestenv-app

# Initialize Laragon-compatible root via CLI
cargo run -p zestenv-cli -- init

# List all supported vendors
cargo run -p zestenv-cli -- vendor

# Install JS dependencies & build desktop frontend
pnpm install
pnpm --filter @zestenv/desktop build
```

---

## Code Signing (GitHub Actions Releases)

To remove Windows SmartScreen and macOS Gatekeeper warnings on public releases, add the following **Repository Secrets** in **Settings → Secrets and variables → Actions**:

- **Windows (Authenticode `.pfx`)**:
  - `WINDOWS_CERTIFICATE`: Base64-encoded `.pfx` code signing certificate
  - `WINDOWS_CERTIFICATE_PASSWORD`: Password for the `.pfx` file
- **macOS (Developer ID + Notarization)**:
  - `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`

