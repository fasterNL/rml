pub mod info;
pub mod list;
pub mod remove;
pub mod toggle;
use clap::{Args, Subcommand};
use std::path::PathBuf;
#[derive(Args, Debug, Clone)]
pub struct ShadersArgs {
    #[command(subcommand)]
    pub subcommand: ShaderCommands,
}
#[derive(Subcommand, Debug, Clone)]
pub enum ShaderCommands {
    #[cfg(all(feature = "instances", feature = "modrinth"))]
    /// Upgrade the Modrinth shaders of an instance
    Upgrade(super::upgrade::UpgradeArgs),
    /// Copy shader pack ZIP files in
    Add(super::add::AddArgs),
    /// Delete a shader pack ZIP
    Remove(remove::RemoveArgs),
    List(list::ListArgs),
    Info(info::InfoArgs),
    Enable(toggle::ToggleArgs),
    Disable(toggle::ToggleArgs),
    Toggle(toggle::ToggleArgs),
}
#[derive(Args, Debug, Clone)]
pub struct CommonArgs {
    #[arg(long = "game-path", value_name = "DIR")]
    pub game_path: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    pub dir: Option<PathBuf>,
    #[arg(
        long = "priority",
        value_name = "SRCS",
        help = "Comma-separated info sources: local, modrinth, modrinth,local (default: local)"
    )]
    pub priority: Option<String>,
    #[arg(long, help = "Skip shaders that no source could resolve")]
    pub skip: bool,
    #[arg(short = 'j', long)]
    pub json: bool,
}
pub fn resolve_dir(c: &CommonArgs) -> Result<PathBuf, String> {
    if let Some(d) = &c.dir {
        return Ok(musutils::fs::expand(d));
    }
    Ok(super::game_directory(c.game_path.as_deref())?.join("shaderpacks"))
}
pub fn priority(c: &CommonArgs) -> Result<rmlib::extra::resman::shaders::Priority, String> {
    match &c.priority {
        Some(p) => rmlib::extra::resman::shaders::Priority::parse(p).map_err(|e| e.to_string()),
        None => Ok(Default::default()),
    }
}
