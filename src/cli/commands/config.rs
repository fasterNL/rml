use crate::cli::fail;
use crate::cli::text::{sanitize, sanitize_lines};
use std::path::{Path, PathBuf};

use clap::{Subcommand, ValueEnum};
use musutils::types::Status;
use rmlib::core::cancellation::CancellationToken;
use rmlib::core::config::{Paths, get_instances_path, get_servers_path, set_path};
use rmlib::core::dir_size::{DataDir, data_dirs, dir_size};
use rmlib::core::java::{JavaInstall, JavaKind, available_java};

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Print the location of paths.json
    Path,
    /// Show effective directories
    Show {
        #[arg(long, help = "Also count how much each data directory takes")]
        sizes: bool,
    },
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
        ConfigCommand::Show { sizes } => {
            let p = Paths::load().unwrap_or_else(|e| fail(e));
            let instances = get_instances_path().unwrap_or_else(|e| fail(e));
            let servers = get_servers_path().unwrap_or_else(|e| fail(e));
            let mut shown = serde_json::json!({
                    "versions": p.versions_pathbuf(),
                    "assets": p.assets_pathbuf(),
                    "libs": p.libs_pathbuf(),
                    "auth": p.auth_pathbuf(),
                    "runtime": p.runtime_pathbuf(),
                    "instances": musutils::fs::expand(instances),
                    "servers": musutils::fs::expand(servers),
            });
            if sizes {
                shown["sizes"] = data_sizes();
            }
            println!("{shown}")
        }
        ConfigCommand::Set { key, path } => write(key, Some(stored(path))),
        ConfigCommand::Unset { key } => write(key, None),
    }
}
/// What each data directory takes, by the names of `config show`.
fn data_sizes() -> serde_json::Value {
    // Ctrl+C ends the process, so nothing has to cancel this
    let cancel = CancellationToken::new();
    let sizes = data_dirs()
        .unwrap_or_else(|e| fail(e))
        .into_iter()
        .filter_map(|(kind, dir)| {
            let size = dir_size(&dir, &cancel)?;
            let value = serde_json::json!({
                "bytes": size.bytes, "files": size.files, "unreadable": size.unreadable,
            });
            Some((dir_name(kind)?.to_string(), value))
        });
    serde_json::Value::Object(sizes.collect())
}

fn dir_name(kind: DataDir) -> Option<&'static str> {
    Some(match kind {
        DataDir::Versions => "versions",
        DataDir::Assets => "assets",
        DataDir::Libraries => "libs",
        DataDir::Runtimes => "runtime",
        DataDir::Instances => "instances",
        DataDir::Servers => "servers",
        _ => return None,
    })
}

/// The first directory that exists, from the path up, takes new files.
pub(crate) fn writable(path: &Path) -> bool {
    path.ancestors()
        .find(|dir| dir.exists())
        .is_some_and(|dir| dir.is_dir() && tempfile::tempfile_in(dir).is_ok())
}

/// The runtimes in the runtime directory whose `java` is there.
pub(crate) fn managed_java(runtime_path: &Path) -> Vec<JavaInstall> {
    let mut found = available_java(runtime_path);
    found.retain(|java| java.kind == JavaKind::Managed && java.executable.is_file());
    found
}

pub async fn doctor(network: bool, json: bool) {
    if !json {
        println!("  /\\_/\\");
        println!(" ( o.o )");
        println!("  > ^ <");
        println!("  meow~");
    }
    let p = Paths::load().unwrap_or_else(|e| fail(e));
    let mut ok = true;
    let mut checks = Vec::new();
    for (name, path) in [
        ("versions", p.versions_pathbuf()),
        ("assets", p.assets_pathbuf()),
        ("libs", p.libs_pathbuf()),
        ("auth", p.auth_pathbuf()),
    ] {
        let writable = writable(&path);
        if !json {
            println!(
                "{}  {}",
                if writable {
                    Status::Ok.as_colored_str()
                } else {
                    Status::Warn.as_colored_str()
                },
                path.display()
            );
        }
        checks.push(serde_json::json!({
            "check": "directory", "name": name, "path": path, "ok": writable,
        }));
        ok &= writable;
    }

    let on_path = match std::process::Command::new("java").arg("-version").output() {
        Ok(out) if out.status.success() => {
            Some(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
        _ => None,
    };
    let managed = managed_java(&p.runtime_pathbuf());
    match &on_path {
        Some(version) if !json => println!(
            "{}: {}",
            Status::Ok.as_colored_str(),
            sanitize_lines(version)
        ),
        None if !json => eprintln!(
            "{}: Java unavailable on PATH",
            Status::Warn.as_colored_str()
        ),
        _ => {}
    }
    if !json {
        for java in &managed {
            println!(
                "{}: Java {} in the runtime directory ({})",
                Status::Ok.as_colored_str(),
                sanitize(java.version.trim()),
                sanitize(&java.name)
            );
        }
    }
    // Either is enough to run the game
    let java = on_path.is_some() || !managed.is_empty();
    let runtimes: Vec<_> = managed
        .iter()
        .map(|java| {
            serde_json::json!({
                "name": java.name,
                "version": java.version.trim(),
                "executable": java.executable,
            })
        })
        .collect();
    checks.push(serde_json::json!({
        "check": "java", "ok": java, "on_path": on_path, "runtimes": runtimes,
    }));
    ok &= java;

    if network {
        let error = rmlib::core::version::fetch_list().await.err();
        match &error {
            None if !json => println!(
                "{}: Minecraft manifest reachable",
                Status::Ok.as_colored_str()
            ),
            Some(e) if !json => fail(e),
            _ => {}
        }
        checks.push(serde_json::json!({
            "check": "manifest", "ok": error.is_none(), "error": error.as_ref().map(|e| e.to_string()),
        }));
        ok &= error.is_none();
    }
    if json {
        println!("{}", serde_json::json!({"ok": ok, "checks": checks}));
    }
    if !ok {
        std::process::exit(1)
    }
}
