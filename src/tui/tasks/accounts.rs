//! Saved accounts and Ely.by skins.

use rmlib::extra::profiles::{ProfileKind, list_profiles, load_profile};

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
                name,
                uuid,
                license: profile.and_then(|p| p.has_license),
                icon,
            });
        }
    }
    Ok(rows)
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
    match ElySkins::new(session).whoami().await {
        Ok(account) => {
            row.icon = face(&account.nickname);
            row.nickname = sanitize(&account.nickname);
            row.id = Some(account.id);
        }
        Err(e) => row.problem = Some(error(e)),
    }
    Ok(Some(row))
}

#[cfg(feature = "ely")]
pub async fn skins(source: SkinSource, page: u32) -> Outcome<(Vec<SkinRow>, u32)> {
    use rmlib::extra::ely::skins::{ElySkins, SkinFilter, resolve_session};
    let filter = SkinFilter {
        page,
        ..SkinFilter::default()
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
            icon: s.skin_url.map(|url| Source::Skin {
                url: match url.strip_prefix("//") {
                    Some(rest) => format!("https://{rest}"),
                    None => url.replacen("http://", "https://", 1),
                },
                slim: s.is_slim,
            }),
        })
        .collect();
    Ok((rows, found.last.max(1)))
}
