use crate::cli::fail;
use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use musutils::types::Status;
use rmlib::core::config::{Paths, get_instances_path, get_servers_path, set_path};

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Print the location of paths.json
    Path,
    /// Show effective directories
    Show,
    /// Store a directory in paths.json; files are not moved
    Set {
        #[arg(value_enum, help = "Which directory")]
        key: PathKey,
        #[arg(help = "The directory; a relative one is made absolute")]
        path: PathBuf,
    },
    /// Put the default directory back in paths.json
    Unset {
        #[arg(value_enum, help = "Which directory")]
        key: PathKey,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum PathKey {
    #[value(alias = "versions_path")]
    Versions,
    #[value(alias = "assets_path")]
    Assets,
    #[value(alias = "libs_path")]
    Libs,
    #[value(alias = "auth_path")]
    Auth,
    #[value(alias = "runtime_path")]
    Runtime,
    #[value(alias = "instances_path")]
    Instances,
    #[value(alias = "servers_path")]
    Servers,
}

impl PathKey {
    fn name(self) -> &'static str {
        match self {
            PathKey::Versions => "versions_path",
            PathKey::Assets => "assets_path",
            PathKey::Libs => "libs_path",
            PathKey::Auth => "auth_path",
            PathKey::Runtime => "runtime_path",
            PathKey::Instances => "instances_path",
            PathKey::Servers => "servers_path",
        }
    }
}

/// The path to store: as given, but not dependent on the current directory.
fn stored(path: PathBuf) -> String {
    let path = if path.is_relative() && !path.as_os_str().is_empty() && !path.starts_with("~") {
        musutils::fs::expand(path)
    } else {
        path
    };
    path.into_os_string()
        .into_string()
        .unwrap_or_else(|_| fail("the path is not valid UTF-8"))
}

fn write(key: PathKey, value: Option<String>) {
    set_path(key.name(), value.as_deref()).unwrap_or_else(|e| fail(e));
    match value {
        Some(value) => println!("{}: {} = {value}", Status::Ok.as_colored_str(), key.name()),
        None => println!(
            "{}: {} is the default again",
            Status::Ok.as_colored_str(),
            key.name()
        ),
    }
}
pub fn handle(command: ConfigCommand) {
    match command {
        ConfigCommand::Path => println!(
            "{}",
            musutils::fs::config::config_path("rml", "paths.json").display()
        ),
        ConfigCommand::Show => {
            let p = Paths::load().unwrap_or_else(|e| fail(e));
            let instances = get_instances_path().unwrap_or_else(|e| fail(e));
            let servers = get_servers_path().unwrap_or_else(|e| fail(e));
            println!(
                "{}",
                serde_json::json!({
                    "versions": p.versions_pathbuf(),
                    "assets": p.assets_pathbuf(),
                    "libs": p.libs_pathbuf(),
                    "auth": p.auth_pathbuf(),
                    "runtime": p.runtime_pathbuf(),
                    "instances": musutils::fs::expand(instances),
                    "servers": musutils::fs::expand(servers),
                })
            )
        }
        ConfigCommand::Set { key, path } => write(key, Some(stored(path))),
        ConfigCommand::Unset { key } => write(key, None),
    }
}
pub async fn doctor(network: bool) {
    println!("  /\\_/\\");
    println!(" ( o.o )");
    println!("  > ^ <");
    println!("  meow~");
    let p = Paths::load().unwrap_or_else(|e| fail(e));
    let mut ok = true;
    for path in [
        p.versions_pathbuf(),
        p.assets_pathbuf(),
        p.libs_pathbuf(),
        p.auth_pathbuf(),
    ] {
        let writable = path
            .ancestors()
            .find(|dir| dir.exists())
            .is_some_and(|dir| dir.is_dir() && tempfile::tempfile_in(dir).is_ok());
        println!(
            "{}  {}",
            if writable {
                Status::Ok.as_colored_str()
            } else {
                Status::Warn.as_colored_str()
            },
            path.display()
        );
        ok &= writable;
    }
    match std::process::Command::new("java").arg("-version").output() {
        Ok(out) if out.status.success() => {
            println!(
                "{}: {}",
                Status::Ok.as_colored_str(),
                String::from_utf8_lossy(&out.stderr).trim()
            )
        }
        _ => {
            ok = false;
            eprintln!(
                "{}: Java unavailable on PATH",
                Status::Warn.as_colored_str()
            );
        }
    }
    if network {
        match rmlib::core::version::fetch_list().await {
            Ok(_) => println!(
                "{}: Minecraft manifest reachable",
                Status::Ok.as_colored_str()
            ),
            Err(e) => fail(e),
        }
    }
    if !ok {
        std::process::exit(1)
    }
}
