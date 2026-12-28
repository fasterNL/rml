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
    let (screenshots, label) = super::open_target(&args.target);
    let list = screenshots.list().unwrap_or_else(|e| crate::cli::fail(e));
    if args.json {
        let out: Vec<_> = list
            .iter()
            .map(|shot| {
                serde_json::json!({
                    "name": shot.name,
                    "path": shot.path,
                    "size": shot.size,
                    "modified": shot.modified.map(super::seconds),
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if list.is_empty() {
        eprintln!("no screenshots in {label}");
    }
    for shot in list {
        let date = shot
            .modified
            .map(super::seconds)
            .map_or_else(|| "?".into(), crate::cli::date::date);
        println!(
            "{}\t{date} UTC\t{}",
            sanitize(&shot.name),
            super::size(shot.size)
        );
    }
}
