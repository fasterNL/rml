//! What the two interfaces know about CurseForge.

use std::path::Path;
use std::sync::{LazyLock, Mutex};

use rmlib::extra::curseforge::{Asset, ProjectClass, SearchSort, fingerprint_file};
use rmlib::extra::instances::{Instances, UpgradeOptions, UpgradePlan};

use super::images::Source;
use super::modrinth::{Installed, Known, files_in, hash_of};
use super::text::clean;
use super::{Outcome, error};
pub use crate::cli::commands::curseforge::key;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Site {
    #[default]
    Modrinth,
    CurseForge,
}

impl Site {
    pub fn title(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::CurseForge => "CurseForge",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Modrinth => Self::CurseForge,
            Self::CurseForge => Self::Modrinth,
        }
    }

    /// As the search commands name them.
    pub fn sorts(self) -> &'static [&'static str] {
        match self {
            Self::Modrinth => &["relevance", "downloads", "follows", "newest", "updated"],
            Self::CurseForge => &[
                "relevance",
                "popularity",
                "downloads",
                "updated",
                "newest",
                "rating",
                "name",
                "author",
            ],
        }
    }

    pub fn search_command(self) -> &'static str {
        match self {
            Self::Modrinth => "modrinth search",
            Self::CurseForge => "curseforge search",
        }
    }
}

pub fn class(kind: &str) -> Option<ProjectClass> {
    let mut classes = ProjectClass::ALL.iter().copied();
    classes.find(|class| class.as_str() == kind)
}

pub fn sort(name: &str) -> Option<SearchSort> {
    Some(match name {
        "relevance" => SearchSort::Relevance,
        "popularity" => SearchSort::Popularity,
        "downloads" => SearchSort::Downloads,
        "updated" => SearchSort::Updated,
        "newest" => SearchSort::Newest,
        "rating" => SearchSort::Rating,
        "name" => SearchSort::Name,
        "author" => SearchSort::Author,
        _ => return None,
    })
}

pub fn number(id: &str) -> Outcome<u32> {
    let no_number = |_| format!("{id:?} is not the number of a project");
    id.parse().map_err(no_number)
}

pub fn picture(asset: Option<&Asset>) -> Option<Source> {
    let asset = asset?;
    let urls = [&asset.thumbnail_url, &asset.url];
    let url = urls.into_iter().find(|url| !url.is_empty())?;
    Some(Source::Url(url.clone()))
}

pub async fn plan_upgrade(
    instances: Instances,
    name: &str,
    mut options: UpgradeOptions,
) -> Outcome<UpgradePlan> {
    // A key that cannot be sent does not stop the upgrade from Modrinth
    let bad_key = match key::find() {
        Ok(client) => {
            options.curseforge = client;
            None
        }
        Err(e) => Some(e),
    };
    let plan = instances.plan_upgrade(name, &options).await;
    let mut plan = plan.map_err(error)?;
    plan.curseforge_error = plan.curseforge_error.or(bad_key);
    Ok(plan)
}

/// As [`super::modrinth::installed`], for the files that CurseForge knows.
pub async fn installed(dir: &Path, folders: &[&str]) -> Vec<Installed> {
    let Ok(Some(client)) = key::find() else {
        return Vec::new();
    };
    let dir = dir.to_path_buf();
    let folders: Vec<String> = folders.iter().map(|f| f.to_string()).collect();
    let files = tokio::task::spawn_blocking(move || {
        static KNOWN: Known<u32> = LazyLock::new(Mutex::default);
        let print_of = |path: &Path| hash_of(&KNOWN, path, |p| fingerprint_file(p).ok());
        let files = files_in(&dir, &folders);
        let files = files.filter_map(|(sha1, path)| Some((print_of(&path)?, (sha1, path))));
        files.collect::<Vec<_>>()
    });
    let files = files.await.unwrap_or_default();
    let prints: Vec<u32> = files.iter().map(|(print, _)| *print).collect();
    if prints.is_empty() {
        return Vec::new();
    }
    let known = client.files_by_fingerprints(&prints).await;
    let known = known.unwrap_or_default();
    // Other files can have the same fingerprint
    let same = |sha1: &String| {
        let mut all = known.iter();
        all.find(|one| {
            one.file
                .sha1()
                .is_some_and(|s| s.eq_ignore_ascii_case(sha1))
        })
    };
    let found = files.into_iter().filter_map(|(_, (sha1, path))| {
        let one = same(&sha1)?;
        Some(Installed {
            project: one.id.to_string(),
            version: one.file.id.to_string(),
            number: clean(&one.file.display_name),
            date: one.file.file_date.clone(),
            path,
        })
    });
    found.collect()
}
