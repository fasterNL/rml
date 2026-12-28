use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::instances::Playtime;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug)]
pub struct PlaytimeArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: Option<String>,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn duration(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m"),
        _ => format!("{hours}h {minutes}m"),
    }
}

pub fn json(played: &Playtime) -> serde_json::Value {
    serde_json::json!({
        "launches": played.launches,
        "total_seconds": played.total_seconds,
        "last_session_seconds": played.last_session_seconds,
        "last_played": played.last_played,
    })
}

fn line(name: &str, played: &Playtime) -> String {
    let last = played.last_played.map_or_else(
        || "never played".to_string(),
        |at| format!("last played {} UTC", super::snapshot::date(at)),
    );
    format!(
        "{}\t{}\t{last}\tlaunches: {}",
        sanitize(name),
        duration(played.total_seconds),
        played.launches
    )
}

pub fn handle(args: PlaytimeArgs) {
    let instances = super::instances();
    let single = args.name.is_some();
    let names = match args.name {
        Some(name) => vec![name],
        None => instances.names().unwrap_or_else(|e| crate::cli::fail(e)),
    };
    let mut out = Vec::new();
    for name in &names {
        match instances.playtime(name) {
            Ok(played) if args.json => {
                let mut value = json(&played);
                value["name"] = name.as_str().into();
                out.push(value);
            }
            Ok(played) => println!("{}", line(name, &played)),
            Err(e) if single => crate::cli::fail(e),
            Err(e) if args.json => {
                out.push(serde_json::json!({"name": name, "error": e.to_string()}))
            }
            Err(e) => println!("{}\tbroken: {}", sanitize(name), printable(e)),
        }
    }
    if args.json {
        match out.pop() {
            Some(only) if single => println!("{only}"),
            last => {
                out.extend(last);
                println!("{}", serde_json::Value::from(out));
            }
        }
    }
}
