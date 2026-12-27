use crate::cli::fail;
use crate::cli::text::printable;
use clap::Args;
use rmlib::extra::resman::resourcepacks as rp;
use std::path::PathBuf;
#[derive(Args, Debug, Clone)]
pub struct ToggleArgs {
    /// ZIP file to enable or disable
    #[arg(long, help = "Local file to manage")]
    file: PathBuf,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    json: bool,
}
pub fn handle(args: ToggleArgs, enabled: Option<bool>) {
    let file = musutils::fs::expand(args.file);
    if !file.is_file()
        || !file
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.ends_with(".zip") || s.ends_with(".zip.disabled"))
    {
        fail("expected an existing .zip or .zip.disabled file")
    }
    let enabled = enabled.unwrap_or_else(|| !rp::is_enabled(&file));
    let path = if enabled {
        rp::enable(&file)
    } else {
        rp::disable(&file)
    }
    .unwrap_or_else(|e| fail(e));
    if args.json {
        println!("{}", serde_json::json!({"path":path,"enabled":enabled}))
    } else {
        println!("{}", printable(path.display()))
    }
}
