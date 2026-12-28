//! Renewing one saved profile, the same for both kinds of accounts.

use std::path::Path;

use musutils::types::Status;
use rmlib::extra::profiles::{self, ProfileKind, load_profile_at};

use crate::cli::text::sanitize;

/// Renews the profile if it is about to expire. Prints no tokens.
pub async fn renew(kind: ProfileKind, name: &str, dir: Option<&Path>, json: bool) {
    let before = load_profile_at(dir, kind, name)
        .unwrap_or_else(|e| crate::cli::fail(e))
        .map(|p| p.access_token);
    let profile = profiles::refresh_profile_at(dir, kind, name)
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
