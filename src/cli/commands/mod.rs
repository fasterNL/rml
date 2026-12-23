#[cfg(feature = "instances")]
pub mod clean;
pub mod config;
#[cfg(feature = "instances")]
pub mod crash;
#[cfg(feature = "ely")]
pub mod ely;
pub mod init;
#[cfg(feature = "instances")]
pub mod instance;
pub mod java;
pub mod launch_args;
pub mod login;
#[cfg(any(feature = "fabric", feature = "neoforge"))]
pub mod modloaders;
#[cfg(feature = "modrinth")]
pub mod modrinth;
#[cfg(all(feature = "instances", feature = "modrinth", feature = "resman-mods"))]
pub mod mods;
#[cfg(feature = "instances")]
pub mod play;
#[cfg(feature = "profiles")]
pub mod profiles;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
pub mod resman;
pub mod run;
pub mod verify;
pub mod versions;
#[cfg(feature = "instances")]
pub mod world;

use clap::{Subcommand, ValueEnum};
use login::LoginCommands;
#[cfg(any(feature = "fabric", feature = "neoforge"))]
use modloaders::ModloadersCommands;
#[cfg(feature = "modrinth")]
use modrinth::ModrinthArgs;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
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
    },
    /// Inspect launcher configuration
    Config {
        #[command(subcommand)]
        command: config::ConfigCommand,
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
    /// Launch an installed version or save an instance
    Run(RunArgs),
    #[cfg(feature = "instances")]
    /// Manage instances: game directories with their own settings
    Instance {
        #[command(subcommand)]
        command: instance::InstanceCommands,
    },
    #[cfg(feature = "instances")]
    /// Install what an instance is missing and start it
    Play(play::PlayArgs),
    #[cfg(feature = "instances")]
    /// Find out why the game crashed
    Crash(crash::CrashArgs),
    #[cfg(feature = "instances")]
    /// List, back up and restore worlds
    World {
        #[command(subcommand)]
        command: world::WorldCommands,
    },
    #[cfg(feature = "instances")]
    /// Remove shared files that no version or instance needs
    Clean(clean::CleanArgs),
    #[cfg(feature = "tui")]
    /// Manage instances, mods and logs in a full-screen interface
    Tui,
    /// Diagnose and optionally repair installed Minecraft files
    Verify(VerifyArgs),
    #[cfg(any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
    ))]
    /// Inspect and manage local mods and resource packs
    Resman(ResmanArgs),
    #[cfg(all(feature = "instances", feature = "modrinth", feature = "resman-mods"))]
    /// Upgrade the mods of instances
    Mods {
        #[command(subcommand)]
        command: mods::ModsCommands,
    },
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
    #[cfg(any(feature = "fabric", feature = "neoforge"))]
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
}
