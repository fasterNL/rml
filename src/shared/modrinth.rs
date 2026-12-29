//! What the two interfaces know about Modrinth.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use rmlib::extra::instances::Instances;
use rmlib::extra::modrinth::{
    ProjectType, Version, VersionDependency, download_to_sha512, hash, prefer_loader, version,
    version::versions_from_hashes,
};

use super::text::clean;
use super::{Outcome, error};

pub fn project_type(kind: &str) -> Option<ProjectType> {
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

/// The projects of the files in these folders of a game directory.
pub async fn present(dir: &Path, folders: &[&str]) -> Vec<String> {
    let found = installed(dir, folders).await;
    found.into_iter().map(|one| one.project).collect()
}

/// A file of a game directory that Modrinth knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub project: String,
    pub version: String,
    pub number: String,
    /// When that version was published.
    pub date: String,
    pub path: PathBuf,
}

/// The folders of `patterns` under `dir`; `*` stands for every folder.
fn folders_of(dir: &Path, pattern: &str) -> Vec<PathBuf> {
    pattern
        .split('/')
        .fold(vec![dir.to_path_buf()], |dirs, part| match part {
            "*" => dirs
                .iter()
                .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect(),
            _ => dirs.iter().map(|d| d.join(part)).collect(),
        })
}

pub(super) type Known<T> = LazyLock<Mutex<HashMap<PathBuf, (u64, SystemTime, T)>>>;

/// The hash of a file, computed again only when its size or time has changed.
pub(super) fn hash_of<T: Clone>(
    all: &Known<T>,
    path: &Path,
    compute: impl Fn(&Path) -> Option<T>,
) -> Option<T> {
    let known = || all.lock().unwrap_or_else(PoisonError::into_inner);
    let metadata = std::fs::metadata(path).ok()?;
    let (len, time) = (metadata.len(), metadata.modified().ok());
    if let Some((l, t, hash)) = known().get(path)
        && (*l, Some(*t)) == (len, time)
    {
        return Some(hash.clone());
    }
    let hash = compute(path)?;
    if let Some(time) = time {
        known().insert(path.to_path_buf(), (len, time, hash.clone()));
    }
    Some(hash)
}

pub(super) fn files_in(dir: &Path, folders: &[String]) -> impl Iterator<Item = (String, PathBuf)> {
    let dirs = folders.iter().flat_map(move |f| folders_of(dir, f));
    let entries = dirs.flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten());
    let is_file = |name: &str| {
        let name = name.strip_suffix(".disabled").unwrap_or(name);
        name.ends_with(".jar") || name.ends_with(".zip")
    };
    static KNOWN: Known<String> = LazyLock::new(Mutex::default);
    let sha1_of = |path: &Path| hash_of(&KNOWN, path, |p| hash::sha1_file(p).ok());
    entries
        .filter(move |e| is_file(&e.file_name().to_string_lossy()))
        .filter_map(move |e| Some((sha1_of(&e.path())?, e.path())))
}

/// What is in these folders, known by the hashes of the files. A folder may be
/// given as `saves/*/datapacks`.
pub async fn installed(dir: &Path, folders: &[&str]) -> Vec<Installed> {
    let dir = dir.to_path_buf();
    let folders: Vec<String> = folders.iter().map(|f| f.to_string()).collect();
    let files = tokio::task::spawn_blocking(move || {
        files_in(&dir, &folders).collect::<HashMap<String, PathBuf>>()
    });
    let files = files.await.unwrap_or_default();
    let hashes: Vec<&str> = files.keys().map(String::as_str).collect();
    let mut found = Vec::new();
    for batch in hashes.chunks(500) {
        // Only a mark: without it the plan still says what is there
        if let Ok(known) = versions_from_hashes(batch).await {
            found.extend(known.into_iter().filter_map(|(hash, v)| {
                Some(Installed {
                    path: files.get(&hash)?.clone(),
                    project: v.project_id,
                    version: v.id,
                    number: v.version_number,
                    date: v.date_published,
                })
            }));
        }
    }
    found
}

/// The dependencies with their projects: some name only a version.
pub async fn with_projects(
    dependencies: Vec<VersionDependency>,
) -> Vec<(Option<String>, VersionDependency)> {
    let unnamed = dependencies.iter().filter(|d| d.project_id.is_none());
    let unnamed: Vec<String> = unnamed.filter_map(|d| d.version_id.clone()).collect();
    let versions = version::get_versions(&unnamed).await.unwrap_or_default();
    let named = dependencies.into_iter().map(|dependency| {
        let version = versions
            .iter()
            .find(|v| Some(&v.id) == dependency.version_id.as_ref());
        let project = dependency.project_id.clone();
        let project = project.or_else(|| version.map(|v| v.project_id.clone()));
        (project, dependency)
    });
    named.collect()
}

/// A version of a modpack as a new instance: the name of the pack and of the instance.
pub async fn install_pack(
    instances: Instances,
    version_id: &str,
    say: impl Fn(String) + Clone + Send + Sync + 'static,
) -> Outcome<(String, String)> {
    let chosen = version::get_version(version_id).await.map_err(error)?;
    let file = chosen.primary_file().ok_or("this version has no file")?;
    let hash = file.hashes.sha512.as_deref();
    let hash = hash.ok_or("this file has no SHA-512 to check it with")?;
    say(format!("downloading {}", clean(&file.filename)));
    let dir = tempfile::tempdir().map_err(error)?;
    let archive = dir.path().join("pack.mrpack");
    download_to_sha512(&file.url, &archive, hash)
        .await
        .map_err(error)?;
    let progress = say.clone();
    #[cfg(feature = "discord")]
    let discord =
        super::discord::Game::of_pack(&instances, &archive, None, Some(&chosen.project_id));
    let made = instances
        .import_mrpack(&archive, None, |done, total| {
            #[cfg(feature = "discord")]
            if let Some(discord) = &discord {
                discord.progress(done, total);
            }
            progress(format!("downloading {done}/{total} files"));
        })
        .await;
    #[cfg(feature = "discord")]
    if let Some(discord) = discord {
        discord.close_later(std::time::Duration::ZERO);
    }
    let made = made.map_err(error)?;
    Ok((clean(&chosen.name), made.instance.name))
}
