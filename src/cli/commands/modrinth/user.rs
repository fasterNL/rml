use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::user;

use super::output::one_line;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct UserArgs {
    #[arg(help = "User ID or username")]
    pub id_or_username: String,
}

pub async fn handler(args: UserArgs, json: bool) {
    let u = match user::get_user(&args.id_or_username).await {
        Ok(u) => u,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&u) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    println!("{line}");
    println!(
        "{} {} ({})",
        Status::Ok.as_auto_colored_str(),
        sanitize(u.name.as_ref().unwrap_or(&u.username)),
        sanitize(&u.username)
    );
    println!("{line}");
    println!(
        "{} id:      {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&u.id)
    );
    if let Some(bio) = &u.bio
        && !bio.is_empty()
    {
        println!(
            "{} bio:     {}",
            Status::Note.as_auto_colored_str(),
            one_line(bio)
        );
    }
    println!("{line}");
}
