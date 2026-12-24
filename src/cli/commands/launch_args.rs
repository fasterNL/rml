//! Options of `rml run` for the running game.

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::core::run::{
    LaunchExtras, QuickPlay, Resolution, ServerAddress, is_env_name, split_args,
};

#[derive(Args, Debug)]
pub struct LaunchExtraArgs {
    #[arg(
        long,
        value_name = "HOST[:PORT]",
        conflicts_with = "world",
        help = "Join a server as soon as the game starts"
    )]
    #[cfg_attr(
        feature = "resman-servers",
        arg(add = ArgValueCompleter::new(crate::cli::completion::server_addresses))
    )]
    pub server: Option<ServerAddress>,

    #[arg(
        long,
        value_name = "NAME",
        help = "Open a world (its folder in saves) on start; Minecraft 1.20+"
    )]
    pub world: Option<String>,

    #[arg(
        long,
        requires = "height",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Window width in pixels"
    )]
    pub width: Option<u32>,

    #[arg(
        long,
        requires = "width",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Window height in pixels"
    )]
    pub height: Option<u32>,

    #[arg(
        long,
        value_name = "COMMAND",
        allow_hyphen_values = true,
        help = "Command to start Java with, e.g. \"gamemoderun mangohud\"; \"\" for none",
        add = ArgValueCompleter::new(crate::cli::completion::wrappers)
    )]
    pub wrapper: Option<String>,

    #[arg(
        long,
        value_name = "KEY=VALUE",
        value_parser = parse_env,
        help = "Set a variable for the game; may be repeated",
        add = ArgValueCompleter::new(crate::cli::completion::variables)
    )]
    pub env: Vec<(String, String)>,
}

pub fn parse_env(text: &str) -> Result<(String, String), String> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got {text:?}"))?;
    if !is_env_name(name) {
        return Err(format!(
            "invalid variable name {name:?}: use letters, digits and '_'"
        ));
    }
    Ok((name.to_string(), value.to_string()))
}

impl LaunchExtraArgs {
    pub fn extras(&self) -> LaunchExtras {
        let mut extras = LaunchExtras::default();
        extras.quick_play = match (&self.server, &self.world) {
            (Some(server), _) => Some(QuickPlay::Multiplayer(server.clone())),
            (None, Some(world)) => Some(QuickPlay::Singleplayer(world.clone())),
            (None, None) => None,
        };
        extras.resolution = self
            .width
            .zip(self.height)
            .map(|(width, height)| Resolution { width, height });
        extras.wrapper = self.wrapper.as_deref().map(|wrapper| {
            split_args(wrapper)
                .unwrap_or_else(|e| crate::cli::fail(format!("invalid --wrapper: {e}")))
        });
        extras.env = self.env.clone();
        extras
    }
}
