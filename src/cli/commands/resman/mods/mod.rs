pub mod info;
pub mod list;
pub mod lock;
pub mod toggle;

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug, Clone)]
pub struct ModsArgs {
    #[command(subcommand)]
    pub subcommand: ModsCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ModsCommands {
    /// Copy mod files in
    Add(ModsAddArgs),
    /// Delete a file
    Remove(RemoveArgs),
    #[cfg(feature = "modrinth")]
    /// Check or install a compatible Modrinth release
    Update(super::manage::UpdateArgs),
    #[cfg(all(feature = "instances", feature = "modrinth", not(feature = "server")))]
    /// Upgrade the Modrinth mods of an instance
    Upgrade(super::upgrade::UpgradeArgs),
    #[cfg(all(feature = "modrinth", feature = "server"))]
    /// Upgrade the Modrinth mods of an instance or a server
    Upgrade(super::upgrade::ModsUpgradeArgs),
    /// List installed mods
    List(list::ListArgs),
    /// Show info for one mod
    Info(info::InfoArgs),
    /// Create or verify a mod lock snapshot
    Lock(lock::LockArgs),
    /// Enable a mod (remove the .disabled suffix)
    Enable(toggle::ToggleArgs),
    /// Disable a mod (append the .disabled suffix)
    Disable(toggle::ToggleArgs),
    /// Toggle a mod's enabled state
    Toggle(toggle::ToggleArgs),
}

#[derive(Args, Debug, Clone)]
pub struct ModsCommonArgs {
    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory (mods are read from <DIR>/mods)"
    )]
    pub game_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Explicit mods directory (overrides --game-path)"
    )]
    pub dir: Option<PathBuf>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Operate on a single mod JAR instead of a directory"
    )]
    pub file: Option<PathBuf>,

    #[arg(
        long = "priority",
        value_name = "SRCS",
        help = "Comma-separated info sources: local, modrinth, modrinth,local (default: local)"
    )]
    pub priority: Option<String>,

    #[arg(
        long,
        conflicts_with = "fallback_fields",
        help = "Skip mods that no source could resolve"
    )]
    pub skip: bool,

    #[arg(
        long = "fallback-fields",
        value_name = "FIELDS",
        conflicts_with = "skip",
        help = "Comma-separated fields taken from the local JAR when no source resolved it"
    )]
    pub fallback_fields: Option<String>,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "dir", "file"],
        help = "A server of yours (mods are read from its mods directory)",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,

    #[arg(short = 'j', long, help = "Output raw JSON")]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct RemoveArgs {
    #[cfg(feature = "server")]
    #[arg(
        requires = "server",
        conflicts_with = "file",
        help = "Mod id or file name, with --server"
    )]
    pub id: Option<String>,

    #[cfg_attr(
        feature = "server",
        arg(
            long,
            required_unless_present = "server",
            help = "Local file to manage"
        )
    )]
    #[cfg_attr(
        not(feature = "server"),
        arg(long, required = true, help = "Local file to manage")
    )]
    pub file: Option<PathBuf>,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        requires = "id",
        conflicts_with = "file",
        help = "A server of yours",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,

    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ModsAddArgs {
    #[command(flatten)]
    pub add: super::add::AddArgs,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "dir", "instance_name"],
        help = "A server of yours (mods are added to its mods directory)",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,
}

pub fn add(args: ModsAddArgs) {
    #[cfg(feature = "server")]
    let (dir, done) = match &args.server {
        Some(server) => {
            let dir = super::server_content(server, "mods").unwrap_or_else(|e| crate::cli::fail(e));
            (Ok(dir), Some(super::server_change(server)))
        }
        None => (args.add.directory("mods"), None),
    };
    #[cfg(not(feature = "server"))]
    let dir = args.add.directory("mods");
    let dir = dir.unwrap_or_else(|e| crate::cli::fail(e));
    let ok = super::add::copy(
        &args.add.files,
        &dir,
        args.add.json,
        rmlib::extra::resman::mods::add,
    );
    #[cfg(feature = "server")]
    if let Some(done) = done {
        done();
    }
    if !ok {
        std::process::exit(1);
    }
}

pub fn remove(args: RemoveArgs) {
    #[cfg(feature = "server")]
    if let (Some(server), Some(id)) = (&args.server, &args.id) {
        let dir = super::server_content(server, "mods").unwrap_or_else(|e| crate::cli::fail(e));
        let done = super::server_change(server);
        let file = find(&dir, id).unwrap_or_else(|e| crate::cli::fail(e));
        super::manage::remove(super::manage::RemoveArgs::new(file, args.json), ".jar");
        done();
        return;
    }
    let Some(file) = args.file else {
        crate::cli::fail("pass --file")
    };
    super::manage::remove(super::manage::RemoveArgs::new(file, args.json), ".jar");
}

/// By mod id, or by the name of the file with or without `.disabled`.
#[cfg(feature = "server")]
pub(crate) fn find(dir: &std::path::Path, id: &str) -> Result<PathBuf, String> {
    let mods = rmlib::extra::resman::mods::scan_dir(dir).map_err(|e| e.to_string())?;
    let file = |path: &std::path::Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.to_string()
    };
    if let Some(exact) = mods.iter().find(|m| file(&m.path) == id) {
        return Ok(exact.path.clone());
    }
    let mut found = mods.iter().filter(|m| {
        m.id.as_deref() == Some(id) || file(&m.path).strip_suffix(".disabled") == Some(id)
    });
    match (found.next(), found.next()) {
        (Some(only), None) => Ok(only.path.clone()),
        (Some(_), Some(_)) => Err(format!("several mods are named {id}: give the file name")),
        _ => Err(format!("mod not found: {id}")),
    }
}
