use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    Init {
        #[arg(default_value = ".")]
        directory: PathBuf,
    },
    Scan {
        #[arg(default_value = ".")]
        directory: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        full_rehash: bool, 
        #[arg(long)]
        json: bool,
    },
    Diff {
        snapshot1: PathBuf,
        snapshot2: PathBuf,
        #[arg(long)]
        json: bool, 
        #[arg(long)]
        show_unchanged: bool,
    },
    Check {
        #[arg(default_value = ".")]
        directory: PathBuf,
        #[arg(short, long)]
        snapshot: Option<PathBuf>,
        #[arg(long)]
        json: bool, 
        #[arg(long)]
        show_unchanged: bool,
        #[arg(long)]
        full_rehash: bool,
    },
    List {
        snapshot: PathBuf,
        #[arg(short, long)]
        entries: bool,
        #[arg(long)]
        json: bool,
    },
    Verify {
        snapshot: PathBuf,
    },
}
