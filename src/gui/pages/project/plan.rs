//! What an install would do, and doing it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rmlib::extra::curseforge::{self as cf, BlockedFile};
use rmlib::extra::instances::Instances;
use rmlib::extra::instances::{UpgradeEvent, UpgradePlan};
use rmlib::extra::modrinth::{
    InstallParams, ModrinthError, Version, VersionType, install, project, version,
};
use rmlib::extra::server::Servers;

use crate::gui::pages::target::{Fit, Target};
use crate::gui::route::Destination;
use crate::gui::strings::catalog as words;
use crate::gui::tasks::Progress;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

#[derive(Clone, Debug)]
pub struct PlanFile {
    pub version: String,
    pub name: String,
    pub exists: bool,
}

#[derive(Debug)]
pub struct Chosen {
    pub files: Vec<(cf::Project, cf::ProjectFile)>,
    pub downloads: Option<PathBuf>,
}

impl Chosen {
    pub fn new(
        files: Vec<(&cf::Project, &cf::ProjectFile)>,
        downloads: Option<PathBuf>,
    ) -> Arc<Self> {
        let files = files.into_iter().map(|(p, f)| (p.clone(), f.clone()));
        let files = files.collect();
        Arc::new(Self { files, downloads })
    }
}

#[derive(Clone, Debug)]
pub enum Plan {
    /// Mods or plugins of an instance or server, planned by `rmlib`.
    Mods {
        plan: Arc<UpgradePlan>,
        server: Option<String>,
    },
    /// Files put into a folder as they are.
    Files {
        files: Vec<PlanFile>,
        dir: PathBuf,
        /// The server whose world takes the data pack.
        server: Option<String>,
        skipped: Vec<String>,
        /// The file of the installed version that the first one takes the place of.
        old: Option<PathBuf>,
        blocked: Vec<BlockedFile>,
        /// Absent if they are of Modrinth.
        chosen: Option<Arc<Chosen>>,
    },
    /// A modpack as a new instance.
    Pack {
        version: String,
        name: String,
        blocked: Vec<BlockedFile>,
        chosen: Option<Arc<Chosen>>,
    },
}

impl Plan {
    pub fn blocked(&self) -> &[BlockedFile] {
        match self {
            Self::Mods { plan, .. } => &plan.blocked,
            Self::Files { blocked, .. } | Self::Pack { blocked, .. } => blocked,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Request {
    pub kind: String,
    pub project: String,
    pub title: String,
    pub target: Option<Target>,
    pub versions: Arc<Vec<Version>>,
    /// Instead of the newest that fits.
    pub version: Option<String>,
    /// Optional dependencies, by project.
    pub extras: Vec<String>,
    pub world: Option<String>,
    /// Where the archive of a world is downloaded to.
    pub folder: String,
    /// The file of this project that is in the target.
    pub have: Option<PathBuf>,
    /// Searched for files that are only for a browser.
    pub downloads: Option<PathBuf>,
}

pub fn fits(version: &Version, fit: &Fit) -> bool {
    let game = fit.game.as_ref();
    let loader = |l: &String| version.loaders.contains(l);
    game.is_none_or(|g| version.game_versions.contains(g))
        && (fit.loaders.is_empty() || fit.loaders.iter().any(loader))
}

/// The newest release that fits, or the newest of all that do.
pub fn newest<'a>(versions: &'a [Version], fit: &Fit) -> Option<&'a Version> {
    let mut all = versions.iter().filter(|v| fits(v, fit));
    let release = all.clone().find(|v| v.version_type == "release");
    release.or_else(|| all.next())
}

pub fn file_of(chosen: &Version, dir: &Path) -> Outcome<PlanFile> {
    let file = chosen.primary_file().ok_or(words::no_file())?;
    Ok(PlanFile {
        version: chosen.id.clone(),
        name: sanitize(&file.filename),
        exists: dir.join(&file.filename).symlink_metadata().is_ok(),
    })
}

/// The worlds of a game directory.
pub fn worlds(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir.join("saves")).into_iter().flatten();
    let mut all: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    all.sort();
    all
}

pub fn folder(kind: &str, game: &Path, world: Option<&String>, saves: &str) -> Outcome<PathBuf> {
    Ok(match kind {
        "mod" => game.join("mods"),
        "resourcepack" => game.join("resourcepacks"),
        "shader" => game.join("shaderpacks"),
        "world" => musutils::fs::expand(saves.trim()),
        "datapack" => {
            let world = world.cloned();
            let world = world.or_else(|| worlds(game).into_iter().next());
            let world = world.ok_or(words::no_world())?;
            game.join("saves").join(world).join("datapacks")
        }
        other => return Err(words::cannot_go(other)),
    })
}

/// The installed file, if `new` does not overwrite it.
pub fn replaced(have: Option<PathBuf>, dir: &Path, new: Option<&str>) -> Option<PathBuf> {
    // Another name in the same folder would leave both
    have.filter(|old| {
        let name = old.file_name().map(|n| n.to_string_lossy());
        let name = name.as_deref().map(|n| n.trim_end_matches(".disabled"));
        old.parent() == Some(dir) && name != new
    })
}

/// Changes nothing.
pub async fn make(
    instances: impl FnOnce() -> Outcome<Instances>,
    request: Request,
) -> Outcome<Plan> {
    let fit = request
        .target
        .as_ref()
        .map_or_else(Fit::default, |t| t.fit(&request.kind));
    let chosen = match &request.version {
        Some(id) => request.versions.iter().find(|v| v.id == *id),
        None => newest(&request.versions, &fit),
    };
    let chosen = chosen.ok_or(words::no_file())?;
    if request.kind == "modpack" {
        return Ok(Plan::Pack {
            version: chosen.id.clone(),
            name: clean(&format!("{} {}", request.title, chosen.version_number)),
            blocked: Vec::new(),
            chosen: None,
        });
    }
    let target = request.target.ok_or(words::no_target())?;
    let code = matches!(request.kind.as_str(), "mod" | "plugin");
    let channel = match chosen.version_type.as_str() {
        "beta" => VersionType::Beta,
        "alpha" => VersionType::Alpha,
        _ => VersionType::Release,
    };
    let mut wanted = vec![request.project.clone()];
    wanted.extend(request.extras.clone());
    match &target.to {
        Destination::Instance(name) if request.kind == "mod" => {
            let instances = instances()?;
            let plan = match &request.version {
                Some(id) => {
                    instances
                        .plan_mod_version_install(name, &request.project, id)
                        .await
                }
                None => instances.plan_mods_install(name, &wanted, channel).await,
            };
            Ok(Plan::Mods {
                plan: Arc::new(plan.map_err(error)?),
                server: None,
            })
        }
        Destination::Server(name) if code => {
            let servers = Servers::load().map_err(error)?;
            let plan = match &request.version {
                Some(id) => {
                    servers
                        .plan_content_version_install(name, &request.project, id)
                        .await
                }
                None => servers.plan_content_install(name, &wanted, channel).await,
            };
            Ok(Plan::Mods {
                plan: Arc::new(plan.map_err(error)?),
                server: Some(name.clone()),
            })
        }
        to => {
            let server = match to {
                Destination::Server(name) => Some(name.clone()),
                _ => None,
            };
            let dir = match request.kind.as_str() {
                "datapack" if server.is_some() => {
                    let servers = Servers::load().map_err(error)?;
                    let name = server.as_deref().unwrap_or_default();
                    let server = servers.get(name).map_err(error)?;
                    server.datapacks_dir().map_err(error)?
                }
                kind => folder(kind, &target.dir, request.world.as_ref(), &request.folder)?,
            };
            if !dir.is_absolute() {
                return Err(crate::gui::strings::folder_relative().into());
            }
            let mut files = vec![file_of(chosen, &dir)?];
            let new = chosen.primary_file().map(|f| f.filename.as_str());
            let old = replaced(request.have, &dir, new);
            let mut skipped = Vec::new();
            if code {
                // Required dependencies of a folder, which `rmlib` does not plan
                let required = chosen
                    .dependencies
                    .iter()
                    .filter(|d| d.dependency_type == "required")
                    .filter_map(|d| d.project_id.clone());
                let more: Vec<String> = required.chain(request.extras.clone()).collect();
                for project in more {
                    let found = version::get_project_versions(&project, &Default::default())
                        .await
                        .map_err(error)?;
                    match newest(&found, &fit) {
                        Some(v) => files.push(file_of(v, &dir)?),
                        None => skipped.push(sanitize(&project)),
                    }
                }
            }
            Ok(Plan::Files {
                files,
                dir,
                server,
                skipped,
                old,
                blocked: Vec::new(),
                chosen: None,
            })
        }
    }
}

/// Out of the way, as `rmlib` does with a mod: `name.removed`. Nothing is lost.
pub fn set_aside(file: &Path) -> Outcome<()> {
    let mut aside = file.as_os_str().to_owned();
    aside.push(".removed");
    std::fs::rename(file, aside).map_err(error)
}

fn gone(id: &str) -> String {
    error(ModrinthError::NotFound(id.to_string()))
}

/// Does it. `replace` allows to overwrite files, `allow` to go on with problems.
/// Names a new instance and how many files it waits for.
pub async fn apply(
    instances: impl FnOnce() -> Outcome<Instances>,
    plan: Plan,
    replace: bool,
    allow: bool,
    progress: &Progress,
) -> Outcome<Option<(String, usize)>> {
    let told = progress.clone();
    let report = move |event: UpgradeEvent| match event {
        UpgradeEvent::Downloading { file, .. } => told.stage(clean(&file)),
        UpgradeEvent::Installing(file) => {
            // Files change from here on
            told.whole(true);
            told.stage(clean(&file));
        }
        _ => {}
    };
    match plan {
        Plan::Mods { plan, server: None } => {
            let done = instances()?.apply_upgrade(&plan, allow, report).await;
            done.map_err(error)?;
        }
        Plan::Mods { plan, .. } => {
            let servers = Servers::load().map_err(error)?;
            let done = servers.apply_content(&plan, allow, report).await;
            done.map_err(error)?;
        }
        Plan::Files {
            dir,
            old,
            chosen: Some(chosen),
            ..
        } => {
            super::curseforge::apply_files(&chosen, &dir, replace, progress).await?;
            if let Some(old) = old {
                set_aside(&old)?;
            }
        }
        Plan::Files {
            files,
            dir,
            server,
            old,
            ..
        } => {
            let aside = tempfile::tempdir().map_err(error)?;
            let ids: Vec<String> = files.iter().map(|file| file.version.clone()).collect();
            let versions = version::get_versions(&ids).await.map_err(error)?;
            let ids: Vec<String> = versions.iter().map(|v| v.project_id.clone()).collect();
            let projects = project::get_projects(&ids).await.map_err(error)?;
            for file in files {
                let version = versions.iter().find(|v| v.id == file.version);
                let version = version.ok_or_else(|| gone(&file.version))?;
                let project = projects.iter().find(|p| p.id == version.project_id);
                let project = project.ok_or_else(|| gone(&version.project_id))?;
                progress.stage(file.name.clone());
                let params = InstallParams {
                    // A server takes a data pack through its own checks
                    install_dir: Some(match server {
                        Some(_) => aside.path().to_path_buf(),
                        None => dir.clone(),
                    }),
                    overwrite: replace,
                    ..InstallParams::default()
                };
                let done = install::install_known(project, version, &params)
                    .await
                    .map_err(error)?;
                if let Some(name) = &server {
                    let servers = Servers::load().map_err(error)?;
                    let server = servers.get(name).map_err(error)?;
                    for one in done.installed {
                        server.add_datapack(&one.path).map_err(error)?;
                    }
                }
            }
            if let Some(old) = old {
                set_aside(&old)?;
            }
        }
        Plan::Pack {
            chosen: Some(chosen),
            ..
        } => {
            let made = super::curseforge::apply_pack(instances()?, &chosen, progress).await?;
            return Ok(Some(made));
        }
        Plan::Pack { version, .. } => {
            let told = progress.clone();
            let say = move |text| told.stage(text);
            let instances = instances()?;
            let made = crate::shared::modrinth::install_pack(instances, &version, say).await?;
            return Ok(Some((made.1, 0)));
        }
    }
    Ok(None)
}
