#[cfg(feature = "instances")]
pub mod clean;
pub mod config;
#[cfg(feature = "instances")]
pub mod crash;
#[cfg(feature = "curseforge")]
pub mod curseforge;
#[cfg(feature = "discord")]
pub mod discord;
#[cfg(feature = "ely")]
pub mod ely;
pub mod init;
#[cfg(feature = "instances")]
pub mod instance;
pub mod java;
pub mod launch_args;
pub mod login;
pub mod menu_entry;
#[cfg(any(
    feature = "fabric",
    feature = "quilt",
    feature = "neoforge",
    feature = "forge"
))]
pub mod modloaders;
#[cfg(feature = "modrinth")]
pub mod modrinth;
#[cfg(all(
    feature = "instances",
    feature = "modrinth",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders",
        feature = "server"
    )
))]
pub mod plan;
#[cfg(feature = "profiles")]
pub mod profiles;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds",
    feature = "resman-screenshots",
    feature = "resman-servers",
    feature = "resman-plugins"
))]
pub mod resman;
pub mod run;
#[cfg(feature = "server")]
pub mod server;
pub mod update_check;
pub mod verify;
pub mod versions;

use clap::{Subcommand, ValueEnum};
use login::LoginCommands;
#[cfg(any(
    feature = "fabric",
    feature = "quilt",
    feature = "neoforge",
    feature = "forge"
))]
use modloaders::ModloadersCommands;
#[cfg(feature = "modrinth")]
use modrinth::ModrinthArgs;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds",
    feature = "resman-screenshots",
    feature = "resman-servers",
    feature = "resman-plugins"
))]
use resman::ResmanArgs;
use run::RunArgs;
use verify::VerifyArgs;
use versions::VersionsCommands;

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
pub enum Commands {
    /// Generate shell completion scripts
    Completions {
        #[arg(value_enum, help = "Shell to generate completion scripts for")]
        shell: CompletionShell,
    },
    /// Check directory permissions and Java availability
    Doctor {
        #[arg(long, help = "Also check access to the Minecraft manifest")]
        network: bool,
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
    /// Inspect and change launcher configuration
    Config {
        #[command(subcommand)]
        command: config::ConfigCommand,
    },
    #[cfg(feature = "discord")]
    /// Show what you play in your Discord profile
    Discord {
        #[command(subcommand)]
        command: discord::DiscordCommand,
    },
    /// List installed and system Java runtimes
    Java(java::JavaArgs),
    #[cfg(feature = "profiles")]
    /// Manage saved accounts
    Profiles(profiles::ProfileArgs),
    /// Create configuration files or restore defaults
    Init {
        #[arg(short, long, help = "Replace existing configuration files")]
        force: bool,
    },
    /// List or install Minecraft versions
    Versions {
        #[command(subcommand)]
        subcommand: VersionsCommands,
    },
    /// Start an instance or an installed version, or save launch settings
    Run(RunArgs),
    #[cfg(feature = "instances")]
    /// Manage instances: game directories with their own settings
    Instance {
        #[command(subcommand)]
        command: instance::InstanceCommands,
    },
    #[cfg(feature = "server")]
    /// Create and run your own Minecraft servers (the game's multiplayer list is `resman servers`)
    Server {
        #[command(subcommand)]
        command: server::ServerCommands,
    },
    #[cfg(feature = "instances")]
    /// Find out why the game crashed
    Crash(crash::CrashArgs),
    #[cfg(feature = "instances")]
    /// Remove shared files that no version or instance needs
    Clean(clean::CleanArgs),
    /// Say whether a newer release of rml is published; nothing is downloaded
    UpdateCheck {
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
    /// Add rml to the application menu (Linux and BSD)
    MenuEntry {
        #[arg(long, help = "Remove the entry that rml made")]
        remove: bool,
    },
    #[cfg(feature = "tui")]
    /// Do everything here in a full-screen interface
    Tui(crate::tui::args::TuiArgs),
    #[cfg(feature = "gui")]
    /// Do everything here in a window
    Gui(crate::gui::GuiArgs),
    #[cfg(all(windows, feature = "gui"))]
    /// A command in a console of its own; the window starts it for those that ask
    #[command(hide = true)]
    Terminal {
        #[arg(last = true, required = true)]
        command: Vec<std::ffi::OsString>,
    },
    /// Diagnose and optionally repair installed Minecraft files
    Verify(VerifyArgs),
    #[cfg(any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders",
        feature = "resman-worlds",
        feature = "resman-screenshots",
        feature = "resman-servers",
        feature = "resman-plugins"
    ))]
    /// Manage mods, resource packs, shaders, worlds, screenshots and servers
    Resman(ResmanArgs),
    /// Authenticate with an account provider
    Login {
        #[command(subcommand)]
        subcommand: LoginCommands,
    },
    #[cfg(feature = "ely")]
    /// Manage Ely.by skins and the website session
    Ely(ely::ElyArgs),
    #[cfg(feature = "modrinth")]
    /// Search and install projects from Modrinth
    Modrinth(ModrinthArgs),
    #[cfg(feature = "curseforge")]
    /// Search and install projects from CurseForge
    Curseforge(curseforge::CurseforgeArgs),
    #[cfg(any(
        feature = "fabric",
        feature = "quilt",
        feature = "neoforge",
        feature = "forge"
    ))]
    /// List or install compatible mod loaders
    Modloaders {
        #[command(subcommand)]
        subcommand: ModloadersCommands,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    #[value(name = "powershell")]
    PowerShell,
}
