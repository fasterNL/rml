use clap::Args;

use rmlib::extra::modrinth::install;

use super::InstallFlags;

#[derive(Args, Debug)]
pub struct InstallHashArgs {
    #[arg(help = "SHA-1 or SHA-512 hash of a file")]
    pub hash: String,

    #[command(flatten)]
    pub flags: InstallFlags,
}

pub async fn handler(args: InstallHashArgs, json: bool) {
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    if args.flags.instance.is_some() {
        crate::cli::fail("--instance is for `install` and `install-version` only");
    }
    let game_path = args.flags.game_path.clone().map(musutils::fs::expand);
    let params = match args.flags.to_params(game_path) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let result = match install::install_from_hash(&args.hash, &params).await {
        Ok(r) => r,
        Err(e) => {
            crate::cli::fail(format_args!("install failed: {}", e));
        }
    };

    super::output::print_result(&result, json);
}
