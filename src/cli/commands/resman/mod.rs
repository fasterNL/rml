#[cfg(any(feature = "resman-mods", feature = "resman-resourcepacks"))]
pub mod manage;
#[cfg(feature = "resman-mods")]
pub mod mods;
#[cfg(feature = "resman-resourcepacks")]
pub mod resourcepacks;
#[cfg(feature = "resman-screenshots")]
pub mod screenshots;
#[cfg(feature = "resman-servers")]
pub mod servers;
#[cfg(feature = "resman-shaders")]
pub mod shaders;
#[cfg(all(
    feature = "instances",
    feature = "modrinth",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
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
    #[cfg(feature = "resman-mods")]
    /// Manage installed mods
    Mods(mods::ModsArgs),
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
