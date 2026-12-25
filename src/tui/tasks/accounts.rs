//! Saved accounts and Ely.by skins.

use rmlib::extra::profiles::{
    DefaultAccount, ProfileKind, default_account, list_profiles, load_profile, offline_players,
};

use super::super::app::{AccountRow, Outcome};
#[cfg(feature = "ely")]
use super::super::app::{SiteRow, SkinRow, SkinSource};
use super::super::images::Source;
use super::super::text::sanitize;
use super::error;

/// The face of a player of Ely.by.
fn face(name: &str) -> Option<Source> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let url = format!("https://skinsystem.ely.by/skins/{name}.png");
    (!name.is_empty() && name.chars().all(plain)).then_some(Source::Face(url))
}

pub fn accounts() -> Outcome<Vec<AccountRow>> {
    let default = default_account().map_err(error)?;
    let is_default = |provider: ProfileKind, username: &str| {
        matches!(&default, Some(DefaultAccount::Profile { kind, username: name })
            if *kind == provider && name == username)
    };
    let mut rows = Vec::new();
    for (kind, provider) in [(ProfileKind::Ms, "ms"), (ProfileKind::Ely, "ely")] {
        for name in list_profiles(kind).map_err(error)? {
            // One that cannot be read is listed, so it can be deleted
            let profile = load_profile(kind, &name).ok().flatten();
            let uuid = profile.as_ref().and_then(|p| p.uuid.clone());
            let uuid = sanitize(&uuid.unwrap_or_default());
            let icon = match provider {
                "ms" if !uuid.is_empty() => Some(Source::Player(uuid.replace('-', ""))),
                "ely" => face(&name),
                _ => None,
            };
            rows.push(AccountRow {
                provider,
                default: is_default(kind, &name),
                name,
                uuid,
                license: profile.and_then(|p| p.has_license),
                icon,
            });
        }
    }
    let mut offline = offline_players().map_err(error)?;
    let chosen = match &default {
        Some(DefaultAccount::Offline { username }) => Some(username),
        _ => None,
    };
    if let Some(name) = chosen.filter(|name| !offline.contains(name)) {
        offline.push(name.clone());
    }
    rows.extend(offline.into_iter().map(|name| AccountRow {
        provider: "offline",
        default: chosen == Some(&name),
        name: sanitize(&name),
        ..AccountRow::default()
    }));
    Ok(rows)
}

/// The full address of a texture of the site.
#[cfg(feature = "ely")]
fn texture(url: Option<String>, slim: bool) -> Option<Source> {
    let url = url?;
    Some(Source::Skin {
        url: match url.strip_prefix("//") {
            Some(rest) => format!("https://{rest}"),
            None => url.replacen("http://", "https://", 1),
        },
        slim,
        outer: true,
    })
}

/// The skin the account wears, if it wears one.
#[cfg(feature = "ely")]
async fn worn(
    site: &rmlib::extra::ely::skins::ElySkins,
    account: rmlib::extra::ely::skins::ElyAccount,
) -> Option<SkinRow> {
    let id = account.skin_id()?;
    Some(match site.info(id).await {
        Ok(skin) => SkinRow {
            id,
            slim: skin.is_slim,
            tags: skin.tags.iter().map(|t| sanitize(t)).collect(),
            wearers: skin.count_wearers,
            views: skin.count_views_total,
            icon: texture(skin.skin_url, skin.is_slim),
        },
        // Its page may be closed to others; the picture is known all the same
        Err(_) => SkinRow {
            id,
            icon: texture(account.skin.and_then(|s| s.skin_url), false),
            ..SkinRow::default()
        },
    })
}

/// Who is signed in to the site, if anybody.
#[cfg(feature = "ely")]
pub async fn site(offline: bool) -> Outcome<Option<SiteRow>> {
    use rmlib::extra::ely::skins::{ELY_COOKIE_ENV, ElySkins, ElySkinsError, resolve_session};
    let variable = std::env::var(ELY_COOKIE_ENV).is_ok_and(|key| !key.trim().is_empty());
    let session = match resolve_session(None, None) {
        Ok(session) => session,
        Err(ElySkinsError::NotAuthenticated(_)) => return Ok(None),
        Err(e) => return Err(error(e)),
    };
    let mut row = SiteRow {
        variable,
        ..SiteRow::default()
    };
    if offline {
        row.problem = Some("not checked: this is an offline session".into());
        return Ok(Some(row));
    }
    let site = ElySkins::new(session);
    match site.whoami().await {
        Ok(account) => {
            row.icon = face(&account.nickname);
            row.nickname = sanitize(&account.nickname);
            row.id = Some(account.id);
            row.skin = worn(&site, account).await;
        }
        Err(e) => row.problem = Some(error(e)),
    }
    Ok(Some(row))
}

#[cfg(feature = "ely")]
pub async fn skins(
    source: SkinSource,
    page: u32,
    words: Vec<std::ffi::OsString>,
) -> Outcome<(Vec<SkinRow>, u32)> {
    use crate::cli::commands::ely::filter_of;
    use rmlib::extra::ely::skins::{ElySkins, SkinFilter, resolve_session};
    let filter = SkinFilter {
        page,
        ..filter_of(&words).unwrap_or_default()
    };
    let signed = || {
        resolve_session(None, None).map(ElySkins::new).map_err(|_| {
            "this needs the login of the Ely.by site: see the tab 'Skin site login'".to_string()
        })
    };
    let found = match source {
        SkinSource::Catalogue => ElySkins::anonymous().list(&filter).await,
        SkinSource::Mine => signed()?.mine(&filter).await,
        SkinSource::Stored => signed()?.stored(&filter).await,
        SkinSource::Worn => {
            let site = signed()?;
            let account = site.whoami().await.map_err(error)?;
            return Ok((worn(&site, account).await.into_iter().collect(), 1));
        }
    }
    .map_err(error)?;
    let rows = found
        .items
        .into_iter()
        .map(|s| SkinRow {
            id: s.id,
            slim: s.is_slim,
            tags: s.tags.iter().map(|t| sanitize(t)).collect(),
            wearers: s.count_wearers,
            views: s.count_views_total,
            icon: texture(s.skin_url, s.is_slim),
        })
        .collect();
    Ok((rows, found.last.max(1)))
}
