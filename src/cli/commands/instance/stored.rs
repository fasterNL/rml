use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::core::run::Resolution;
use rmlib::extra::instances::LaunchSettings;
use rmlib::extra::profiles::InstanceConfig;

/// Settings that `create` and `edit` only store.
/// The icon is not part of the configs: the commands take it out first.
#[derive(Args, Debug)]
pub struct StoredArgs {
    #[arg(
        long,
        value_name = "NAME",
        help = "Icon of the instance: a PNG of the icons directory, named without .png",
        add = ArgValueCompleter::new(crate::cli::completion::icons)
    )]
    pub icon: Option<String>,

    #[arg(
        short,
        long,
        help = "Apply the Betacraft / ely.by fix for pre-1.6 versions"
    )]
    pub betafix: bool,

    #[arg(
        long,
        value_name = "WIDTHxHEIGHT",
        value_parser = parse_window,
        help = "Window size in pixels, e.g. 1280x720",
        add = ArgValueCompleter::new(crate::cli::completion::window_sizes)
    )]
    pub window: Option<Resolution>,

    #[arg(
        short,
        long,
        value_name = "DIR",
        help = "Directory the game is started from; relative to the instance (default: the instance)"
    )]
    pub spawn_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Versions directory; relative to the instance (default: versions_path from config)"
    )]
    pub versions: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Assets directory; relative to the instance (default: assets_path from config)"
    )]
    pub assets: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Libraries directory; relative to the instance (default: libs_path from config)"
    )]
    pub libs: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Directory of saved profiles; relative to the instance (default: auth_path from config)"
    )]
    pub auth_path: Option<PathBuf>,
}

fn parse_window(text: &str) -> Result<Resolution, String> {
    let side = |side: &str| side.trim().parse().ok().filter(|side| *side > 0);
    text.split_once(['x', 'X'])
        .and_then(|(width, height)| {
            Some(Resolution {
                width: side(width)?,
                height: side(height)?,
            })
        })
        .ok_or_else(|| "expected WIDTHxHEIGHT, e.g. 1280x720".into())
}

impl StoredArgs {
    /// Changes what was given and leaves the rest.
    pub fn store(self, config: &mut InstanceConfig, settings: &mut LaunchSettings) {
        if self.betafix {
            config.betafix = Some(true);
        }
        if self.window.is_some() {
            settings.window = self.window;
        }
        for (to, path) in [
            (&mut config.spawn_path, self.spawn_path),
            (&mut config.versions, self.versions),
            (&mut config.assets, self.assets),
            (&mut config.libs, self.libs),
            (&mut config.auth_path, self.auth_path),
        ] {
            if path.is_some() {
                *to = path;
            }
        }
    }
}
