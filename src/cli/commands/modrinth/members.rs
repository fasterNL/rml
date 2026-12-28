use clap::Args;

use rmlib::extra::modrinth::project;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct MembersArgs {
    #[arg(help = "Project ID or slug")]
    pub project_id: String,
}

pub async fn handler(args: MembersArgs, json: bool) {
    let project_id = match project::get_project(&args.project_id).await {
        Ok(p) => p.id,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let members = match project::get_project_members(&project_id).await {
        Ok(m) => m,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&members) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    if members.is_empty() {
        println!("no members.");
        return;
    }

    println!("\n--- {} member(s) ---", members.len());
    for m in &members {
        let name = m
            .user
            .as_ref()
            .map(|u| u.name.clone().unwrap_or_else(|| u.username.clone()))
            .unwrap_or_else(|| "-".to_string());
        println!("- {} — role: {}", sanitize(&name), sanitize(&m.role));
    }
    println!();
}
