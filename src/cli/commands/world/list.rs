use clap::Args;
use clap_complete::engine::ArgValueCompleter;

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub instance: String,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn handle(args: ListArgs) {
    let (_, worlds) = super::open(&args.instance);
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
        eprintln!("no worlds in '{}'", args.instance);
    }
    for world in list {
        println!(
            "{}\t{}\tbackups: {}{}",
            world.name,
            super::size(world.size),
            world.backups,
            if world.in_use { "\tin use" } else { "" }
        );
    }
}
