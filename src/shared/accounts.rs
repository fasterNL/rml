//! Saved accounts and Ely.by skins.

use std::path::Path;

use rmlib::core::secret::is_encrypted;
use rmlib::extra::profiles::{
    DefaultAccount, ProfileKind, default_account_at, list_profiles_at, load_profile_at,
    offline_players_at, profile_path_at,
};

use super::images::Source;
use super::text::sanitize;
use super::{Outcome, error};

#[derive(Debug, Clone, Default)]
pub struct AccountRow {
    /// `ms`, `ely` or `offline`.
    pub provider: &'static str,
    /// Used by launches that name no account.
    pub default: bool,
    pub name: String,
    pub uuid: String,
    pub license: Option<bool>,
    /// The file of the login is not encrypted.
    pub open: bool,
    pub icon: Option<Source>,
}

/// The login of the Ely.by website, which only the skins use.
#[derive(Debug, Clone, Default)]
pub struct SiteRow {
    /// Empty if the site was not asked, or did not say.
    pub nickname: String,
    pub id: Option<u64>,
    /// The key comes from `ELY_COOKIE`, not from the saved session.
    pub variable: bool,
    /// The file of the login is not encrypted.
    pub open: bool,
    pub problem: Option<String>,
    pub icon: Option<Source>,
    /// What the account wears.
    pub skin: Option<SkinRow>,
}

#[derive(Debug, Clone, Default)]
pub struct SkinRow {
    pub id: u64,
    pub slim: bool,
    pub tags: Vec<String>,
    pub wearers: u64,
    pub views: u64,
    pub icon: Option<Source>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkinSource {
    #[default]
    Catalogue,
    Mine,
    Stored,
    /// The one the account wears.
    Worn,
}

impl SkinSource {
    pub fn title(self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue",
            Self::Mine => "uploaded by me",
            Self::Stored => "my wardrobe",
            Self::Worn => "what I wear now",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Catalogue => Self::Mine,
            Self::Mine => Self::Stored,
            Self::Stored => Self::Worn,
            Self::Worn => Self::Catalogue,
        }
    }
}

/// The face of a player of Ely.by.
pub fn face(name: &str) -> Option<Source> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let url = format!("https://skinsystem.ely.by/skins/{name}.png");
    (!name.is_empty() && name.chars().all(plain)).then_some(Source::Face(url))
}

fn not_encrypted(file: &Path) -> bool {
    matches!(is_encrypted(file), Ok(false))
}

/// Of the accounts directory `auth`, or of the configured one.
pub fn accounts(auth: Option<&Path>) -> Outcome<Vec<AccountRow>> {
    let default = default_account_at(auth).map_err(error)?;
    let is_default = |provider: ProfileKind, username: &str| {
        matches!(&default, Some(DefaultAccount::Profile { kind, username: name })
            if *kind == provider && name == username)
    };
    let mut rows = Vec::new();
    for (kind, provider) in [(ProfileKind::Ms, "ms"), (ProfileKind::Ely, "ely")] {
        for name in list_profiles_at(auth, kind).map_err(error)? {
            // One that cannot be read is listed, so it can be deleted
            let profile = load_profile_at(auth, kind, &name).ok().flatten();
            // Only now: reading encrypts the file of an older version
            let path = profile_path_at(auth, kind, &name);
            let open = path.is_ok_and(|path| not_encrypted(&path));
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
                open,
                icon,
            });
        }
    }
    let mut offline = offline_players_at(auth).map_err(error)?;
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
pub fn texture(url: Option<String>, slim: bool) -> Option<Source> {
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
pub async fn worn(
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

/// The session of the saved site account `account`; without one, the current session.
#[cfg(feature = "ely")]
pub fn site_session(
    dir: Option<&std::path::Path>,
    account: Option<&str>,
) -> Result<rmlib::extra::ely::skins::ElySession, rmlib::extra::ely::skins::ElySkinsError> {
    use rmlib::extra::ely::skins::{resolve_session, site_session_at};
    match account {
        Some(name) => site_session_at(dir, name),
        None => resolve_session(None, dir),
    }
}

/// Who is signed in to the site, if anybody.
#[cfg(feature = "ely")]
pub async fn site(offline: bool) -> Outcome<Option<SiteRow>> {
    use rmlib::extra::ely::skins::{
        ELY_COOKIE_ENV, ElySkins, ElySkinsError, resolve_session, session_path_at,
    };
    let variable = std::env::var(ELY_COOKIE_ENV).is_ok_and(|key| !key.trim().is_empty());
    let session = match resolve_session(None, None) {
        Ok(session) => session,
        Err(ElySkinsError::NotAuthenticated(_)) => return Ok(None),
        Err(e) => return Err(error(e)),
    };
    let mut row = SiteRow {
        variable,
        open: !variable && session_path_at(None).is_ok_and(|path| not_encrypted(&path)),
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
    filter: rmlib::extra::ely::skins::SkinFilter,
    account: Option<String>,
) -> Outcome<(Vec<SkinRow>, u32)> {
    use rmlib::extra::ely::skins::ElySkins;
    let signed = || {
        site_session(None, account.as_deref())
            .map(ElySkins::new)
            .map_err(|_| {
                "this needs the login of the Ely.by site: see 'Skin site login'".to_string()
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

/// The key of the logins must not land in the password store of whoever runs the tests.
#[cfg(test)]
pub fn hide_password_store() {
    #[cfg(target_os = "linux")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_logins_are_marked() {
        hide_password_store();
        let dir = tempfile::tempdir().unwrap();
        let ms = dir.path().join("profiles/ms");
        std::fs::create_dir_all(&ms).unwrap();
        let old = r#"{"username":"Old","access_token":"t","has_license":true}"#;
        std::fs::write(ms.join("Old.json"), old).unwrap();
        let foreign = r#"{"encrypted":"elsewhere","data":"AAAA"}"#;
        std::fs::write(ms.join("Foreign.json"), foreign).unwrap();
        // Another program is saving a login: this one is not encrypted yet
        let lock = std::fs::File::create(ms.join("logins.lock")).unwrap();
        lock.lock().unwrap();
        let rows = || {
            let rows = accounts(Some(dir.path())).unwrap().into_iter();
            rows.map(|row| (row.name, row.license, row.open))
                .collect::<Vec<_>>()
        };
        let expected = |open| {
            [
                ("Foreign".to_string(), None, false),
                ("Old".to_string(), Some(true), open),
            ]
        };
        assert_eq!(rows(), expected(true));
        drop(lock);
        if cfg!(windows) {
            assert_eq!(rows(), expected(false));
        }
    }
}
