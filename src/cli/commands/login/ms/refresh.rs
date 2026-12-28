use clap::Args;
use musutils::types::Status;
#[cfg(feature = "profiles")]
use rmlib::extra::profiles::{self, Profile, ProfileError, ProfileKind, load_profile_at};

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
    let before = load_profile_at(dir, ProfileKind::Ms, name)
        .unwrap_or_else(|e| crate::cli::fail(e))
        .map(|p| p.access_token);
    let profile = profiles::refresh_ms_profile_at(dir, name)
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

/// One that cannot be decrypted is left out with a warning, so that the others are renewed.
#[cfg(feature = "profiles")]
fn profiles_of(
    uuid: &str,
    names: Vec<String>,
    dir: Option<&std::path::Path>,
) -> impl Iterator<Item = Result<Profile, ProfileError>> {
    names.into_iter().filter_map(move |name| {
        match load_profile_at(dir, ProfileKind::Ms, &name).transpose()? {
            Ok(p) if p.uuid.as_deref() == Some(uuid) && p.username == name => Some(Ok(p)),
            Ok(_) => None,
            Err(e @ ProfileError::Unreadable(_)) => {
                eprintln!(
                    "{}: failed to renew {name:?}: {}",
                    Status::Warn.for_stderr(),
                    crate::cli::text::sanitize(&e.to_string())
                );
                None
            }
            Err(e) => Some(Err(e)),
        }
    })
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
        let dir = auth_path.as_deref();
        let names = profiles::list_profiles_at(dir, ProfileKind::Ms)
            .unwrap_or_else(|e| crate::cli::fail(e));
        if !names.is_empty() {
            let fresh = rmlib::core::auth::get_profile(&tokens.access_token)
                .await
                .unwrap_or_else(|e| crate::cli::fail(e));
            if fresh.has_license {
                for found in profiles_of(&fresh.uuid, names, dir) {
                    let mut p = found.unwrap_or_else(|e| crate::cli::fail(e));
                    p.access_token = fresh.access_token.clone();
                    p.xuid = Some(fresh.xuid.clone());
                    p.has_license = Some(true);
                    profiles::save_profile_at(dir, ProfileKind::Ms, &p)
                        .unwrap_or_else(|e| crate::cli::fail(e));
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

#[cfg(all(test, feature = "profiles"))]
mod tests {
    use super::*;

    #[test]
    fn a_profile_that_cannot_be_decrypted_does_not_stop_the_others() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("profiles/ms");
        std::fs::create_dir_all(&dir).unwrap();
        let foreign = r#"{"encrypted":"elsewhere","data":"AAAA"}"#;
        for (name, text) in [
            ("Foreign", foreign),
            (
                "Musek",
                r#"{"username":"Musek","access_token":"t","uuid":"1"}"#,
            ),
            (
                "Other",
                r#"{"username":"Other","access_token":"t","uuid":"2"}"#,
            ),
        ] {
            std::fs::write(dir.join(format!("{name}.json")), text).unwrap();
        }
        let found = || {
            let names = profiles::list_profiles_at(Some(root.path()), ProfileKind::Ms).unwrap();
            profiles_of("1", names, Some(root.path()))
                .map(|p| p.map(|p| p.username))
                .collect::<Result<Vec<_>, _>>()
        };
        assert_eq!(found().unwrap(), ["Musek"]);
        let kept = std::fs::read_to_string(dir.join("Foreign.json")).unwrap();
        assert_eq!(kept, foreign);

        std::fs::write(dir.join("Damaged.json"), "not json").unwrap();
        assert!(matches!(found(), Err(ProfileError::Json(_))));
    }
}
