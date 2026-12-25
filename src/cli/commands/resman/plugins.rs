//! `rml resman plugins`.

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
#[cfg(feature = "server")]
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::resman::plugins::{self, PluginInfo};

use super::OutputFormat;
use crate::cli::fail;
use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct PluginsArgs {
    #[command(subcommand)]
    pub subcommand: PluginsCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum PluginsCommands {
    /// List installed plugins
    List(ListArgs),
    /// Show info for one plugin
    Info(InfoArgs),
    /// Enable a plugin (remove the .disabled suffix)
    Enable(ChangeArgs),
    /// Disable a plugin (append the .disabled suffix)
    Disable(ChangeArgs),
    /// Toggle a plugin's enabled state
    Toggle(ChangeArgs),
    /// Delete a plugin file
    Remove(ChangeArgs),
    /// Copy plugin files in
    Add(AddArgs),
    #[cfg(all(feature = "server", feature = "modrinth"))]
    /// Upgrade the Modrinth plugins of a server
    Upgrade(super::upgrade::PluginsUpgradeArgs),
}

/// Where the plugins are.
#[derive(Args, Debug, Clone)]
pub struct Place {
    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Server directory (plugins are read from <DIR>/plugins)"
    )]
    pub game_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Explicit plugins directory (overrides --game-path)"
    )]
    pub dir: Option<PathBuf>,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "dir"],
        help = "A server of yours (plugins are read from its plugins directory)",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct ListArgs {
    #[command(flatten)]
    pub place: Place,
    #[arg(
        long,
        value_name = "FORMAT",
        value_enum,
        default_value = "table",
        help = "Output format: json | table | plain"
    )]
    pub format: OutputFormat,
    #[arg(short = 'j', long, help = "Output raw JSON")]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct InfoArgs {
    #[arg(
        value_name = "PLUGIN",
        required_unless_present = "file",
        help = "Plugin name or file name"
    )]
    pub name: Option<String>,
    #[arg(long, value_name = "PATH", help = "A single plugin JAR")]
    #[cfg_attr(feature = "server", arg(conflicts_with = "server"))]
    pub file: Option<PathBuf>,
    #[command(flatten)]
    pub place: Place,
    #[arg(
        long,
        value_name = "FORMAT",
        value_enum,
        default_value = "plain",
        help = "Output format: json | table | plain"
    )]
    pub format: OutputFormat,
    #[arg(short = 'j', long, help = "Output raw JSON")]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    #[arg(
        value_name = "FILE",
        required = true,
        value_hint = clap::ValueHint::FilePath,
        help = "Files to copy in; an existing one is never replaced"
    )]
    pub files: Vec<PathBuf>,
    #[command(flatten)]
    pub place: Place,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ChangeArgs {
    #[arg(
        value_name = "PLUGIN",
        required_unless_present = "file",
        help = "Plugin name or file name"
    )]
    pub name: Option<String>,
    #[arg(long, value_name = "PATH", help = "Local file to manage")]
    #[cfg_attr(feature = "server", arg(conflicts_with = "server"))]
    pub file: Option<PathBuf>,
    #[command(flatten)]
    pub place: Place,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

#[derive(Clone, Copy)]
enum Change {
    Enable,
    Disable,
    Toggle,
    Remove,
}

pub async fn handle(command: PluginsCommands) {
    match command {
        PluginsCommands::List(args) => list(args),
        PluginsCommands::Info(args) => info(args),
        PluginsCommands::Enable(args) => change(args, Change::Enable),
        PluginsCommands::Disable(args) => change(args, Change::Disable),
        PluginsCommands::Toggle(args) => change(args, Change::Toggle),
        PluginsCommands::Remove(args) => change(args, Change::Remove),
        PluginsCommands::Add(args) => add(args),
        #[cfg(all(feature = "server", feature = "modrinth"))]
        PluginsCommands::Upgrade(args) => super::upgrade::plugins(args).await,
    }
}

fn directory(place: &Place) -> Result<PathBuf, String> {
    #[cfg(feature = "server")]
    if let Some(server) = &place.server {
        return super::server_content(server, "plugins");
    }
    if let Some(dir) = &place.dir {
        return Ok(musutils::fs::expand(dir));
    }
    let game = super::game_directory(place.game_path.as_deref())?;
    Ok(plugins::plugins_dir(&game))
}

/// By the name it gives itself, or by its file name.
fn find(dir: &Path, name: &str) -> Result<PluginInfo, String> {
    let mut found: Vec<PluginInfo> = plugins::scan_dir(dir)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| {
            let base = p.file.strip_suffix(".disabled").unwrap_or(&p.file);
            p.name.eq_ignore_ascii_case(name) || p.file == name || base == name
        })
        .collect();
    match found.len() {
        0 => Err(format!("plugin not found: {name}")),
        1 => Ok(found.remove(0)),
        _ => Err(format!(
            "several plugins are named {name}: give the file name"
        )),
    }
}

fn state(plugin: &PluginInfo) -> &'static str {
    if plugin.enabled {
        "enabled"
    } else {
        "disabled"
    }
}

fn print_json(value: serde_json::Result<String>) {
    match value {
        Ok(text) => println!("{text}"),
        Err(e) => fail(e),
    }
}

fn row(plugin: &PluginInfo) -> [String; 4] {
    [
        sanitize(&plugin.name),
        sanitize(plugin.version.as_deref().unwrap_or("-")),
        state(plugin).to_string(),
        sanitize(&plugin.file),
    ]
}

fn list(args: ListArgs) {
    let dir = directory(&args.place).unwrap_or_else(|e| fail(e));
    let found = plugins::scan_dir(&dir).unwrap_or_else(|e| fail(e));
    let format = if args.json {
        OutputFormat::Json
    } else {
        args.format
    };
    match format {
        OutputFormat::Json => print_json(serde_json::to_string_pretty(&found)),
        _ if found.is_empty() => println!("no plugins found."),
        OutputFormat::Plain => {
            for plugin in &found {
                println!("{}", row(plugin).join("\t"));
            }
        }
        OutputFormat::Table => {
            let mut rows = vec![["name", "version", "state", "file"].map(String::from)];
            rows.extend(found.iter().map(row));
            let widths: Vec<usize> = (0..4)
                .map(|at| {
                    rows.iter()
                        .map(|r| r[at].chars().count())
                        .max()
                        .unwrap_or(0)
                })
                .collect();
            for r in rows {
                let cells: Vec<String> = r
                    .iter()
                    .zip(&widths)
                    .map(|(cell, width)| format!("{cell:<width$}"))
                    .collect();
                println!("{}", cells.join("  ").trim_end());
            }
        }
    }
}

fn info(args: InfoArgs) {
    let plugin = match (&args.file, &args.name) {
        (Some(file), _) => {
            plugins::info_from_file(&musutils::fs::expand(file)).map_err(|e| e.to_string())
        }
        (None, name) => {
            directory(&args.place).and_then(|dir| find(&dir, name.as_deref().unwrap_or_default()))
        }
    }
    .unwrap_or_else(|e| fail(e));
    if args.json || matches!(args.format, OutputFormat::Json) {
        return print_json(serde_json::to_string_pretty(&plugin));
    }
    let [name, version, state, file] = row(&plugin);
    let text = |value: &Option<String>| sanitize(value.as_deref().unwrap_or(""));
    let list = |values: &[String]| sanitize(&values.join(", "));
    let folia = if plugin.folia_supported { "yes" } else { "" };
    for (label, value) in [
        ("name", name),
        ("version", version),
        ("state", state),
        ("file", file),
        ("description", text(&plugin.description)),
        ("authors", list(&plugin.authors)),
        ("website", text(&plugin.website)),
        ("api-version", text(&plugin.api_version)),
        ("depend", list(&plugin.depend)),
        ("soft-depend", list(&plugin.soft_depend)),
        ("folia-supported", folia.to_string()),
    ] {
        if !value.is_empty() {
            println!("{label}: {value}");
        }
    }
}

fn add(args: AddArgs) {
    #[cfg(feature = "server")]
    let done = args.place.server.as_deref().map(|server| {
        super::server_content(server, "plugins").unwrap_or_else(|e| fail(e));
        super::server_change(server)
    });
    let dir = directory(&args.place).unwrap_or_else(|e| fail(e));
    let ok = super::add::copy(&args.files, &dir, args.json, plugins::add);
    #[cfg(feature = "server")]
    if let Some(done) = done {
        done();
    }
    if !ok {
        std::process::exit(1);
    }
}

fn change(args: ChangeArgs, change: Change) {
    #[cfg(feature = "server")]
    let done = args.place.server.as_deref().map(|server| {
        super::server_content(server, "plugins").unwrap_or_else(|e| fail(e));
        super::server_change(server)
    });
    let target = match (&args.file, &args.name) {
        (Some(file), _) => Ok(musutils::fs::expand(file)),
        (None, name) => directory(&args.place)
            .and_then(|dir| find(&dir, name.as_deref().unwrap_or_default()))
            .map(|plugin| plugin.path),
    }
    .unwrap_or_else(|e| fail(e));
    let jar = target
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.strip_suffix(".disabled").unwrap_or(n).ends_with(".jar"));
    if !jar || !target.is_file() {
        fail("expected a .jar or .jar.disabled file");
    }
    let shown = |path: &Path| sanitize(&path.display().to_string());
    let changed = match change {
        Change::Enable => plugins::enable(&target).map(|p| (p, true)),
        Change::Disable => plugins::disable(&target).map(|p| (p, false)),
        Change::Toggle => plugins::toggle(&target),
        Change::Remove => {
            if target.is_symlink() {
                fail("only a regular file can be removed");
            }
            std::fs::remove_file(&target).unwrap_or_else(|e| fail(e));
            if args.json {
                println!("{}", serde_json::json!({ "removed": target }));
            } else {
                println!("Removed {}", shown(&target));
            }
            #[cfg(feature = "server")]
            if let Some(done) = done {
                done();
            }
            return;
        }
    };
    let (path, enabled) = changed.unwrap_or_else(|e| fail(e));
    if args.json {
        let path = path.to_string_lossy();
        println!(
            "{}",
            serde_json::json!({ "path": path, "enabled": enabled })
        );
    } else {
        println!(
            "{}: {} -> {} ({})",
            Status::Ok.as_auto_colored_str(),
            shown(&target),
            shown(&path),
            if enabled { "enabled" } else { "disabled" }
        );
    }
    #[cfg(feature = "server")]
    if let Some(done) = done {
        done();
    }
}
