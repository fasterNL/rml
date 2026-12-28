//! What the page shows, read at once in the background.

use crate::gui::widgets::icon_grid::Icons;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rmlib::extra::instances::crash::{CrashContext, inspect};
use rmlib::extra::instances::{Instance, Instances, LaunchSettings, Playtime, SnapshotInfo};
use rmlib::extra::profiles::{ProfileKind, list_profiles};

use crate::gui::pages::instance_new::Account;
use rmlib::extra::resman::mods as rm;
use rmlib::extra::resman::worlds::{BackupInfo, Worlds};

use crate::shared::content::{ContentKind, ContentRow, rows};
use crate::shared::library::{Target, TargetKind};
use crate::shared::text::{clean, clean_lines};
use crate::shared::{Outcome, error};

/// How much of the end of the log is shown.
const LOG_TAIL: u64 = 512 * 1024;

pub type Row = Arc<ContentRow>;
pub type Rows = Outcome<Vec<Row>>;

#[derive(Debug)]
pub struct World {
    pub name: String,
    /// Absent for a world of which only backups are left.
    pub path: Option<PathBuf>,
    pub size: u64,
    /// The newest first.
    pub backups: Vec<BackupInfo>,
}

#[derive(Debug)]
pub struct Data {
    pub instance: Instance,
    /// Of all instances: a new name must be another one.
    pub names: Vec<String>,
    pub playtime: Playtime,
    /// Wrapper, variables and window; an error if they cannot be read.
    pub settings: Outcome<LaunchSettings>,
    pub keep: Option<u32>,
    /// Whether a modpack left its list of files, by which it is updated.
    pub from_pack: bool,
    pub waits: usize,
    pub icon: Option<String>,
    pub icon_path: Option<PathBuf>,
    /// Those that can be chosen.
    pub icons: Icons,
    pub mods: Rows,
    pub packs: Rows,
    pub shaders: Rows,
    pub worlds: Outcome<Vec<World>>,
    pub servers: Rows,
    pub screenshots: Rows,
    /// The newest first, and whether a rollback was not finished.
    pub snapshots: Outcome<(Vec<SnapshotInfo>, bool)>,
    pub log: Vec<String>,
    /// What is known about why the last run failed.
    pub crash: Option<String>,
    /// There is a lock file of the mods.
    pub locked: bool,
    /// The saved accounts.
    pub profiles: Vec<Account>,
    /// When it was read, in seconds since 1970.
    pub now: u64,
}

impl Data {
    pub fn content(&self, kind: ContentKind) -> &Rows {
        match kind {
            ContentKind::Mods => &self.mods,
            ContentKind::Packs => &self.packs,
            ContentKind::Shaders => &self.shaders,
            ContentKind::Servers => &self.servers,
            ContentKind::Screenshots | ContentKind::Worlds => &self.screenshots,
        }
    }
}

pub fn lock_file(mods: &Path) -> PathBuf {
    mods.join("rml-mods.lock.json")
}

/// The end of the log of the last run.
fn log(game: &Path) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let path = game.join("logs").join("latest.log");
    // Never a pipe or a device: reading it could block
    let Some(metadata) = std::fs::metadata(&path).ok().filter(|m| m.is_file()) else {
        return Vec::new();
    };
    let Ok(mut file) = std::fs::File::open(&path) else {
        return Vec::new();
    };
    let start = metadata.len().saturating_sub(LOG_TAIL);
    let mut bytes = Vec::new();
    let read = file
        .seek(SeekFrom::Start(start))
        .and_then(|_| file.take(LOG_TAIL).read_to_end(&mut bytes));
    if read.is_err() {
        return Vec::new();
    }
    let mut text = &bytes[..];
    // The first line is cut off
    if start > 0
        && let Some(end) = text.iter().position(|&b| b == b'\n')
    {
        text = &text[end + 1..];
    }
    clean_lines(&String::from_utf8_lossy(text))
}

fn worlds(game: &Path) -> Outcome<Vec<World>> {
    let worlds = Worlds::at(game);
    let mut found = Vec::new();
    for world in worlds.list().map_err(error)? {
        found.push(World {
            backups: worlds.backups(&world.name).map_err(error)?,
            name: world.name,
            path: Some(world.path),
            size: world.size,
        });
    }
    // A deleted world can still be put back
    for name in worlds.backed_up_names().map_err(error)? {
        if found.iter().any(|world| world.name == name) {
            continue;
        }
        let backups = worlds.backups(&name).map_err(error)?;
        if !backups.is_empty() {
            found.push(World {
                name,
                path: None,
                size: 0,
                backups,
            });
        }
    }
    Ok(found)
}

/// What a thread has read; if it panicked, so does this one, and the page says so.
fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    thread
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// Reads everything about the instance. `own` is false in tests: nothing of the
/// user is read then.
pub fn load(instances: &Instances, name: &str, own: bool) -> Outcome<Data> {
    let instance = instances.get(name).map_err(error)?;
    let dir = instance.dir.clone();
    let target = Target {
        kind: TargetKind::Instance,
        name: name.to_string(),
        dir: dir.clone(),
        ..Target::default()
    };
    let target = &target;
    let content = move |kind| {
        let found: Outcome<Vec<ContentRow>> = rows(target, kind);
        found.map(|rows| rows.into_iter().map(Arc::new).collect::<Vec<_>>())
    };
    let snapshots = instances.snapshots(name).map_err(error).and_then(|s| {
        let mut list = s.list().map_err(error)?;
        list.sort_by_key(|s| std::cmp::Reverse(s.id));
        Ok((list, s.pending()))
    });
    let context = {
        let mut context = CrashContext::default();
        context.instance = Some(name.to_string());
        context.minecraft.clone_from(&instance.config.version_id);
        context.loader = instance.loader().map(|(l, _)| l.id().to_string());
        context.game_dir = Some(dir.clone());
        context
    };
    let crash = inspect(&dir, &context).ok().and_then(|report| {
        let found = report.analysis.findings.first();
        let found = found.filter(|_| !report.analysis.is_unknown());
        found.map(|finding| clean(&finding.summary))
    });
    let profiles = if own {
        [ProfileKind::Ms, ProfileKind::Ely]
            .into_iter()
            .flat_map(|kind| {
                let ely = kind == ProfileKind::Ely;
                let names = list_profiles(kind).unwrap_or_default().into_iter();
                names.map(move |name| Account { name, ely })
            })
            .collect()
    } else {
        Vec::new()
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    // The slow ones side by side: they read every mod and every file of the worlds
    let (mods, packs, shaders, screenshots, worlds) = std::thread::scope(|scope| {
        let read = |kind| scope.spawn(move || content(kind));
        let mods = read(ContentKind::Mods);
        let packs = read(ContentKind::Packs);
        let shaders = read(ContentKind::Shaders);
        let screenshots = read(ContentKind::Screenshots);
        let worlds = scope.spawn(|| worlds(&dir));
        (
            joined(mods),
            joined(packs),
            joined(shaders),
            joined(screenshots),
            joined(worlds),
        )
    });
    Ok(Data {
        names: instances.names().unwrap_or_default(),
        playtime: instances.playtime(name).unwrap_or_default(),
        settings: instances.launch_settings(name).map_err(error),
        keep: instances.world_backup_keep(name).unwrap_or_default(),
        from_pack: instance.dir.join("rml-pack.json").is_file(),
        waits: instances.awaited_files(name).len(),
        icon: instances.icon(name).unwrap_or_default(),
        icon_path: instances.icon_path(name).unwrap_or_default(),
        icons: Icons::read(),
        mods,
        packs,
        shaders,
        worlds,
        servers: content(ContentKind::Servers),
        screenshots,
        snapshots,
        log: log(&dir),
        crash,
        locked: lock_file(&rm::mods_dir(&dir)).is_file(),
        profiles,
        now: now.map_or(0, |d| d.as_secs()),
        instance,
    })
}
