use clap::Args;

use rmlib::extra::modrinth::install;

use super::InstallFlags;

#[derive(Args, Debug)]
pub struct InstallVersionArgs {
    #[arg(help = "Version ID")]
    pub version_id: String,

    #[command(flatten)]
    pub flags: InstallFlags,
}

pub async fn handler(args: InstallVersionArgs, json: bool) {
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    if let Some(instance) = &args.flags.instance {
        let wanted = super::Wanted::Version(&args.version_id);
        return super::into_instance(&args.flags, instance, wanted, json).await;
    }
    #[cfg(feature = "server")]
    if let Some(server) = &args.flags.server {
        let wanted = super::Wanted::Version(&args.version_id);
        return super::into_server(&args.flags, server, wanted, json).await;
    }
    let game_path = args.flags.game_path.clone().map(musutils::fs::expand);
    let params = match args.flags.to_params(game_path) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let result = match install::install_version(&args.version_id, &params).await {
        Ok(r) => r,
        Err(e) => {
            crate::cli::fail(format_args!("install failed: {}", e));
        }
    };

    super::output::print_result(&result, json);
}
