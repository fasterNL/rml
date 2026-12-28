use clap::Args;
use musutils::types::Status;

use super::confirm::confirm;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct LoginArgs {
    #[arg(short = 'j', long = "json", help = "Print the result as JSON")]
    pub json: bool,
    #[cfg(feature = "profiles")]
    #[arg(long, help = "Save the account as a profile")]
    pub save: bool,
    #[arg(long, help = "Print sensitive data without prompting")]
    pub no_wait: bool,
}

pub async fn handler(args: LoginArgs, auth_path: Option<std::path::PathBuf>) {
    let device = match rmlib::core::auth::request_device_code().await {
        Ok(d) => d,
        Err(e) => {
            crate::cli::fail(format_args!(
                "failed to start Microsoft authentication: {}",
                e
            ));
        }
    };

    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    eprintln!("{line}");
    eprintln!(
        "{} Open the page and enter the code",
        Status::Inf.as_auto_colored_str()
    );
    eprintln!("{line}");
    eprintln!(
        "{} Page: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&device.verification_uri)
    );
    eprintln!(
        "{} Code: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&device.user_code)
    );
    eprintln!("{line}");
    eprintln!("Waiting for confirmation...");

    let tokens = match rmlib::core::auth::poll_device_code(auth_path.as_deref(), &device).await {
        Ok(t) => t,
        Err(e) => {
            crate::cli::fail(format_args!("Microsoft authentication failed: {}", e));
        }
    };
    super::warn_open_tokens(auth_path.as_deref());

    #[cfg(feature = "profiles")]
    if args.save {
        save_ms_profile(&tokens, auth_path.as_deref()).await;
    }

    if args.json {
        match serde_json::to_string_pretty(&tokens) {
            Ok(pretty) => println!("{pretty}"),
            Err(e) => crate::cli::fail(format_args!("failed to serialize auth result: {}", e)),
        }
        return;
    }

    if !confirm(
        "Press any key to show authentication data (personal tokens will be printed)...",
        args.no_wait,
    ) {
        return;
    }

    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    println!("{line}");
    println!(
        "{} Microsoft authentication successful",
        Status::Ok.as_auto_colored_str()
    );
    println!("{line}");
    println!(
        "{} Access token: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&tokens.access_token)
    );
    println!(
        "{} Refresh token: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&tokens.refresh_token)
    );
    println!("{line}");
}

#[cfg(feature = "profiles")]
async fn save_ms_profile(
    tokens: &rmlib::core::auth::MsTokens,
    auth_path: Option<&std::path::Path>,
) {
    use rmlib::extra::profiles::{Profile, ProfileKind, save_profile_at};

    match rmlib::core::auth::get_profile(&tokens.access_token).await {
        Ok(profile_data) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let profile = Profile {
                username: profile_data.username.clone(),
                uuid: Some(profile_data.uuid.clone()),
                access_token: profile_data.access_token.clone(),
                client_token: None,
                xuid: Some(profile_data.xuid.clone()),
                has_license: Some(profile_data.has_license),
                refresh_token: Some(tokens.refresh_token.clone()),
                expires_at: profile_data.expires_in.map(|secs| now + secs),
            };
            match save_profile_at(auth_path, ProfileKind::Ms, &profile) {
                Ok(path) => eprintln!(
                    "{}: profile saved to {}",
                    Status::Ok.as_auto_colored_str(),
                    sanitize(&path.display().to_string())
                ),
                Err(e) => crate::cli::fail(format_args!("failed to save profile: {}", e)),
            }
        }
        Err(e) => crate::cli::fail(format_args!("failed to resolve profile for saving: {}", e)),
    }
}
