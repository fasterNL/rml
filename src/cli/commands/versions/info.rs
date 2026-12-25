//! `rml versions info`.

use std::path::PathBuf;

use clap::Args;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct InfoArgs {
    #[arg(
        help = "Version ID, installed or not",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: String,

    #[arg(
        short,
        long,
        value_name = "PATH",
        help = "Path to the Minecraft versions directory"
    )]
    pub directory: Option<PathBuf>,

    #[arg(short = 'j', long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub async fn handle(args: InfoArgs) {
    let versions = super::directory(args.directory);
    let id = args.version_id;
    // Also refuses what is not the name of a version
    let java = rmlib::core::java::java_major(&versions, &id)
        .await
        .unwrap_or_else(|e| crate::cli::fail(sanitize(&e.to_string())));
    let installed = versions.join(&id).join(format!("{id}.json")).is_file();
    if args.json {
        println!(
            "{}",
            serde_json::json!({"id": id, "installed": installed, "java": java})
        );
        return;
    }
    let state = if installed {
        "installed"
    } else {
        "not installed"
    };
    println!("{}: {state}", sanitize(&id));
    println!("Java: {java}");
}
