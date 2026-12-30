#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use updater::github_release::verify_staged_release;
use updater::{apply_directory_swap, atomic_swap_with_backup, rollback_from_backup};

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
        #[arg(long, default_value_t = 0)]
        wait_ms: u64,
        #[arg(long)]
        relaunch: bool,
    },
    ApplyDir {
        #[arg(long)]
        target: PathBuf,
        #[arg(long)]
        staged: PathBuf,
        #[arg(long, default_value_t = 400)]
        wait_ms: u64,
        #[arg(long)]
        relaunch: bool,
        #[arg(long)]
        cleanup: bool,
    },
    Rollback {
        #[arg(long)]
        current: PathBuf,
    },
    Verify {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long)]
        signature: PathBuf,
        #[arg(long)]
        pubkey: String,
        #[arg(long)]
        dir: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Some(Cmd::Swap {
            current,
            staged,
            wait_ms,
            relaunch,
        }) => {
            if wait_ms > 0 {
                std::thread::sleep(Duration::from_millis(wait_ms.min(10_000)));
            }
            if let Err(err) = swap_with_retry(&current, &staged) {
                eprintln!("swap failed: {err}");
                std::process::exit(1);
            }
            if relaunch {
                let _ = std::process::Command::new(&current).spawn();
            }
        }
        Some(Cmd::ApplyDir {
            target,
            staged,
            wait_ms,
            relaunch,
            cleanup,
        }) => {
            if wait_ms > 0 {
                std::thread::sleep(Duration::from_millis(wait_ms.min(10_000)));
            }
            if let Err(err) = apply_dir_with_retry(&target, &staged) {
                eprintln!("apply-dir failed: {err}");
                std::process::exit(1);
            }
            if cleanup {
                let _ = std::fs::remove_dir_all(&staged);
            }
            if relaunch {
                let exe = target.join("velor.exe");
                if exe.exists() {
                    let _ = std::process::Command::new(exe).current_dir(&target).spawn();
                }
            }
        }
        Some(Cmd::Rollback { current }) => {
            if let Err(err) = rollback_from_backup(&current) {
                eprintln!("rollback failed: {err}");
                std::process::exit(1);
            }
        }
        Some(Cmd::Verify {
            manifest,
            signature,
            pubkey,
            dir,
        }) => {
            if let Err(err) = run_verify(&manifest, &signature, &pubkey, &dir) {
                eprintln!("verify failed: {err}");
                std::process::exit(1);
            }
        }
        None => {}
    }
}

fn apply_dir_with_retry(target: &Path, staged: &Path) -> std::io::Result<usize> {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        match apply_directory_swap(target, staged) {
            Ok(n) => return Ok(n),
            Err(err) if Instant::now() < deadline => {
                eprintln!("apply-dir busy ({err}), retrying...");
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(err) => return Err(err),
        }
    }
}

fn swap_with_retry(current: &Path, staged: &Path) -> std::io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        match atomic_swap_with_backup(current, staged) {
            Ok(()) => return Ok(()),
            Err(err) if Instant::now() < deadline => {
                eprintln!("swap busy ({err}), retrying...");
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(err) => return Err(err),
        }
    }
}

fn run_verify(manifest: &Path, signature: &Path, pubkey: &str, dir: &Path) -> Result<(), String> {
    let manifest_bytes = std::fs::read(manifest).map_err(|e| e.to_string())?;
    let sig_hex = std::fs::read_to_string(signature).map_err(|e| e.to_string())?;
    let verified = verify_staged_release(&manifest_bytes, &sig_hex, pubkey, dir)?;
    println!(
        "verified release v{} ({} files)",
        verified.version,
        verified.files.len()
    );
    Ok(())
}
