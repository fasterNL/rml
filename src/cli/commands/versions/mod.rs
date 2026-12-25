pub mod fetch_list;
pub mod info;
pub mod install;
pub mod remove;

use std::path::PathBuf;

use clap::Subcommand;
use fetch_list::FetchListArgs;
use install::InstallArgs;

#[derive(Subcommand)]
pub enum VersionsCommands {
    #[command(name = "fetch-list")]
    /// List available versions
    FetchList(FetchListArgs),

    #[command(name = "install")]
    /// Install a Minecraft version, libraries, assets, and its required Java runtime
    Install(InstallArgs),

    /// Show whether a version is installed and the Java it needs
    Info(info::InfoArgs),

    /// Remove an installed version and its mod loaders
    Remove(remove::RemoveArgs),
}

/// The given versions directory, else the configured one.
fn directory(given: Option<PathBuf>) -> PathBuf {
    given.map(musutils::fs::expand).unwrap_or_else(|| {
        rmlib::core::config::Paths::load()
            .unwrap_or_else(|e| crate::cli::fail(e))
            .versions_pathbuf()
    })
}
