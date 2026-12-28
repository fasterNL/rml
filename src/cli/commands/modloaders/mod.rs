#[cfg(feature = "fabric")]
pub mod fabric;
#[cfg(feature = "forge")]
pub mod forge;
#[cfg(feature = "neoforge")]
pub mod neoforge;
#[cfg(feature = "quilt")]
pub mod quilt;

use clap::Subcommand;
#[cfg(feature = "fabric")]
use fabric::FabricCommands;
#[cfg(feature = "forge")]
use forge::ForgeCommands;
#[cfg(feature = "neoforge")]
use neoforge::NeoforgeCommands;
#[cfg(feature = "quilt")]
use quilt::QuiltCommands;

#[derive(Subcommand)]
pub enum ModloadersCommands {
    #[cfg(feature = "fabric")]
    Fabric {
        #[command(subcommand)]
        subcommand: FabricCommands,
    },
    #[cfg(feature = "quilt")]
    Quilt {
        #[command(subcommand)]
        subcommand: QuiltCommands,
    },
    #[cfg(feature = "neoforge")]
    Neoforge {
        #[command(subcommand)]
        subcommand: NeoforgeCommands,
    },
    #[cfg(feature = "forge")]
    Forge {
        #[command(subcommand)]
        subcommand: ForgeCommands,
    },
}
