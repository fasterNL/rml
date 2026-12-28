use clap::Args;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn handle(args: ListArgs) {
    let instances = super::instances();
    let names = instances.names().unwrap_or_else(|e| crate::cli::fail(e));
    let all = names.iter().map(|name| (name, instances.get(name)));
    if args.json {
        let out: Vec<_> = all
            .map(|(name, found)| match found {
                Ok(instance) => {
                    let mut json = super::json(&instance);
                    super::add_icon(&instances, name, &mut json);
                    super::add_awaited(&instances, name, &mut json);
                    if let Ok(played) = instances.playtime(name) {
                        json["playtime"] = super::playtime::json(&played);
                    }
                    json
                }
                Err(e) => serde_json::json!({"name": name, "error": e.to_string()}),
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if names.is_empty() {
        eprintln!("no instances in {}", instances.root().display());
    }
    for (name, found) in all {
        match found {
            Ok(instance) => {
                // A column only for what was played
                let played = instances
                    .playtime(name)
                    .ok()
                    .filter(|played| played.launches > 0)
                    .map(|played| {
                        format!(
                            "\tplayed {}",
                            super::playtime::duration(played.total_seconds)
                        )
                    })
                    .unwrap_or_default();
                let waits = match super::awaited(&instances, name) {
                    0 => String::new(),
                    waits => format!("\tunfinished, {waits} for a browser"),
                };
                println!(
                    "{}\t{}{played}{waits}",
                    sanitize(name),
                    super::summary(&instance)
                );
            }
            Err(e) => println!("{}\tbroken: {}", sanitize(name), printable(e)),
        }
    }
}
