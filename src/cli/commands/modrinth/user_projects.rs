use clap::Args;

use rmlib::extra::modrinth::user;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct UserProjectsArgs {
    #[arg(help = "User ID")]
    pub user_id: String,
}

pub async fn handler(args: UserProjectsArgs, json: bool) {
    let projects = match user::get_user_projects(&args.user_id).await {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&projects) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    if projects.is_empty() {
        println!("no projects.");
        return;
    }

    println!("\n--- {} project(s) ---", projects.len());
    for p in &projects {
        println!(
            "- {} ({}) [{}] ↓{}",
            sanitize(&p.title),
            sanitize(&p.slug),
            sanitize(&p.project_type),
            p.downloads
        );
    }
    println!();
}
