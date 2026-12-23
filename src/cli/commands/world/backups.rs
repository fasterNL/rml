use clap::Args;
use clap_complete::engine::ArgValueCompleter;

#[derive(Args, Debug)]
pub struct BackupsArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub instance: String,

    #[arg(add = ArgValueCompleter::new(crate::cli::completion::world_names))]
    pub world: Option<String>,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn handle(args: BackupsArgs) {
    let (_, worlds) = super::open(&args.instance);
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
        eprintln!("no backups in '{}'", args.instance);
    }
    for backup in all {
        println!(
            "{}\t{}\t{}\t{}",
            backup.world,
            backup.id,
            super::size(backup.size),
            backup.reason.as_str()
        );
    }
}
