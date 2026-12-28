//! What only a site knows. Without an answer the card does without it.

use std::path::Path;

use super::card::Pack;

#[cfg(feature = "modrinth")]
pub async fn pack(instance: &str, project: Option<&str>) -> Option<Pack> {
    use rmlib::extra::instances::Instances;
    use rmlib::extra::modrinth::project::get_project;

    let found = match project {
        Some(id) => get_project(id).await.ok()?,
        None => Instances::load().ok()?.pack_project(instance).await.ok()?,
    };
    Some(Pack {
        slug: found.slug,
        icon: found.icon_url.filter(|url| !url.is_empty()),
    })
}

#[cfg(not(feature = "modrinth"))]
pub async fn pack(_instance: &str, _project: Option<&str>) -> Option<Pack> {
    None
}

/// Of the site account that belongs to `account`, else of the current one.
#[cfg(feature = "ely")]
pub async fn profile(auth: Option<&Path>, account: &str) -> Option<u64> {
    use rmlib::extra::ely::skins::{
        ElySkins, remember_site_id_at, site_accounts_at, site_id_at, site_session_at,
    };

    let sites = site_accounts_at(auth).ok()?;
    let name = sites.links.get(account).or(sites.current.as_ref())?;
    if let Some(id) = site_id_at(auth, name).ok()? {
        return Some(id);
    }
    let session = site_session_at(auth, name).ok()?;
    let id = ElySkins::new(session).whoami().await.ok()?.id;
    let _ = remember_site_id_at(auth, name, id);
    Some(id)
}

#[cfg(not(feature = "ely"))]
pub async fn profile(_auth: Option<&Path>, _account: &str) -> Option<u64> {
    None
}
