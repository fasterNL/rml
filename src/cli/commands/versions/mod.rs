pub mod fetch_list;
pub mod install;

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
}
