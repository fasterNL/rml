//! Searching Modrinth, and modpacks as new instances.

use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::{
    ProjectType, SearchIndex, SearchOptions, SideSupport, VersionFilters, download_to_sha512,
    project, search, version,
};
use tokio::sync::mpsc::UnboundedSender;

use super::super::app::{Hit, Outcome, Page, ProjectView, Reply, SearchRequest};
use super::super::images::Source;
use super::super::text::{clean, clean_lines};
use super::error;

fn project_type(kind: &str) -> Option<ProjectType> {
    Some(match kind {
        "mod" => ProjectType::Mod,
        "modpack" => ProjectType::Modpack,
        "resourcepack" => ProjectType::Resourcepack,
        "shader" => ProjectType::Shader,
        "datapack" => ProjectType::Datapack,
        "plugin" => ProjectType::Plugin,
        "world" => ProjectType::World,
        _ => return None,
    })
}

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
        loaders: some(&request.loader),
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

/// A description without the pictures and HTML of a web page.
pub fn plain(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let mut text = String::new();
        let mut rest = line.as_str();
        while let Some(start) = rest.find('<') {
            text.push_str(&rest[..start]);
            let tag = &rest[start..];
            let is_tag = tag[1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
            match tag.find('>') {
                Some(end) if is_tag => rest = &tag[end + 1..],
                _ => {
                    text.push('<');
                    rest = &tag[1..];
                }
            }
        }
        text.push_str(rest);
        let text = links(&text);
        let was_text = !line.trim().is_empty();
        if text.trim().is_empty() && (was_text || out.last().is_none_or(|l| l.is_empty())) {
            continue;
        }
        out.push(text.trim_end().to_string());
    }
    out
}

/// `[text](address)` as the text, and `![text](address)` as nothing.
fn links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let picture = rest[..open].ends_with('!');
        let inside = &rest[open + 1..];
        // The bracket that closes this one: a link may hold a picture
        let mut depth = 1;
        let close = inside.char_indices().find_map(|(i, c)| {
            depth += match c {
                '[' => 1,
                ']' => -1,
                _ => 0,
            };
            (depth == 0).then_some(i)
        });
        let end = close.and_then(|close| {
            let after = inside[close + 1..].strip_prefix('(')?;
            Some((close, close + 2 + after.find(')')? + 1))
        });
        let Some((close, end)) = end else {
            out.push_str(&rest[..=open]);
            rest = inside;
            continue;
        };
        if picture {
            out.push_str(&rest[..open - 1]);
        } else {
            out.push_str(&rest[..open]);
            out.push_str(&links(&inside[..close]));
        }
        rest = &inside[end..];
    }
    out.push_str(rest);
    out
}

/// The newest release of a modpack as a new instance.
pub async fn install_pack(
    instances: Instances,
    id: &str,
    game_version: &str,
    replies: UnboundedSender<Reply>,
) -> Outcome<String> {
    let say = |text: String| {
        let _ = replies.send(Reply::Progress(text));
    };
    say("looking for the newest release".into());
    let filters = VersionFilters {
        game_versions: Some(some(game_version)).filter(|v| !v.is_empty()),
        ..VersionFilters::default()
    };
    let versions = version::get_project_versions(id, &filters)
        .await
        .map_err(error)?;
    // Packs that never had a release still have something to offer
    let chosen = versions
        .iter()
        .find(|v| v.is_release())
        .or_else(|| versions.first())
        .ok_or_else(|| match game_version {
            "" => "this modpack has no versions".to_string(),
            version => format!("no version of this modpack is for Minecraft {version}"),
        })?;
    let file = chosen.primary_file().ok_or("this version has no file")?;
    let hash = file.hashes.sha512.as_deref();
    let hash = hash.ok_or("this file has no SHA-512 to check it with")?;
    say(format!("downloading {}", clean(&file.filename)));
    let dir = tempfile::tempdir().map_err(error)?;
    let archive = dir.path().join("pack.mrpack");
    download_to_sha512(&file.url, &archive, hash)
        .await
        .map_err(error)?;
    let progress = replies.clone();
    let made = instances
        .import_mrpack(&archive, None, move |done, total| {
            let _ = progress.send(Reply::Progress(format!("downloading {done}/{total} files")));
        })
        .await
        .map_err(error)?;
    Ok(format!(
        "installed {} as {}; p starts it",
        clean(&chosen.name),
        made.instance.name
    ))
}
