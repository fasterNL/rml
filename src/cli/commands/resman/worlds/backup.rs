use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::core::cancellation::CancellationToken;
use rmlib::extra::resman::worlds::BackupOptions;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug, Clone)]
pub struct BackupArgs {
    #[arg(
        help = "World folder in saves (default: every world)",
        add = ArgValueCompleter::new(crate::cli::completion::world_names)
    )]
    pub world: Option<String>,

    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Keep only the N newest backups of each world backed up"
    )]
    pub keep: Option<u32>,

    #[arg(long, help = "Back up a world that a running game has open")]
    pub force: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: BackupArgs) {
    let super::Opened { worlds, label, .. } = super::open(&args.target);
    let names = match args.world {
        Some(world) => vec![world],
        None => worlds.names().unwrap_or_else(|e| crate::cli::fail(e)),
    };
    if names.is_empty() {
        eprintln!("no worlds in {label}");
    }
    let mut options = BackupOptions::default();
    options.force = args.force;
    let mut failed = false;
    for name in names {
        let shown = sanitize(&name);
        let percent = super::Percent::of(format_args!("backing up world '{shown}'"));
        let made = worlds.backup_with_cancel(&name, &options, &CancellationToken::new(), |p| {
            percent.show(p)
        });
        drop(percent);
        match made {
            Ok(backup) => {
                for path in &backup.skipped {
                    eprintln!(
                        "{}: not in the backup (a link or special file): {}",
                        Status::Warn.for_stderr(),
                        printable(path.display())
                    );
                }
                println!(
                    "{}: backed up '{shown}' as {} ({}) to {}",
                    Status::Ok.as_colored_str(),
                    backup.id,
                    super::size(backup.size),
                    printable(backup.path.display())
                );
                if let Some(keep) = args.keep {
                    match worlds.rotate(&name, keep, None) {
                        Ok(removed) if removed.is_empty() => {}
                        Ok(removed) => println!(
                            "{}: removed {} old backups of '{shown}'",
                            Status::Inf.as_colored_str(),
                            removed.len()
                        ),
                        Err(e) => {
                            failed = true;
                            crate::cli::print_error(e);
                        }
                    }
                }
            }
            Err(e) => {
                failed = true;
                crate::cli::print_error(e);
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
