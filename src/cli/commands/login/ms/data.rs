use clap::Args;
use musutils::types::Status;

use super::confirm::confirm;

#[derive(Args, Debug)]
pub struct DataArgs {
    #[arg(short = 'j', long = "json", help = "Print the result as JSON")]
    pub json: bool,
    #[cfg(feature = "profiles")]
    #[arg(long, help = "Save the account as a profile")]
    pub save: bool,
    #[arg(long, help = "Print sensitive data without prompting")]
    pub no_wait: bool,
}

pub async fn handler(args: DataArgs, auth_path: Option<std::path::PathBuf>) {
    let profile = match rmlib::core::auth::get_data_at(auth_path.as_deref()).await {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(format_args!("failed to get Minecraft profile: {}", e));
        }
    };

    if !profile.has_license {
        eprintln!(
            "{}: account has no Minecraft license; license-dependent fields are placeholders",
            Status::Warn.for_stderr()
        );
    }

    #[cfg(feature = "profiles")]
    if args.save {
        use rmlib::extra::profiles::{Profile, ProfileKind, save_profile_at};
        let stored = Profile {
            username: profile.username.clone(),
            uuid: Some(profile.uuid.clone()),
            access_token: profile.access_token.clone(),
            client_token: None,
            xuid: Some(profile.xuid.clone()),
            has_license: Some(profile.has_license),
        };
        match save_profile_at(auth_path.as_deref(), ProfileKind::Ms, &stored) {
            Ok(path) => eprintln!(
                "{}: profile saved to {}",
                Status::Ok.as_auto_colored_str(),
                path.display()
            ),
            Err(e) => crate::cli::fail(format_args!("failed to save profile: {}", e)),
        }
    }

    if args.json {
        match serde_json::to_string_pretty(&profile) {
            Ok(pretty) => println!("{pretty}"),
            Err(e) => crate::cli::fail(format_args!("failed to serialize profile: {}", e)),
        }
        return;
    }

    if !confirm(
        "Press any key to show profile data (personal token will be printed)...",
        args.no_wait,
    ) {
        return;
    }

    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    println!("{line}");
    if profile.has_license {
        println!(
            "{} Minecraft profile retrieved",
            Status::Ok.as_auto_colored_str()
        );
    } else {
        println!(
            "{} Minecraft profile retrieved (no license)",
            Status::Warn.for_stderr()
        );
    }
    println!("{line}");
    println!(
        "{} Username:     {}",
        Status::Note.as_auto_colored_str(),
        profile.username
    );
    println!(
        "{} UUID:         {}",
        Status::Note.as_auto_colored_str(),
        profile.uuid
    );
    println!(
        "{} Access token: {}",
        Status::Note.as_auto_colored_str(),
        profile.access_token
    );
    println!(
        "{} XUID:         {}",
        Status::Note.as_auto_colored_str(),
        profile.xuid
    );
    println!("{line}");
}
