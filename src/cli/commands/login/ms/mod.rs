pub mod confirm;
pub mod data;
pub mod login;
pub mod logout;
pub mod refresh;

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};

/// A profile saved along with `ms.json` is not encrypted for the same reason.
fn warn_open_tokens(auth_path: Option<&Path>) {
    if let Ok(file) = rmlib::core::auth::tokens_file_at(auth_path) {
        crate::cli::warn_not_encrypted(&file);
    }
}

#[derive(Args, Debug)]
pub struct MsArgs {
    #[arg(
        long = "auth-path",
        global = true,
        value_name = "DIR",
        help = "Directory holding ms.json (default: auth_path from config)"
    )]
    pub auth_path: Option<PathBuf>,

    #[command(subcommand)]
    pub subcommand: MsCommands,
}

#[derive(Subcommand, Debug)]
pub enum MsCommands {
    /// Start device code authentication
    Login(login::LoginArgs),
    /// Refresh saved credentials
    Refresh(refresh::RefreshArgs),
    /// Get the Minecraft account profile
    Data(data::DataArgs),
    /// Clear saved Microsoft tokens
    Logout(logout::LogoutArgs),
}
