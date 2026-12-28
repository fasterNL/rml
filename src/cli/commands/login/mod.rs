#[cfg(feature = "ely")]
pub mod ely;
pub mod ms;
#[cfg(feature = "profiles")]
mod renew;

use clap::Subcommand;
#[cfg(feature = "ely")]
use ely::ElyArgs;
use ms::MsArgs;

#[derive(Subcommand, Debug)]
pub enum LoginCommands {
    #[cfg(feature = "ely")]
    #[command(name = "ely")]
    /// Authenticate with Ely.by or install the patch
    Ely(ElyArgs),
    #[command(name = "ms")]
    /// Manage Microsoft authentication
    Ms(MsArgs),
}
