use clap::Args;

use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct ListArgs {
    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: ListArgs) {
    let super::Opened { worlds, label, .. } = super::open(&args.target);
    let list = worlds.list().unwrap_or_else(|e| crate::cli::fail(e));
    if args.json {
        let out: Vec<_> = list
            .iter()
            .map(|world| {
                serde_json::json!({
                    "name": world.name,
                    "path": world.path,
                    "size": world.size,
                    "modified": world.modified.map(super::seconds),
                    "in_use": world.in_use,
                    "backups": world.backups,
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if list.is_empty() {
        eprintln!("no worlds in {label}");
    }
    for world in list {
        println!(
            "{}\t{}\tbackups: {}{}",
            sanitize(&world.name),
            super::size(world.size),
            world.backups,
            if world.in_use { "\tin use" } else { "" }
        );
    }
}
