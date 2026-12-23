pub mod upgrade;

use clap::Subcommand;

#[derive(Subcommand)]
pub enum ModsCommands {
    /// Upgrade the Modrinth mods of an instance
    Upgrade(upgrade::UpgradeArgs),
}

pub async fn handle(command: ModsCommands) {
    match command {
        ModsCommands::Upgrade(args) => upgrade::handle(args).await,
    }
}
