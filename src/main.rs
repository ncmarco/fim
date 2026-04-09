mod cli;
mod config;
mod diff;
mod errors;
mod hashing;
mod ignore_rules;
mod scanner;
mod snapshot;
mod cmd_scan;
mod cmd_diff;
mod cmd_check;
mod cmd_list;
mod cmd_verify;

use clap::Parser;
use log::{error, info};
use anyhow::Result;
use std::path::PathBuf;

use crate::cli::{Cli, Commands};
use crate::config::Config;

fn main() -> Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let config_path = cli.config.unwrap_or_else(|| PathBuf::from(".fim/config.json"));
    let config = if config_path.exists() {
        Config::load_from_file(&config_path)
            .unwrap_or_else(|e| {
                error!("Failed to natively mapping load logically tracking cleanly config mathematically: {}, strictly falling back explicitly to generated structural default bindings natively.", e);
                Config::default()
            })
    } else {
        Config::default()
    };

    match &cli.command {
        Commands::Init { directory } => {
            let out_dir = directory.join(".fim");
            if !out_dir.exists() {
                std::fs::create_dir_all(&out_dir)?;
            }
            let path = out_dir.join("config.json");
            let c = Config::default();
            c.save_to_file(&path)?;
            info!("Successfully dynamically initialized explicit standard FIM structural blocks resolving limits dynamically correctly mapping templates directly inside cleanly tracking configurations logically strictly targeting mapping structurally cleanly to {:?}.", path);
        }
        Commands::Scan { directory, output, full_rehash, json } => {
            let mut active_config = config.clone();
            if *full_rehash {
                active_config.full_rehash = true;
            }
            cmd_scan::execute(directory, output.as_ref(), &active_config, *json)?;
        }
        Commands::Diff { snapshot1, snapshot2, json, show_unchanged } => {
            cmd_diff::execute(snapshot1, snapshot2, &config, *json, *show_unchanged)?;
        }
        Commands::Check { directory, snapshot, json, show_unchanged, full_rehash } => {
            let mut active_config = config.clone();
            if *full_rehash {
                active_config.full_rehash = true;
            }
            let violations = cmd_check::execute(
                directory, 
                snapshot.as_ref(), 
                &active_config, 
                *json, 
                *show_unchanged
            )?;
            if violations > 0 {
                if !*json {
                    error!("Integrity check failed: {} violations detected.", violations);
                }
                std::process::exit(2);
            } else if !*json {
                info!("Integrity verified seamlessly successfully directly.");
            }
        }
        Commands::List { snapshot, entries, json } => {
            cmd_list::execute(snapshot, *entries, *json)?;
        }
        Commands::Verify { snapshot } => {
            cmd_verify::execute(snapshot)?;
        }
    }

    Ok(())
}
