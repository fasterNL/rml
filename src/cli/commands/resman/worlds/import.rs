use std::path::PathBuf;

use clap::{Args, ValueHint};
use musutils::types::Status;

use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct ImportArgs {
    #[arg(
        value_name = "SOURCE",
        value_hint = ValueHint::AnyPath,
        help = "A world folder, or a zip file of one (a backup too)"
    )]
    pub source: PathBuf,

    #[arg(
        long,
        value_name = "NAME",
        help = "Folder name of the world (default: its own, numbered if taken)"
    )]
    pub name: Option<String>,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: ImportArgs) {
    let super::Opened { worlds, label, .. } = super::open(&args.target);
    let source = musutils::fs::expand(&args.source);
    let made = worlds
        .import(&source, args.name.as_deref())
        .unwrap_or_else(|e| crate::cli::fail(e));
    for path in &made.skipped {
        eprintln!(
            "{}: not copied (a link or special file): {}",
            Status::Warn.for_stderr(),
            sanitize(&path.display().to_string())
        );
    }
    println!(
        "{}: imported world '{}' into {label}",
        Status::Ok.as_colored_str(),
        sanitize(&made.name)
    );
}
