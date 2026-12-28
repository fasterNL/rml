use clap::Args;
use clap_complete::engine::ArgValueCompleter;

use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct BackupsArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::world_names))]
    pub world: Option<String>,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: BackupsArgs) {
    let super::Opened { worlds, label, .. } = super::open(&args.target);
    let names = match args.world {
        Some(world) => vec![world],
        None => worlds
            .backed_up_names()
            .unwrap_or_else(|e| crate::cli::fail(e)),
    };
    let all: Vec<_> = names
        .iter()
        .flat_map(|name| worlds.backups(name).unwrap_or_else(|e| crate::cli::fail(e)))
        .collect();
    if args.json {
        let out: Vec<_> = all.iter().map(super::backup_json).collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if all.is_empty() {
        eprintln!("no backups in {label}");
    }
    for backup in all {
        println!(
            "{}\t{}\t{}\t{}",
            sanitize(&backup.world),
            sanitize(&backup.id),
            super::size(backup.size),
            backup.reason.as_str()
        );
    }
}
