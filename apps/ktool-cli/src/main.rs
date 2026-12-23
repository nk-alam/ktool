mod commands;

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use clap::Parser;
use commands::{Cli, Commands};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let cli = Cli::parse();
    ktool_core::secrets::enable();

    match cli.command {
        Commands::Sign(args) => commands::sign::execute(args).await?,
        Commands::MachO(args) => commands::macho::execute(args).await?,
        Commands::Account(args) => commands::account::execute(args).await?,
        Commands::Device(args) => commands::device::execute(args).await?,
    }

    Ok(())
}

pub fn get_data_path() -> PathBuf {
    let base = if cfg!(windows) {
        env::var("APPDATA").unwrap()
    } else {
        env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| env::var("HOME").unwrap() + "/.config")
    };

    let dir = Path::new(&base).join("kTool");
    let legacy_aether = Path::new(&base).join("AetherSign");
    let legacy_plume = Path::new(&base).join("PlumeImpactor");
    if !dir.exists() {
        let src = if legacy_aether.exists() {
            Some(legacy_aether)
        } else if legacy_plume.exists() {
            Some(legacy_plume)
        } else {
            None
        };
        if let Some(legacy) = src {
            let _ = fs::create_dir_all(&dir);
            let old_acc = legacy.join("accounts.json");
            let new_acc = dir.join("accounts.json");
            if old_acc.exists() && !new_acc.exists() {
                let _ = fs::copy(&old_acc, &new_acc);
            }
        }
    }

    fs::create_dir_all(&dir).ok();

    dir
}
