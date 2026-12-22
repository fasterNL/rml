use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug, Clone)]
pub struct VerifyArgs {
    #[arg(help = "Installed Minecraft version ID", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    pub version_id: String,
    #[arg(long, help = "Redownload missing or corrupt files")]
    pub repair: bool,
    #[arg(long, value_name = "DIR")]
    pub versions: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    pub libs: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    pub assets: Option<PathBuf>,
    #[arg(short = 'j', long, help = "Print the report as JSON")]
    pub json: bool,
}

pub async fn handler(args: VerifyArgs) {
    let configured = match rmlib::core::config::Paths::load() {
        Ok(paths) => paths,
        Err(error) => crate::cli::fail(format!("cannot load paths config: {error}")),
    };
    let versions = args
        .versions
        .unwrap_or_else(|| musutils::fs::expand(&configured.versions));
    let libs = args
        .libs
        .unwrap_or_else(|| musutils::fs::expand(&configured.libs));
    let assets = args
        .assets
        .unwrap_or_else(|| musutils::fs::expand(&configured.assets));
    let report = rmlib::core::version::install::verify_installation(
        &args.version_id,
        &versions,
        &libs,
        &assets,
        args.repair,
    )
    .await
    .unwrap_or_else(|error| crate::cli::fail(error));
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else if report.missing.is_empty() && report.corrupt.is_empty() {
        println!("Minecraft {} installation is healthy", report.version_id);
    } else {
        println!(
            "Missing files:\n{}\nCorrupt files:\n{}",
            report.missing.join("\n"),
            report.corrupt.join("\n")
        );
    }
    if !report.missing.is_empty() || !report.corrupt.is_empty() {
        std::process::exit(1);
    }
}
