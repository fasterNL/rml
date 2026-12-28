#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-plugins"
))]
pub mod add;
#[cfg(all(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds"
))]
pub mod detected;
#[cfg(any(feature = "resman-mods", feature = "resman-resourcepacks"))]
pub mod manage;
#[cfg(feature = "resman-mods")]
pub mod mods;
#[cfg(feature = "resman-plugins")]
pub mod plugins;
#[cfg(feature = "resman-resourcepacks")]
pub mod resourcepacks;
#[cfg(feature = "resman-screenshots")]
pub mod screenshots;
#[cfg(feature = "resman-servers")]
pub mod servers;
#[cfg(feature = "resman-shaders")]
pub mod shaders;
#[cfg(all(
    feature = "modrinth",
    any(
        all(
            feature = "instances",
            any(
                feature = "resman-mods",
                feature = "resman-resourcepacks",
                feature = "resman-shaders"
            )
        ),
        all(feature = "server", feature = "resman-plugins")
    )
))]
pub mod upgrade;
#[cfg(feature = "resman-worlds")]
pub mod worlds;

use clap::{Args, Subcommand};

#[derive(Args, Debug, Clone)]
pub struct ResmanArgs {
    #[command(subcommand)]
    pub subcommand: ResmanCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ResmanCommands {
    #[cfg(all(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders",
        feature = "resman-worlds"
    ))]
    /// Add files to where they belong, told by what is in them
    Add(detected::DetectedArgs),
    #[cfg(feature = "resman-mods")]
    /// Manage installed mods
    Mods(mods::ModsArgs),
    #[cfg(feature = "resman-plugins")]
    /// Manage the plugins of a Paper, Folia or Purpur server
    Plugins(plugins::PluginsArgs),
    #[cfg(feature = "resman-resourcepacks")]
    /// Manage resource pack ZIP files
    Resourcepacks(resourcepacks::ResourcepacksArgs),
    #[cfg(feature = "resman-shaders")]
    /// Manage installed shader packs
    Shaders(shaders::ShadersArgs),
    #[cfg(feature = "resman-worlds")]
    /// List, back up and restore worlds
    Worlds(worlds::WorldsArgs),
    #[cfg(feature = "resman-screenshots")]
    /// List, open and delete screenshots
    Screenshots(screenshots::ScreenshotsArgs),
    #[cfg(feature = "resman-servers")]
    /// The multiplayer list of the game: list, add and remove servers (your own are `rml server`)
    Servers(servers::ServersArgs),
}

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub enum OutputFormat {
    Json,
    Table,
    Plain,
}
#[cfg(feature = "resman-mods")]
impl From<OutputFormat> for rmlib::extra::resman::mods::Format {
    fn from(value: OutputFormat) -> Self {
        match value {
            OutputFormat::Json => Self::Json,
            OutputFormat::Table => Self::Table,
            OutputFormat::Plain => Self::Plain,
        }
    }
}
#[cfg(feature = "resman-resourcepacks")]
impl From<OutputFormat> for rmlib::extra::resman::resourcepacks::Format {
    fn from(value: OutputFormat) -> Self {
        match value {
            OutputFormat::Json => Self::Json,
            OutputFormat::Table => Self::Table,
            OutputFormat::Plain => Self::Plain,
        }
    }
}
#[cfg(feature = "resman-shaders")]
impl From<OutputFormat> for rmlib::extra::resman::shaders::Format {
    fn from(value: OutputFormat) -> Self {
        match value {
            OutputFormat::Json => Self::Json,
            OutputFormat::Table => Self::Table,
            OutputFormat::Plain => Self::Plain,
        }
    }
}

/// Names come from the files, and only JSON escapes them.
#[cfg(any(feature = "resman-mods", feature = "resman-resourcepacks"))]
fn print_rendered(text: &str, json: bool) {
    if json {
        println!("{text}");
    } else {
        println!("{}", crate::cli::text::sanitize_lines(text));
    }
}

/// The `mods` or `plugins` directory of a server, as `wanted` says.
#[cfg(all(
    feature = "server",
    any(feature = "resman-mods", feature = "resman-plugins")
))]
pub(crate) fn server_content(name: &str, wanted: &str) -> Result<std::path::PathBuf, String> {
    use rmlib::extra::server::{ServerCore, ServerError, Servers};
    let server = Servers::load()
        .and_then(|servers| servers.get(name))
        .map_err(|e| e.to_string())?;
    let core = server.core().map_err(|e| e.to_string())?.core;
    let content = server.content().map_err(|e| e.to_string())?;
    match content.map(|content| content.dir()) {
        Some(dir) if dir == wanted => Ok(server.dir.join(dir)),
        Some(dir) => Err(format!(
            "server '{name}' runs {}, which loads {dir}, not {wanted}: use `rml resman {dir}`",
            core.title()
        )),
        None => {
            let mut text = ServerError::NoContent(server.name).to_string();
            if core == ServerCore::Custom {
                let hint = crate::cli::commands::server::loads_hint(name, "mods|plugins|...");
                text = format!("{text}\n{hint}");
            }
            Err(text)
        }
    }
}

/// Before the files of a server are changed; said after, as a running one does
/// not see the change.
#[cfg(all(
    feature = "server",
    any(feature = "resman-mods", feature = "resman-plugins")
))]
pub(crate) fn server_change(name: &str) -> impl FnOnce() + use<> {
    use rmlib::extra::server::Servers;
    let servers = Servers::load().unwrap_or_else(|e| crate::cli::fail(e));
    servers
        .recover_content(name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let running = servers.status(name).is_ok_and(|s| s.state.is_active());
    let name = name.to_string();
    move || {
        if running {
            eprintln!(
                "{}: restart the server to apply this: `rml server restart {name}`",
                musutils::types::Status::Warn.for_stderr()
            );
        }
    }
}

pub(crate) fn game_directory(
    explicit: Option<&std::path::Path>,
) -> Result<std::path::PathBuf, String> {
    if let Some(dir) = explicit {
        return Ok(musutils::fs::expand(dir));
    }
    #[cfg(feature = "profiles")]
    {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let instance = rmlib::extra::profiles::instance_default_path(&cwd);
        if instance.try_exists().map_err(|e| e.to_string())? {
            let settings =
                rmlib::extra::profiles::load_instance(&instance).map_err(|e| e.to_string())?;
            return Ok(settings.game_path.map(musutils::fs::expand).unwrap_or(cwd));
        }
    }
    Ok(musutils::fs::expand("~/.minecraft"))
}
