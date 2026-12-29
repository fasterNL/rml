//! A project of CurseForge in the form of one of Modrinth, and its install.

use std::path::Path;
use std::sync::Arc;

use rmlib::extra::curseforge::{
    self as cf, BlockedFile, CurseForge, CurseForgeError, FileFilters, InstallParams, ReleaseType,
};
use rmlib::extra::instances::{Instances, PackError, download_curseforge_pack};
use rmlib::extra::modrinth::{
    GalleryItem, Project, TeamMember, UserRef, Version, VersionDependency, VersionFile,
};

use super::plan::{Chosen, Plan, Request, file_of, folder, newest, replaced};
use super::{Data, Dependency, text};
use crate::cli::html;
use crate::gui::pages::curseforge::{kind, url};
use crate::gui::pages::target::Fit;
use crate::gui::route::Destination;
use crate::gui::strings::curseforge as words;
use crate::gui::tasks::Progress;
use crate::shared::curseforge::{key, number, picture};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

/// The answers of the site: `Project` has no place for all of them.
#[derive(Debug)]
pub struct Origin {
    pub project: cf::Project,
    files: Vec<cf::ProjectFile>,
}

impl Origin {
    fn file(&self, id: &str) -> Option<&cf::ProjectFile> {
        let id: u32 = id.parse().ok()?;
        self.files.iter().find(|file| file.id == id)
    }
}

/// `1.9` before `1.21.1`.
fn versions(mut all: Vec<String>) -> Vec<String> {
    all.sort_by_key(|version| crate::shared::versions::numbers(version));
    all.dedup();
    all
}

fn version(kind: &str, file: &cf::ProjectFile) -> Version {
    let games = file.minecraft_versions();
    let mut loaders: Vec<String> = file.loaders().into_iter().map(String::from).collect();
    // Old Forge mods name no loader
    if kind == "mod" && loaders.is_empty() {
        loaders.push("forge".into());
    }
    let needed = file
        .dependencies
        .iter()
        .map(|dependency| VersionDependency {
            project_id: Some(dependency.mod_id.to_string()),
            dependency_type: dependency.as_str().into(),
            ..VersionDependency::default()
        });
    Version {
        id: file.id.to_string(),
        project_id: file.mod_id.to_string(),
        name: file.display_name.clone(),
        version_number: file.display_name.clone(),
        date_published: file.file_date.clone(),
        downloads: file.download_count,
        version_type: file.channel().as_str().into(),
        files: vec![VersionFile {
            filename: file.file_name.clone(),
            primary: true,
            size: file.file_length,
            ..VersionFile::default()
        }],
        dependencies: needed.collect(),
        game_versions: versions(games.into_iter().map(String::from).collect()),
        loaders,
        ..Version::default()
    }
}

fn project(project: &cf::Project, versions_of: &[Version]) -> Project {
    let some = |text: &String| (!text.is_empty()).then(|| text.clone());
    let games = versions_of.iter().flat_map(|v| v.game_versions.clone());
    let mut loaders: Vec<String> = Vec::new();
    for loader in versions_of.iter().flat_map(|v| &v.loaders) {
        if !loaders.contains(loader) {
            loaders.push(loader.clone());
        }
    }
    let gallery = project.screenshots.iter().filter_map(|shot| {
        Some(GalleryItem {
            url: url(picture(Some(shot)))?,
            title: some(&shot.title),
            ..GalleryItem::default()
        })
    });
    Project {
        id: project.id.to_string(),
        slug: project.slug.clone(),
        title: project.name.clone(),
        description: project.summary.clone(),
        project_type: kind(project).into(),
        downloads: project.download_count,
        followers: project.thumbs_up_count,
        icon_url: url(picture(project.logo.as_ref())),
        issues_url: some(&project.links.issues_url),
        source_url: some(&project.links.source_url),
        wiki_url: some(&project.links.wiki_url),
        game_versions: versions(games.collect()),
        loaders,
        gallery: gallery.collect(),
        updated: some(&project.date_modified),
        ..Project::default()
    }
}

fn data(origin: Origin, page: &str) -> Data {
    let kind = kind(&origin.project);
    let versions = origin.files.iter().map(|file| version(kind, file));
    let versions: Vec<Version> = versions.collect();
    let project = project(&origin.project, &versions);
    let team = origin.project.authors.iter().map(|author| TeamMember {
        user: Some(UserRef {
            username: author.name.clone(),
            ..UserRef::default()
        }),
        ..TeamMember::default()
    });
    let team = team.collect();
    let mut data = Data::new(project, versions, team);
    data.about = text::of_page(&html::text(page));
    data.origin = Some(Arc::new(origin));
    data
}

pub async fn load(id: &str) -> Outcome<Arc<Data>> {
    let (client, id) = (key::client()?, number(id)?);
    let filters = FileFilters::default();
    let (project, files, page) = tokio::join!(
        client.project(id),
        client.project_files(id, &filters),
        client.description(id),
    );
    let (project, files) = (project.map_err(error)?, files.map_err(error)?);
    // The page is whole without the description
    let page = page.unwrap_or_default();
    Ok(Arc::new(data(Origin { project, files }, &page)))
}

pub async fn dependencies(chosen: &Version, present: &[String]) -> Outcome<Vec<Dependency>> {
    let ids = chosen.dependencies.iter().filter_map(|d| {
        let id = d.project_id.as_ref()?;
        id.parse().ok()
    });
    let ids: Vec<u32> = ids.collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let projects = key::client()?.projects(&ids).await.map_err(error)?;
    let all = chosen.dependencies.iter().filter_map(|dependency| {
        let id = dependency.project_id.clone()?;
        let known = projects.iter().find(|p| p.id.to_string() == id);
        Some(Dependency {
            installed: present.contains(&id),
            kind: dependency.dependency_type.clone(),
            about: known.map_or_else(|| words::not_there().into(), |p| clean(&p.summary)),
            icon: known.and_then(|p| picture(p.logo.as_ref())),
            title: known.map_or_else(|| id.clone(), |p| clean(&p.name)),
            project: known.map(|_| id),
        })
    });
    Ok(all.collect())
}

/// The file if only a browser may download it and it is not in `downloads`.
fn missing(
    project: &cf::Project,
    file: &cf::ProjectFile,
    downloads: Option<&Path>,
) -> Outcome<Option<BlockedFile>> {
    if project.download_url(file).is_some() {
        return Ok(None);
    }
    let blocked = BlockedFile::of(project, file).map_err(error)?;
    let found = downloads.map(|dir| blocked.find_in(dir)).transpose();
    let found = found.map_err(error)?.flatten();
    Ok(found.is_none().then_some(blocked))
}

fn channel(version: &Version) -> ReleaseType {
    match version.version_type.as_str() {
        "beta" => ReleaseType::Beta,
        "alpha" => ReleaseType::Alpha,
        _ => ReleaseType::Release,
    }
}

pub async fn make(
    instances: impl FnOnce() -> Outcome<Instances>,
    request: Request,
    origin: &Origin,
) -> Outcome<Plan> {
    let fit = request.target.as_ref();
    let fit = fit.map_or_else(Fit::default, |t| t.fit(&request.kind));
    let version = match &request.version {
        Some(id) => request.versions.iter().find(|v| v.id == *id),
        None => newest(&request.versions, &fit),
    };
    let version = version.ok_or(crate::gui::strings::catalog::no_file())?;
    let file = origin.file(&version.id);
    let file = file.ok_or(crate::gui::strings::catalog::no_file())?;
    let project = &origin.project;
    let downloads = request.downloads.as_deref();
    if request.kind == "modpack" {
        return Ok(Plan::Pack {
            version: version.id.clone(),
            name: clean(&format!("{} {}", request.title, version.version_number)),
            blocked: missing(project, file, downloads)?.into_iter().collect(),
            chosen: Some(Chosen::new(vec![(project, file)], request.downloads)),
        });
    }
    let target = request.target.as_ref();
    let target = target.ok_or(crate::gui::strings::catalog::no_target())?;
    let extras: Vec<u32> = request
        .extras
        .iter()
        .filter_map(|e| e.parse().ok())
        .collect();
    if let (Destination::Instance(name), "mod") = (&target.to, request.kind.as_str()) {
        let chosen = request.version.as_ref().map(|_| file.id);
        let mut wanted = vec![(project.id, chosen)];
        wanted.extend(extras.into_iter().map(|id| (id, None)));
        let (client, least) = (key::client()?, channel(version));
        let instances = instances()?;
        let plan = instances.plan_curseforge_install(&client, name, &wanted, least, downloads);
        return Ok(Plan::Mods {
            plan: Arc::new(plan.await.map_err(error)?),
            server: None,
        });
    }
    let world = request.world.as_ref();
    let dir = folder(&request.kind, &target.dir, world, &request.folder)?;
    if !dir.is_absolute() {
        return Err(crate::gui::strings::folder_relative().into());
    }
    let mut chosen = vec![(project.clone(), file.clone())];
    let mut skipped = Vec::new();
    if request.kind == "mod" {
        let required = file.dependencies.iter().filter(|d| d.is_required());
        let mut more: Vec<u32> = required.map(|d| d.mod_id).collect();
        more.extend(extras);
        let (found, lost) = needed(&key::client()?, more, &fit, channel(version)).await?;
        chosen.extend(found);
        skipped = lost;
    }
    let (mut files, mut blocked) = (Vec::new(), Vec::new());
    let mut taken = Vec::new();
    for (project, file) in &chosen {
        match missing(project, file, downloads)? {
            Some(one) => blocked.push(one),
            None => {
                files.push(file_of(&self::version(&request.kind, file), &dir)?);
                taken.push((project, file));
            }
        }
    }
    let comes = files.first().is_some_and(|f| f.version == version.id);
    let have = request.have.filter(|_| comes);
    let old = replaced(have, &dir, Some(&file.file_name));
    let chosen = Chosen::new(taken, request.downloads);
    Ok(Plan::Files {
        files,
        dir,
        server: None,
        skipped,
        old,
        blocked,
        chosen: Some(chosen),
    })
}

type Found = Vec<(cf::Project, cf::ProjectFile)>;

async fn needed(
    client: &CurseForge,
    ids: Vec<u32>,
    fit: &Fit,
    channel: ReleaseType,
) -> Outcome<(Found, Vec<String>)> {
    if ids.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut filters = FileFilters::default();
    filters.game_version.clone_from(&fit.game);
    filters.loaders.clone_from(&fit.loaders);
    filters.channel = channel;
    let projects = client.projects(&ids).await.map_err(error)?;
    let newest = client.newest_files(&projects, &filters).await;
    let mut newest = newest.map_err(error)?;
    let (mut found, mut lost) = (Vec::new(), Vec::new());
    for id in ids {
        let project = projects.iter().find(|project| project.id == id);
        match (project, newest.remove(&id)) {
            (Some(project), Some(file)) => found.push((project.clone(), file)),
            (Some(project), None) => lost.push(sanitize(&project.name)),
            (None, _) => lost.push(id.to_string()),
        }
    }
    Ok((found, lost))
}

pub async fn apply_files(
    chosen: &Chosen,
    dir: &Path,
    replace: bool,
    progress: &Progress,
) -> Outcome<()> {
    let client = key::client()?;
    let mut params = InstallParams::default();
    params.install_dir = Some(dir.to_path_buf());
    params.overwrite = replace;
    params.downloads.clone_from(&chosen.downloads);
    for (project, file) in &chosen.files {
        progress.stage(clean(&file.file_name));
        let done = client.install_file(project, file.clone(), &params).await;
        if let Some(file) = done.map_err(error)?.blocked.first() {
            return Err(words::only_browser(&sanitize(&file.file_name)));
        }
    }
    Ok(())
}

/// The name of the new instance, and how many files it waits for.
pub async fn apply_pack(
    instances: Instances,
    chosen: &Chosen,
    progress: &Progress,
) -> Outcome<(String, usize)> {
    let Some((project, file)) = chosen.files.first() else {
        return Err(crate::gui::strings::catalog::no_file().into());
    };
    let (client, downloads) = (key::client()?, chosen.downloads.as_deref());
    let dir = tempfile::tempdir().map_err(error)?;
    progress.stage(crate::gui::strings::stage_pack());
    let archive = download_curseforge_pack(&client, project, file, dir.path(), downloads).await;
    let archive = archive.map_err(|e| match e {
        PackError::CurseForge(CurseForgeError::Blocked(file)) => {
            words::only_browser(&sanitize(&file.file_name))
        }
        e => error(e),
    })?;
    let told = progress.clone();
    let made = instances.import_curseforge(&client, &archive, None, downloads, move |done, all| {
        told.files(done, all);
    });
    let made = made.await.map_err(error)?;
    Ok((made.instance.name, made.blocked.len()))
}
