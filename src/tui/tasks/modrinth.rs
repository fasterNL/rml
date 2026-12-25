//! Searching Modrinth, and modpacks as new instances.

use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::{
    ProjectType, SearchIndex, SearchOptions, SideSupport, Version, VersionFilters,
    compatible_loaders, download_to_sha512, hash, prefer_loader, project, replaces, search,
    version,
};
use tokio::sync::mpsc::UnboundedSender;

use super::super::app::{
    DependencyRequest, DependencyRow, Hit, Outcome, Page, ProjectView, ReleaseRow, Reply,
    SearchRequest,
};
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
    let mut code = false;
    for line in lines {
        let trimmed = line.trim();
        code ^= trimmed.starts_with("```");
        if !code && (is_rule(trimmed) || trimmed.to_ascii_lowercase().starts_with("<hr")) {
            // Right below a text it makes that a heading
            match out.last_mut() {
                Some(above) if trimmed.starts_with('-') && is_text(above) => {
                    *above = format!("## {}", above.trim());
                }
                _ => out.push("---".into()),
            }
            continue;
        }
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

/// Whether the line is a line across the page in Markdown.
pub fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next().filter(|c| "-*_".contains(*c)) else {
        return false;
    };
    let mut more = 0;
    marks.all(|c| {
        more += 1;
        c == first
    }) && more >= 2
}

/// Plain text, not a heading, list, quote or table.
fn is_text(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !is_rule(line) && !line.starts_with(['#', '-', '*', '>', '|', '`'])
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

/// Puts the build for `loader` itself before the others of the same release.
pub fn own_builds_first(versions: &mut [Version], loader: &str) {
    for at in 0..versions.len() {
        let rest = &versions[at..];
        let own = &prefer_loader(rest, &rest[0], loader).id;
        if let Some(by) = rest.iter().position(|v| v.id == *own) {
            versions[at..=at + by].rotate_right(1);
        }
    }
}

/// The projects of the mods in a game directory.
async fn present(dir: &std::path::Path) -> Vec<String> {
    // A server made from Bukkit has the second
    let dirs = [dir.join("mods"), dir.join("plugins")];
    let hashes = tokio::task::spawn_blocking(move || {
        let entries = dirs
            .into_iter()
            .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten());
        let is_jar = |name: &str| name.ends_with(".jar") || name.ends_with(".jar.disabled");
        entries
            .filter(|e| is_jar(&e.file_name().to_string_lossy()))
            .filter_map(|e| hash::sha1_file(&e.path()).ok())
            .collect::<Vec<String>>()
    });
    let hashes = hashes.await.unwrap_or_default();
    let mut found = Vec::new();
    for batch in hashes.chunks(500) {
        let batch: Vec<&str> = batch.iter().map(String::as_str).collect();
        // Only a mark: without it the plan still says what is there
        if let Ok(known) = version::versions_from_hashes(&batch).await {
            found.extend(known.into_values().map(|v| v.project_id));
        }
    }
    found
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
        let (projects, present) = tokio::join!(project::get_projects(&ids), present(&request.dir));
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
    let say = |text: String| {
        let _ = replies.send(Reply::Progress(text));
    };
    let chosen = version::get_version(version).await.map_err(error)?;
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
