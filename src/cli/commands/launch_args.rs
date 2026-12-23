//! Options shared by `rml run` and `rml play`.

use clap::Args;
use rmlib::core::run::{LaunchExtras, QuickPlay, Resolution, ServerAddress};

#[derive(Args, Debug)]
pub struct LaunchExtraArgs {
    #[arg(
        long,
        value_name = "HOST[:PORT]",
        conflicts_with = "world",
        help = "Join a server as soon as the game starts"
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
        extras
    }
}
