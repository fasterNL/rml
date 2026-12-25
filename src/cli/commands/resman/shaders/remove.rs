use std::path::PathBuf;

use clap::Args;

use crate::cli::fail;
use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct RemoveArgs {
    #[arg(long, value_name = "PATH", help = "Local file to delete")]
    pub file: PathBuf,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

pub fn handle(args: RemoveArgs) {
    let path = musutils::fs::expand(args.file);
    rmlib::extra::resman::shaders::remove(&path).unwrap_or_else(|e| fail(e));
    if args.json {
        println!("{}", serde_json::json!({ "removed": path }));
    } else {
        println!("Removed {}", sanitize(&path.display().to_string()));
    }
}
