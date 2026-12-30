use clap::{Parser, Subcommand};
use zestenv_core::{LaragonLayout, TargetPlatform, VendorId, ZestEnvConfig};
use zestenv_docker::DockerManager;
use zestenv_vendors::VendorRegistry;

#[derive(Parser)]
#[command(name = "zestenv", about = "ZestEnv cross-platform local development environment CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize Laragon-compatible ZestEnv folder structure
    Init {
        #[arg(long)]
        root: Option<String>,
    },
    /// List all supported vendors or fetch versions (oldest to latest)
    Vendor {
        #[arg(long)]
        list_versions: Option<String>,
    },
    /// Show Docker daemon status and containers
    DockerStatus,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Init { root } => {
            let layout = match root {
                Some(r) => LaragonLayout::new(r),
                None => LaragonLayout::new(LaragonLayout::default_root()),
            };
            layout.init_directories()?;
            let cfg = ZestEnvConfig::load_or_create(&layout.config_file())?;
            println!("Initialized ZestEnv at {}", layout.root().display());
            println!("Config: {}", layout.config_file().display());
            println!("Domain suffix: *.{}", cfg.domain_suffix);
        }
        Commands::Vendor { list_versions } => {
            let reg = VendorRegistry::new();
            if let Some(name) = list_versions {
                let vendor: VendorId = serde_json::from_str(&format!("\"{}\"", name.to_lowercase()))?;
                let versions = reg.fetch_versions(vendor, TargetPlatform::current()).await?;
                for v in versions {
                    println!("{} (lts={}, eol={})", v.version, v.lts, v.eol);
                }
            } else {
                for v in reg.list_vendors() {
                    println!("{:<12} | {:?} | {}", v.id, v.category, v.display_name);
                }
            }
        }
        Commands::DockerStatus => {
            let docker = DockerManager::new();
            let status = docker.status().await;
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
    }
    Ok(())
}
