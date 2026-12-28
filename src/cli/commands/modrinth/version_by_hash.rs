use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::version;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct VersionByHashArgs {
    #[arg(help = "SHA-1 or SHA-512 hash")]
    pub hash: String,
}

pub async fn handler(args: VersionByHashArgs, json: bool) {
    let v = match version::get_version_by_hash(&args.hash).await {
        Ok(v) => v,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&v) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    println!(
        "{} {} ({}) — version id {}, project {}",
        Status::Ok.as_auto_colored_str(),
        sanitize(&v.name),
        sanitize(&v.version_number),
        sanitize(&v.id),
        sanitize(&v.project_id)
    );
}
