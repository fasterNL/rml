use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    pub version_id: String,
    #[arg(
        default_value = "latest",
        help = "Quilt Loader version, or latest",
        add = clap_complete::engine::ArgValueCompleter::new(
            crate::cli::completion::installed_quilt_versions
        )
    )]
    pub quilt_version: String,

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
    if args.quilt_version == "latest" {
        let releases = rmlib::extra::quilt::fetch_list(&args.version_id)
            .await
            .unwrap_or_else(|e| crate::cli::fail(e));
        args.quilt_version = rmlib::extra::quilt::latest(&releases)
            .cloned()
            .unwrap_or_else(|| crate::cli::fail("no loader available for this version"));
    }
    if let Err(e) = rmlib::extra::quilt::install(
        args.version_id,
        args.quilt_version,
        args.versions,
        args.libs,
        args.assets,
    )
    .await
    {
        crate::cli::fail(e);
    }
}
