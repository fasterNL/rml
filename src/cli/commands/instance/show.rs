use clap::Args;
use clap_complete::engine::ArgValueCompleter;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug)]
pub struct ShowArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn handle(args: ShowArgs) {
    let instances = super::instances();
    let instance = instances
        .get(&args.name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let mut json = super::json(&instance);
    if let Ok(Some(keep)) = instances.world_backup_keep(&args.name) {
        json["config"]["backup_worlds"] = keep.into();
    }
    match instances.icon(&args.name) {
        Ok(Some(icon)) => json["config"]["icon"] = icon.into(),
        Ok(None) => {}
        Err(e) => eprintln!("warning: {}", printable(e)),
    }
    match instances.launch_settings(&args.name) {
        Ok(stored) => {
            if let Some(wrapper) = stored.wrapper {
                json["config"]["wrapper"] = wrapper.into();
            }
            if !stored.env.is_empty() {
                json["config"]["env"] = serde_json::json!(stored.env);
            }
            if let Some(size) = stored.window {
                json["config"]["window"] = format!("{}x{}", size.width, size.height).into();
            }
        }
        Err(e) => eprintln!("warning: {}", printable(e)),
    }
    super::add_awaited(&instances, &args.name, &mut json);
    let played = instances.playtime(&args.name);
    if let Ok(played) = &played {
        json["playtime"] = super::playtime::json(played);
    }
    if args.json {
        println!("{json}");
        return;
    }
    println!("name: {}", instance.name);
    println!("path: {}", instance.dir.display());
    if let Some(pack) = &instance.pack {
        println!("pack: {} {}", sanitize(&pack.name), sanitize(&pack.version));
    }
    let waits = super::awaited(&instances, &args.name);
    if waits > 0 {
        println!(
            "unfinished: {waits} of its files only a browser may download; {}",
            super::finish(&args.name)
        );
    }
    for (key, value) in json["config"].as_object().into_iter().flatten() {
        match value.as_str() {
            Some(text) => println!("{key}: {}", sanitize(&text.replace('\n', " "))),
            None => println!("{key}: {}", printable(value)),
        }
    }
    match played {
        Ok(played) if played.launches > 0 => {
            if let Some(last) = played.last_played {
                println!("last played: {} UTC", super::snapshot::date(last));
            }
            println!(
                "playtime: {} (last session {}, launches: {})",
                super::playtime::duration(played.total_seconds),
                super::playtime::duration(played.last_session_seconds),
                played.launches
            );
        }
        Ok(_) => {}
        Err(e) => eprintln!("warning: playtime: {}", printable(e)),
    }
}
