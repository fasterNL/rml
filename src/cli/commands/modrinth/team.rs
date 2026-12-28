use clap::Args;

use rmlib::extra::modrinth::user;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct TeamArgs {
    #[arg(help = "Team ID")]
    pub team_id: String,
}

pub async fn handler(args: TeamArgs, json: bool) {
    let members = match user::get_team_members(&args.team_id).await {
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
