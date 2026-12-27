//! Searching Modrinth, and modpacks as new instances.

use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::{
    SearchIndex, SearchOptions, SideSupport, Version, VersionFilters, compatible_loaders, project,
    replaces, search, version,
};
use tokio::sync::mpsc::UnboundedSender;

use super::super::app::{
    DependencyRequest, DependencyRow, Hit, Outcome, Page, ProjectView, ReleaseRow, Reply,
    SearchRequest, Site,
};
use super::super::images::Source;
use super::super::text::{clean, clean_lines};
use super::error;
pub use crate::shared::modrinth::is_rule;
pub use crate::shared::modrinth::{own_builds_first, plain};
use crate::shared::modrinth::{present, project_type};

fn side(name: &str) -> Option<SideSupport> {
    Some(match name {
        "required" => SideSupport::Required,
        "optional" => SideSupport::Optional,
        "unsupported" => SideSupport::Unsupported,
        "unknown" => SideSupport::Unknown,
        _ => return None,
    })
}

fn some(text: &str) -> Vec<String> {
    Some(text.to_string())
        .filter(|t| !t.is_empty())
        .into_iter()
        .collect()
}

pub async fn find(request: &SearchRequest) -> Outcome<(Vec<Hit>, u64)> {
    let options = SearchOptions {
        query: Some(request.query.clone()),
        project_type: project_type(&request.kind),
        game_versions: some(&request.game_version),
        loaders: request
            .loader
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        categories: some(&request.category),
        client_side: side(&request.client_side),
        server_side: side(&request.server_side),
        index: match request.index.as_str() {
            "relevance" => Some(SearchIndex::Relevance),
            "downloads" => Some(SearchIndex::Downloads),
            "follows" => Some(SearchIndex::Follows),
            "newest" => Some(SearchIndex::Newest),
            "updated" => Some(SearchIndex::Updated),
            _ => None,
        },
        page: None,
        limit: Some(request.limit),
        offset: Some(request.page.saturating_sub(1).saturating_mul(request.limit)),
    };
    let found = search(&options).await.map_err(error)?;
    let hits = found
        .hits
        .into_iter()
        .map(|hit| Hit {
            site: Site::Modrinth,
            id: hit.project_id,
            // What was asked for: a datapack is also listed as a mod
            kind: match project_type(&request.kind) {
                Some(kind) => kind.as_str().to_string(),
                None => clean(&hit.project_type),
            },
            title: clean(&hit.title),
            author: clean(&hit.author),
            description: clean(&hit.description),
            categories: hit.display_categories.iter().map(|c| clean(c)).collect(),
            downloads: hit.downloads,
            follows: hit.follows,
            updated: clean(hit.date_modified.get(..10).unwrap_or("")),
            icon: hit.icon_url.filter(|u| !u.is_empty()).map(Source::Url),
        })
        .collect();
    Ok((hits, found.total_hits))
}

pub async fn details(id: &str) -> Outcome<ProjectView> {
    let p = project::get_project(id).await.map_err(error)?;
    let mut facts = vec![
        ("Type", clean(&p.project_type)),
        ("Downloads", p.downloads.to_string()),
        ("Followers", p.followers.to_string()),
        ("Client", clean(&p.client_side)),
        ("Server", clean(&p.server_side)),
        ("Loaders", clean(&p.loaders.join(", "))),
    ];
    if let (Some(old), Some(new)) = (p.game_versions.first(), p.game_versions.last()) {
        facts.push(("Minecraft", clean(&format!("{old} – {new}"))));
    }
    if let Some(license) = &p.license {
        facts.push(("License", clean(&license.id)));
    }
    if let Some(updated) = &p.updated {
        facts.push(("Updated", clean(updated.get(..10).unwrap_or(updated))));
    }
    facts.push((
        "Page",
        format!("modrinth.com/{}/{}", clean(&p.project_type), clean(&p.slug)),
    ));
    facts.retain(|(_, value)| !value.is_empty());
    let mut lines = vec![clean(&p.description), String::new()];
    lines.extend(plain(&clean_lines(&p.body)));
    let gallery = p
        .gallery
        .into_iter()
        .map(|g| {
            let title = g.title.or(g.description).unwrap_or_default();
            let source = match g.raw_url.filter(|u| !u.is_empty() && *u != g.url) {
                Some(full) => Source::Shot { full, small: g.url },
                None => Source::Url(g.url),
            };
            (source, clean(&title))
        })
        .collect();
    Ok(ProjectView {
        page: Page::new(clean(&p.title), lines),
        hit: Hit {
            id: p.id,
            kind: clean(&p.project_type),
            title: clean(&p.title),
            description: clean(&p.description),
            icon: p.icon_url.filter(|u| !u.is_empty()).map(Source::Url),
            ..Hit::default()
        },
        facts,
        gallery,
        picture: None,
    })
}

/// The versions of a project that fit, the newest first.
pub async fn releases(id: &str, game: &str, loader: &str) -> Outcome<Vec<ReleaseRow>> {
    let wanted = |text| Some(some(text)).filter(|v| !v.is_empty());
    let filters = VersionFilters {
        game_versions: wanted(game),
        // A server takes several
        loaders: Some(
            loader
                .split_whitespace()
                .flat_map(compatible_loaders)
                .collect::<Vec<_>>(),
        )
        .filter(|l| !l.is_empty()),
        ..VersionFilters::default()
    };
    let mut versions = version::get_project_versions(id, &filters)
        .await
        .map_err(error)?;
    if versions.is_empty() {
        let fits = [game, loader].join(" ");
        return Err(match fits.trim() {
            "" => "this project has no versions".into(),
            fits => format!("no version of this project is for {fits}"),
        });
    }
    versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    let own = loader.split_whitespace().next().unwrap_or_default();
    own_builds_first(&mut versions, own);
    let row = |v: Version| ReleaseRow {
        games: clean(&match (v.game_versions.first(), v.game_versions.last()) {
            (Some(old), Some(new)) if old != new => format!("{old} – {new}"),
            (Some(only), _) => only.clone(),
            _ => String::new(),
        }),
        loaders: clean(&v.loaders.join(", ")),
        number: clean(&v.version_number),
        channel: clean(&v.version_type),
        date: clean(v.date_published.get(..10).unwrap_or("")),
        id: v.id,
    };
    Ok(versions.into_iter().map(row).collect())
}

/// What a version of a project names as its dependencies.
pub async fn dependencies(request: &DependencyRequest) -> Outcome<(String, Vec<DependencyRow>)> {
    let id = match &request.version {
        Some(id) => id.clone(),
        None => {
            let all = releases(&request.project.id, &request.game, &request.loader).await?;
            let release = all.iter().find(|r| r.channel == "release");
            release
                .or(all.first())
                .map(|r| r.id.clone())
                .unwrap_or_default()
        }
    };
    let chosen = version::get_version(&id).await.map_err(error)?;
    let title = clean(&format!(
        "{} {}",
        request.project.title, chosen.version_number
    ));
    let mut named = Vec::new();
    for dependency in chosen.dependencies {
        let project = match (&dependency.project_id, &dependency.version_id) {
            (Some(project), _) => Some(project.clone()),
            (None, Some(id)) => version::get_version(id).await.ok().map(|v| v.project_id),
            (None, None) => None,
        };
        named.push((project, dependency));
    }
    let ids: Vec<String> = named.iter().filter_map(|n| n.0.clone()).collect();
    let (projects, present) = if ids.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let (projects, present) = tokio::join!(
            project::get_projects(&ids),
            present(&request.dir, &["mods", "plugins"])
        );
        (projects.map_err(error)?, present)
    };
    let mut rows: Vec<DependencyRow> = Vec::new();
    for (id, dependency) in named {
        let known = projects.iter().find(|p| Some(&p.id) == id.as_ref());
        let hit = match known {
            Some(p) => Hit {
                id: p.id.clone(),
                kind: clean(&p.project_type),
                title: clean(&p.title),
                description: clean(&p.description),
                icon: p
                    .icon_url
                    .clone()
                    .filter(|u| !u.is_empty())
                    .map(Source::Url),
                ..Hit::default()
            },
            None => Hit {
                title: clean(&dependency.file_name.or(id).unwrap_or_default()),
                description: "not on Modrinth".into(),
                ..Hit::default()
            },
        };
        if !hit.title.is_empty() && !rows.iter().any(|r| r.hit.title == hit.title) {
            rows.push(DependencyRow {
                installed: present
                    .iter()
                    .any(|p| replaces(request.loader.split_whitespace().next(), p, &hit.id)),
                kind: clean(&dependency.dependency_type),
                hit,
            });
        }
    }
    let order = ["required", "optional", "incompatible"];
    rows.sort_by_key(|r| order.iter().position(|k| *k == r.kind).unwrap_or(9));
    Ok((title, rows))
}

/// A version of a modpack as a new instance.
pub async fn install_pack(
    instances: Instances,
    version: &str,
    replies: UnboundedSender<Reply>,
) -> Outcome<String> {
    let say = move |text: String| {
        let _ = replies.send(Reply::Progress(text));
    };
    let (pack, name) = crate::shared::modrinth::install_pack(instances, version, say).await?;
    Ok(format!("installed {pack} as {name}; p starts it"))
}
