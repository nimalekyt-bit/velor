#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use updater::{atomic_swap_with_backup, rollback_from_backup};

#[derive(Debug, Parser)]
#[command(name = "velor-updater")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    Swap {
        #[arg(long)]
        current: PathBuf,
        #[arg(long)]
        staged: PathBuf,
    },
    Rollback {
        #[arg(long)]
        current: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Some(Cmd::Swap { current, staged }) => {
            if let Err(err) = atomic_swap_with_backup(&current, &staged) {
                eprintln!("swap failed: {err}");
                std::process::exit(1);
            }
        }
        Some(Cmd::Rollback { current }) => {
            if let Err(err) = rollback_from_backup(&current) {
                eprintln!("rollback failed: {err}");
                std::process::exit(1);
            }
        }
        None => {}
    }
}
