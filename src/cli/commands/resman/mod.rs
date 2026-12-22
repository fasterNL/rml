pub mod manage;
#[cfg(feature = "resman-mods")]
pub mod mods;
#[cfg(feature = "resman-resourcepacks")]
pub mod resourcepacks;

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
