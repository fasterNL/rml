use clap::{Args, Subcommand};
use std::path::PathBuf;

use rmlib::extra::resman::mods as rm;

use crate::cli::text::printable;

#[derive(Args, Debug, Clone)]
pub struct LockArgs {
    #[command(subcommand)]
    pub command: LockCommand,
    #[arg(long = "game-path", value_name = "DIR", global = true)]
    pub game_path: Option<PathBuf>,
    #[arg(
        long,
        value_name = "DIR",
        global = true,
        help = "Explicit mods directory"
    )]
    pub dir: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        value_name = "PATH",
        help = "Lock file (default: <mods-dir>/rml-mods.lock.json)"
    )]
    pub lock_file: Option<PathBuf>,
    #[arg(short = 'j', long, global = true, help = "Print results as JSON")]
    pub json: bool,
}

#[derive(Subcommand, Debug, Clone, Copy)]
pub enum LockCommand {
    /// Write a snapshot of installed mod files and hashes
    Create,
    /// Compare installed mod files with a saved snapshot
    Verify,
}

pub fn handler(args: LockArgs) {
    let mods_dir = args.dir.map(musutils::fs::expand).unwrap_or_else(|| {
        super::super::game_directory(args.game_path.as_deref())
            .unwrap_or_else(|e| crate::cli::fail(e))
            .join("mods")
    });
    let lock_file = args
        .lock_file
        .map(musutils::fs::expand)
        .unwrap_or_else(|| mods_dir.join("rml-mods.lock.json"));

    match args.command {
        LockCommand::Create => {
            let lock = rm::create_lock(&mods_dir).unwrap_or_else(|e| crate::cli::fail(e));
            rm::save_lock(&lock_file, &lock).unwrap_or_else(|e| crate::cli::fail(e));
            if args.json {
                println!(
                    "{}",
                    serde_json::json!({"lock_file":lock_file,"mods":lock.entries.len()})
                );
            } else {
                println!(
                    "Saved {} mod entries to {}",
                    lock.entries.len(),
                    printable(lock_file.display())
                );
            }
        }
        LockCommand::Verify => {
            let lock = rm::load_lock(&lock_file).unwrap_or_else(|e| crate::cli::fail(e));
            let report = rm::verify_lock(&mods_dir, &lock).unwrap_or_else(|e| crate::cli::fail(e));
            if args.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
            } else if report.is_clean() {
                println!(
                    "Installed mod files match {}",
                    printable(lock_file.display())
                );
            } else {
                println!(
                    "Missing: {:?}\nChanged: {:?}\nExtra: {:?}",
                    report.missing, report.changed, report.extra
                );
            }
            if !report.is_clean() {
                std::process::exit(1);
            }
        }
    }
}
