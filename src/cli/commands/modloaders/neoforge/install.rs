use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    pub version_id: String,
    #[arg(
        default_value = "latest",
        help = "NeoForge version, or latest",
        add = clap_complete::engine::ArgValueCompleter::new(
            crate::cli::completion::installed_neoforge_versions
        )
    )]
    pub neoforge_version: String,

    #[arg(
        short,
        long,
        value_name = "VERSIONS_PATH",
        help = "Directory for installed version JSON and client JARs"
    )]
    pub versions: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "LIBS_PATH",
        help = "Path to the libraries directory"
    )]
    pub libs: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "ASSETS_PATH",
        help = "Path to the Minecraft assets directory"
    )]
    pub assets: Option<PathBuf>,
}

pub async fn handler(mut args: InstallArgs) {
    if args.neoforge_version == "latest" {
        args.neoforge_version = rmlib::extra::neoforge::fetch_list(&args.version_id)
            .await
            .unwrap_or_else(|e| crate::cli::fail(e))
            .into_iter()
            .next()
            .unwrap_or_else(|| crate::cli::fail("no loader available for this version"));
    }
    if let Err(e) = rmlib::extra::neoforge::install(
        args.version_id,
        args.neoforge_version,
        args.versions,
        args.libs,
        args.assets,
    )
    .await
    {
        crate::cli::fail(e);
    }
}
