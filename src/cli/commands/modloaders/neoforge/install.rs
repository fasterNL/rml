use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallArgs {
    pub version_id: String,
    pub neoforge_version: String,

    #[arg(short, long, value_name = "VERSIONS_PATH")]
    pub versions: Option<PathBuf>,

    #[arg(short, long, value_name = "LIBS_PATH")]
    pub libs: Option<PathBuf>,

    #[arg(short, long, value_name = "ASSETS_PATH")]
    pub assets: Option<PathBuf>,
}

pub async fn handler(args: InstallArgs) {
    if let Err(e) = rmlib::extra::neoforge::install(
        args.version_id,
        args.neoforge_version,
        args.versions,
        args.libs,
        args.assets,
    )
    .await
    {
        eprintln!("{}: {}", musutils::types::Status::Err.as_colored_str(), e);
        std::process::exit(1);
    }
}
