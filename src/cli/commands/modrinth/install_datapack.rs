use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::install;

use super::InstallFlags;

#[derive(Args, Debug)]
pub struct InstallDatapackArgs {
    #[arg(help = "Datapack slug or ID")]
    pub id_or_slug: String,

    #[arg(
        short = 'w',
        long,
        value_name = "WORLD",
        help = "World name (folder under saves/)"
    )]
    pub world: String,

    #[command(flatten)]
    pub flags: InstallFlags,
}

pub async fn handler(args: InstallDatapackArgs, json: bool) {
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    if args.flags.instance.is_some() {
        crate::cli::fail("--instance is for `install` and `install-version` only");
    }
    let game_path = args.flags.game_path.clone().map(musutils::fs::expand);
    let Some(game_path) = game_path else {
        crate::cli::fail("--game-path is required for install-datapack");
    };

    let params = match args.flags.to_params(Some(game_path.clone())) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let result =
        match install::install_datapack(&args.id_or_slug, &args.world, &game_path, &params).await {
            Ok(r) => r,
            Err(e) => {
                crate::cli::fail(format_args!("install failed: {}", e));
            }
        };

    if !json {
        println!(
            "{}: world {:?}",
            Status::Note.as_auto_colored_str(),
            args.world
        );
    }
    super::output::print_result(&result, json);
}
