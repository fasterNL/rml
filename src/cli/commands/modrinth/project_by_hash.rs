use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::project;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct ProjectByHashArgs {
    #[arg(help = "SHA-1 or SHA-512 hash of a file")]
    pub hash: String,
}

pub async fn handler(args: ProjectByHashArgs, json: bool) {
    let p = match project::get_project_by_hash(&args.hash).await {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&p) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    println!(
        "{} {} ({}) — id: {}, type: {}, downloads: {}",
        Status::Ok.as_auto_colored_str(),
        sanitize(&p.title),
        sanitize(&p.slug),
        sanitize(&p.id),
        sanitize(&p.project_type),
        p.downloads
    );
}
