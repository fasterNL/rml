use crate::cli::fail;
use crate::cli::text::printable;
use clap::Args;
use std::path::PathBuf;
#[derive(Args, Debug, Clone)]
pub struct ToggleArgs {
    #[arg(long, value_name = "PATH")]
    pub file: PathBuf,
    #[arg(short = 'j', long)]
    pub json: bool,
}
pub fn handle(args: ToggleArgs, enabled: Option<bool>) {
    let p = musutils::fs::expand(args.file);
    if !p.is_file() && !p.is_dir() {
        fail("expected an existing shader ZIP or directory")
    }
    let en = enabled.unwrap_or_else(|| !rmlib::extra::resman::shaders::is_enabled(&p));
    let out = if en {
        rmlib::extra::resman::shaders::enable(&p)
    } else {
        rmlib::extra::resman::shaders::disable(&p)
    }
    .unwrap_or_else(|e| fail(e));
    if args.json {
        println!("{}", serde_json::json!({"path":out,"enabled":en}))
    } else {
        println!("{}", printable(out.display()))
    }
}
