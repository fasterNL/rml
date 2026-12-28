use clap::Args;
use musutils::types::Status;

use super::confirm::confirm;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct RefreshArgs {
    #[arg(short = 'j', long = "json", help = "Print the result as JSON")]
    pub json: bool,
    #[arg(long, help = "Print sensitive data without prompting")]
    pub no_wait: bool,
    #[cfg(feature = "profiles")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with = "no_wait",
        help = "Renew only this saved profile, if it is about to expire; prints no tokens",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::profile_names)
    )]
    pub profile: Option<String>,
}

#[cfg(feature = "profiles")]
async fn renew(name: &str, dir: Option<&std::path::Path>, json: bool) {
    use rmlib::extra::profiles::{ProfileKind, load_profile_at, refresh_ms_profile_at};

    let before = load_profile_at(dir, ProfileKind::Ms, name)
        .unwrap_or_else(|e| crate::cli::fail(e))
        .map(|p| p.access_token);
    let profile = refresh_ms_profile_at(dir, name)
        .await
        .unwrap_or_else(|e| crate::cli::fail(format_args!("failed to renew {name:?}: {e}")));
    let renewed = before.is_some_and(|token| token != profile.access_token);
    if json {
        println!(
            "{}",
            serde_json::json!({
                "profile": profile.username,
                "renewed": renewed,
                "expires_at": profile.expires_at,
            })
        );
        return;
    }
    let what = if renewed { "renewed" } else { "still valid:" };
    println!(
        "{}: {what} {}",
        Status::Ok.as_auto_colored_str(),
        sanitize(&profile.username)
    );
}

pub async fn handler(args: RefreshArgs, auth_path: Option<std::path::PathBuf>) {
    #[cfg(feature = "profiles")]
    if let Some(name) = &args.profile {
        return renew(name, auth_path.as_deref(), args.json).await;
    }
    let saved = match rmlib::core::auth::load_tokens_at(auth_path.as_deref()) {
        Ok(Some(t)) => t,
        Ok(None) => {
            crate::cli::fail("no saved Microsoft tokens; run `rml login ms login` first");
        }
        Err(e) => {
            crate::cli::fail(format_args!("failed to read saved tokens: {}", e));
        }
    };

    let tokens =
        match rmlib::core::auth::refresh_at(auth_path.as_deref(), &saved.refresh_token).await {
            Ok(t) => t,
            Err(e) => {
                crate::cli::fail(format_args!("failed to refresh Microsoft tokens: {}", e));
            }
        };

    #[cfg(feature = "profiles")]
    {
        use rmlib::extra::profiles::{self, ProfileKind};
        let dir = auth_path.as_deref();
        let names = profiles::list_profiles_at(dir, ProfileKind::Ms)
            .unwrap_or_else(|e| crate::cli::fail(e));
        if !names.is_empty() {
            let fresh = rmlib::core::auth::get_profile(&tokens.access_token)
                .await
                .unwrap_or_else(|e| crate::cli::fail(e));
            if fresh.has_license {
                for name in names {
                    if let Some(mut p) = profiles::load_profile_at(dir, ProfileKind::Ms, &name)
                        .unwrap_or_else(|e| crate::cli::fail(e))
                        && p.uuid.as_deref() == Some(&fresh.uuid)
                        && p.username == name
                    {
                        p.access_token = fresh.access_token.clone();
                        p.xuid = Some(fresh.xuid.clone());
                        p.has_license = Some(true);
                        profiles::save_profile_at(dir, ProfileKind::Ms, &p)
                            .unwrap_or_else(|e| crate::cli::fail(e));
                    }
                }
            }
        }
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
        "{} Microsoft tokens refreshed",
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
