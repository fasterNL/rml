//! `rml resman add`: files of any kind.

use std::path::PathBuf;

use clap::{Args, ValueHint};
#[cfg(any(feature = "instances", feature = "server"))]
use clap_complete::engine::ArgValueCompleter;
use serde_json::json;

use crate::cli::text::sanitize;
use crate::shared::adding::{self, Place};

#[derive(Args, Debug, Clone)]
pub struct DetectedArgs {
    #[arg(
        value_name = "FILE",
        required = true,
        value_hint = ValueHint::AnyPath,
        help = "Mods, plugins, resource or shader packs, worlds or data packs; an existing one is never replaced"
    )]
    pub files: Vec<PathBuf>,

    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with = "game_path",
        help = "Add to this instance",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory to add to"
    )]
    pub game_path: Option<PathBuf>,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "instance_name"],
        help = "Add to a server of yours",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,

    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

fn place(args: &DetectedArgs) -> Result<Place, String> {
    #[cfg(feature = "server")]
    if let Some(name) = &args.server {
        // Said once rather than for every file
        rmlib::extra::server::Servers::load()
            .and_then(|servers| servers.get(name))
            .map_err(|e| e.to_string())?;
        return Ok(Place::Server(name.clone()));
    }
    #[cfg(feature = "instances")]
    if let Some(name) = &args.instance_name {
        let instances = crate::cli::commands::instance::instances();
        let instance = instances.get(name).map_err(|e| e.to_string())?;
        return Ok(Place::Directory(instance.dir));
    }
    super::game_directory(args.game_path.as_deref()).map(Place::Directory)
}

pub fn handle(args: DetectedArgs) {
    let place = place(&args).unwrap_or_else(|e| crate::cli::fail(e));
    let (mut added, mut failed) = (Vec::new(), Vec::new());
    for file in &args.files {
        let file = musutils::fs::expand(file);
        let done = adding::plan(&file, &place).and_then(|plan| adding::carry_out(plan, false));
        match done {
            Ok(text) => {
                if !args.json {
                    println!("{}: {text}", musutils::types::Status::Ok.as_colored_str());
                }
                added.push(json!({"file": file, "message": text}));
            }
            Err(e) => {
                let e = sanitize(&e);
                if !args.json {
                    eprintln!(
                        "{}: {}: {e}",
                        musutils::types::Status::Err.for_stderr(),
                        sanitize(&file.display().to_string())
                    );
                }
                failed.push(json!({"file": file, "error": e}));
            }
        }
    }
    if args.json {
        println!("{}", json!({"added": added, "failed": failed}));
    }
    if !failed.is_empty() {
        std::process::exit(1);
    }
}
