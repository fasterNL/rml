//! Arguments of `rml tui`.

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use rmlib::core::config::{PathOverrides, path_overrides, set_path_overrides};

use super::app::Screen;

#[derive(Args, Debug, Clone, Default)]
pub struct TuiArgs {
    #[arg(value_enum, help = "Screen to open")]
    pub screen: Option<ScreenArg>,

    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "version_id"],
        help = "Select this instance",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long,
        value_name = "DIR",
        conflicts_with = "version_id",
        help = "Select this game directory, e.g. ~/.minecraft"
    )]
    pub game_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "ID",
        help = "Select this installed Minecraft version",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: Option<String>,

    #[arg(
        long,
        value_name = "TEXT",
        help = "Search for this on the screen (default: on Modrinth)"
    )]
    pub query: Option<String>,

    #[arg(long, help = "Do not use the network, also when starting an instance")]
    pub offline: bool,

    #[arg(long, help = "Do not show icons and other images")]
    pub no_images: bool,

    #[arg(long, value_name = "DIR", help = "Instances directory for this run")]
    pub instances: Option<PathBuf>,

    #[arg(long, value_name = "DIR", help = "Versions directory for this run")]
    pub versions: Option<PathBuf>,

    #[arg(long, value_name = "DIR", help = "Assets directory for this run")]
    pub assets: Option<PathBuf>,

    #[arg(long, value_name = "DIR", help = "Libraries directory for this run")]
    pub libs: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Java runtimes directory for this run"
    )]
    pub runtime: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Directory of saved accounts for this run"
    )]
    pub auth_path: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ScreenArg {
    #[value(alias = "instances")]
    Library,
    #[value(alias = "mods")]
    Content,
    #[value(alias = "search")]
    Modrinth,
    Versions,
    Accounts,
    Logs,
    #[value(alias = "config")]
    Settings,
    Commands,
}

impl From<ScreenArg> for Screen {
    fn from(screen: ScreenArg) -> Self {
        match screen {
            ScreenArg::Library => Screen::Library,
            ScreenArg::Content => Screen::Content,
            ScreenArg::Modrinth => Screen::Modrinth,
            ScreenArg::Versions => Screen::Versions,
            ScreenArg::Accounts => Screen::Accounts,
            ScreenArg::Logs => Screen::Logs,
            ScreenArg::Settings => Screen::Settings,
            ScreenArg::Commands => Screen::Commands,
        }
    }
}

/// `path` with `~` expanded and independent of the current directory.
pub fn absolute(path: PathBuf) -> PathBuf {
    let path = musutils::fs::expand(path);
    std::path::absolute(&path).unwrap_or(path)
}

impl TuiArgs {
    /// The directories given as flags, over those already overridden.
    pub fn overrides(&self, over: PathOverrides) -> PathOverrides {
        let pick = |flag: &Option<PathBuf>, old: Option<PathBuf>| {
            flag.clone()
                .filter(|path| !path.as_os_str().is_empty())
                .map(absolute)
                .or(old)
        };
        PathOverrides {
            versions: pick(&self.versions, over.versions),
            libs: pick(&self.libs, over.libs),
            assets: pick(&self.assets, over.assets),
            auth: pick(&self.auth_path, over.auth),
            runtime: pick(&self.runtime, over.runtime),
            instances: pick(&self.instances, over.instances),
        }
    }

    /// Applies the flags to this process; children get them from [`path_env`].
    pub fn apply(&self) {
        set_path_overrides(self.overrides(path_overrides()));
    }
}

/// The variables that give a child `rml` the same directories.
pub fn path_env(over: PathOverrides) -> Vec<(&'static str, PathBuf)> {
    [
        ("RML_VERSIONS_PATH", over.versions),
        ("RML_ASSETS_PATH", over.assets),
        ("RML_LIBS_PATH", over.libs),
        ("RML_AUTH_PATH", over.auth),
        ("RML_RUNTIME_PATH", over.runtime),
        ("RML_INSTANCES_PATH", over.instances),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some((name, path?)))
    .collect()
}
