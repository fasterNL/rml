//! Mods, packs, shaders, worlds, servers and screenshots of a game directory.

use std::path::Path;
#[cfg(feature = "resman-worlds")]
use std::path::PathBuf;

#[cfg(feature = "resman-worlds")]
use rmlib::core::cancellation::CancellationToken;
use rmlib::extra::resman::mods as rm;
#[cfg(feature = "resman-worlds")]
use rmlib::extra::resman::worlds::WorldProgress;
#[cfg(feature = "resman-worlds")]
use tokio::sync::mpsc::UnboundedSender;

#[cfg(feature = "resman-servers")]
use super::super::app::ServerRow;
#[cfg(feature = "resman-worlds")]
use super::super::app::{BackupRow, Reply};
use super::super::app::{ContentKind, ContentRow, Outcome, Target};
use super::super::images::Source;
use super::super::text::clean;
use super::{error, file_name, size};

pub fn rows(target: &Target, kind: ContentKind) -> Outcome<Vec<ContentRow>> {
    let mut rows = match kind {
        ContentKind::Mods => mods(&target.dir)?,
        #[cfg(feature = "resman-resourcepacks")]
        ContentKind::Packs => packs(&target.dir)?,
        #[cfg(feature = "resman-shaders")]
        ContentKind::Shaders => shaders(&target.dir)?,
        #[cfg(feature = "resman-worlds")]
        ContentKind::Worlds => worlds(&target.dir)?,
        // In the order of the game's list
        #[cfg(feature = "resman-servers")]
        ContentKind::Servers => return servers(&target.dir),
        // Already newest first
        #[cfg(feature = "resman-screenshots")]
        ContentKind::Screenshots => return screenshots(&target.dir),
    };
    rows.sort_by_cached_key(|row| {
        let name = if row.name.is_empty() {
            &row.file
        } else {
            &row.name
        };
        name.to_lowercase()
    });
    Ok(rows)
}

#[cfg(all(feature = "server", feature = "resman-plugins"))]
pub(super) fn plugin_rows(dir: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::plugins;
    let found = plugins::scan_dir(dir).map_err(error)?;
    Ok(found
        .into_iter()
        .map(|p| {
            let version = clean(p.version.as_deref().unwrap_or(""));
            ContentRow {
                file: shown_name(&p.path),
                name: clean(&p.name),
                version,
                about: clean(p.description.as_deref().unwrap_or("")),
                enabled: p.enabled,
                path: p.path,
                ..ContentRow::default()
            }
        })
        .collect())
}

pub(super) fn shown_name(path: &Path) -> String {
    let name = file_name(path);
    name.strip_suffix(".disabled").unwrap_or(&name).to_string()
}

fn mods(game: &Path) -> Outcome<Vec<ContentRow>> {
    mod_rows(&rm::mods_dir(game))
}

pub(super) fn mod_rows(dir: &Path) -> Outcome<Vec<ContentRow>> {
    let mods = rm::scan_dir(dir).map_err(error)?;
    Ok(mods
        .into_iter()
        .map(|m| {
            let text = |value: &Option<String>| clean(value.as_deref().unwrap_or(""));
            let loader = m.loader.as_ref().map(|l| l.as_str().to_string());
            let needs: Vec<String> = m
                .dependencies
                .iter()
                .filter(|d| d.kind == "depends" || d.kind == "required")
                .map(|d| clean(&d.id))
                .collect();
            let mut details = vec![("File", shown_name(&m.path)), ("Size", size(m.size))];
            for (label, value) in [
                ("Id", text(&m.id)),
                ("Loader", loader.clone().unwrap_or_default()),
                (
                    "Minecraft",
                    m.minecraft.clone().unwrap_or_default().join(", "),
                ),
                ("Authors", m.authors.clone().unwrap_or_default().join(", ")),
                ("License", text(&m.license)),
                ("Needs", needs.join(", ")),
            ] {
                if !value.is_empty() {
                    details.push((label, clean(&value)));
                }
            }
            ContentRow {
                file: shown_name(&m.path),
                name: text(&m.name),
                version: text(&m.version),
                about: text(&m.description),
                enabled: m.enabled,
                badges: loader.into_iter().collect(),
                details,
                icon: m.icon.map(Source::File),
                path: m.path,
                server: None,
            }
        })
        .collect())
}

#[cfg(feature = "resman-resourcepacks")]
fn packs(game: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::resourcepacks as rp;
    let packs = rp::scan(game).map_err(error)?;
    Ok(packs
        .into_iter()
        .map(|p| {
            let format = p.pack_format.map(|f| format!("format {f}"));
            let mut details = vec![("File", shown_name(&p.path)), ("Size", size(p.size))];
            details.extend(format.clone().map(|f| ("Pack", f)));
            ContentRow {
                file: shown_name(&p.path),
                about: clean(p.description.as_deref().unwrap_or("")),
                enabled: p.enabled,
                badges: format.into_iter().collect(),
                details,
                icon: p.icon.map(Source::File),
                path: p.path,
                ..ContentRow::default()
            }
        })
        .collect())
}

#[cfg(feature = "resman-shaders")]
fn shaders(game: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::shaders;
    let found = shaders::scan(game).map_err(error)?;
    Ok(found
        .into_iter()
        .map(|s| ContentRow {
            file: shown_name(&s.path),
            about: clean(s.description.as_deref().unwrap_or("")),
            enabled: s.enabled,
            badges: vec![size(s.size)],
            details: vec![("File", shown_name(&s.path)), ("Size", size(s.size))],
            path: s.path,
            ..ContentRow::default()
        })
        .collect())
}

#[cfg(feature = "resman-worlds")]
fn worlds(game: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::worlds::Worlds;
    let worlds = Worlds::at(game);
    let mut rows: Vec<ContentRow> = worlds
        .list()
        .map_err(error)?
        .into_iter()
        .map(|w| {
            let modified = w.modified.map(crate::shared::date_of).unwrap_or_default();
            let mut badges = vec![size(w.size)];
            if w.in_use {
                badges.push("open".into());
            }
            let icon = w.path.join("icon.png");
            ContentRow {
                about: format!("{} backups, saved {modified} UTC", w.backups),
                enabled: true,
                badges,
                details: vec![
                    ("Size", size(w.size)),
                    ("Saved", format!("{modified} UTC")),
                    ("Backups", w.backups.to_string()),
                    ("In use", if w.in_use { "yes" } else { "no" }.into()),
                    ("Folder", clean(&super::library::short(&w.path))),
                ],
                icon: icon.is_file().then_some(Source::File(icon)),
                file: w.name,
                path: w.path,
                ..ContentRow::default()
            }
        })
        .collect();
    // A deleted world can still be put back
    for name in worlds.backed_up_names().map_err(error)? {
        if rows.iter().any(|row| row.file == name) {
            continue;
        }
        let count = worlds.backups(&name).map_err(error)?.len();
        if count > 0 {
            rows.push(ContentRow {
                about: format!("only {count} backups are left; Enter restores one"),
                badges: vec!["deleted".into()],
                details: vec![("Backups", count.to_string())],
                file: name,
                ..ContentRow::default()
            });
        }
    }
    Ok(rows)
}

pub fn toggle(kind: ContentKind, path: &Path) -> Outcome<String> {
    let (path, enabled) = match kind {
        ContentKind::Mods => rm::toggle(path).map_err(error)?,
        #[cfg(feature = "resman-resourcepacks")]
        ContentKind::Packs => rmlib::extra::resman::resourcepacks::toggle(path).map_err(error)?,
        #[cfg(feature = "resman-shaders")]
        ContentKind::Shaders => rmlib::extra::resman::shaders::toggle(path).map_err(error)?,
        #[cfg(feature = "resman-worlds")]
        ContentKind::Worlds => return Err("a world cannot be disabled".into()),
        #[cfg(feature = "resman-screenshots")]
        ContentKind::Screenshots => return Err("a screenshot cannot be disabled".into()),
        #[cfg(feature = "resman-servers")]
        ContentKind::Servers => return Err("a server cannot be disabled".into()),
    };
    let state = if enabled { "enabled" } else { "disabled" };
    Ok(format!("{state} {}", shown_name(&path)))
}

pub fn remove(path: &Path) -> Outcome<String> {
    // As `rml resman shaders remove`
    #[cfg(feature = "resman-shaders")]
    if path
        .parent()
        .is_some_and(|dir| dir.ends_with("shaderpacks"))
    {
        rmlib::extra::resman::shaders::remove(path).map_err(error)?;
        return Ok(format!("removed {}", shown_name(path)));
    }
    if path.is_symlink() || !path.is_file() {
        return Err("only a regular file can be removed here".into());
    }
    std::fs::remove_file(path).map_err(error)?;
    Ok(format!("removed {}", shown_name(path)))
}

#[cfg(feature = "resman-worlds")]
fn tell(what: String, replies: UnboundedSender<Reply>) -> impl Fn(WorldProgress) {
    let shown = std::cell::Cell::new(None);
    move |progress: WorldProgress| {
        let percent = Some(progress.percent());
        if shown.replace(percent) != percent {
            let text = format!("{what}: {}%", progress.percent());
            let _ = replies.send(Reply::Progress(text));
        }
    }
}

#[cfg(feature = "resman-worlds")]
pub fn backup(dir: &Path, world: &str, replies: UnboundedSender<Reply>) -> Outcome<String> {
    use rmlib::extra::resman::worlds::{BackupOptions, Worlds};
    let tell = tell(format!("backing up {}", clean(world)), replies);
    let made = Worlds::at(dir)
        .backup_with_cancel(
            world,
            &BackupOptions::default(),
            &CancellationToken::new(),
            tell,
        )
        .map_err(error)?;
    let skipped = match made.skipped.len() {
        0 => String::new(),
        n => format!("; {n} links or special files were left out"),
    };
    Ok(clean(&format!(
        "backed up {world} as {} ({}){skipped}",
        made.id,
        size(made.size)
    )))
}

#[cfg(feature = "resman-worlds")]
pub fn backups(dir: PathBuf, world: String) -> Outcome<(PathBuf, String, Vec<BackupRow>)> {
    use rmlib::extra::resman::worlds::Worlds;
    let rows = Worlds::at(&dir)
        .backups(&world)
        .map_err(error)?
        .into_iter()
        .map(|b| BackupRow {
            label: clean(&format!(
                "{}  {} UTC  {:>9}  {}",
                b.id,
                crate::shared::date_of(b.created),
                size(b.size),
                b.reason.as_str()
            )),
            id: b.id,
        })
        .collect();
    Ok((dir, world, rows))
}

#[cfg(feature = "resman-worlds")]
pub fn restore(
    dir: &Path,
    world: &str,
    backup: String,
    replies: UnboundedSender<Reply>,
) -> Outcome<String> {
    use rmlib::extra::resman::worlds::{RestoreOptions, Worlds};
    let mut options = RestoreOptions::default();
    options.backup = Some(backup);
    // It was asked for
    options.replace = true;
    let tell = tell(format!("restoring {}", clean(world)), replies);
    let done = Worlds::at(dir)
        .restore_with_cancel(world, &options, &CancellationToken::new(), tell)
        .map_err(error)?;
    let before = done
        .replaced
        .map(|b| format!("; the world before is backup {}", b.id))
        .unwrap_or_default();
    Ok(clean(&format!(
        "restored {} from {}{before}",
        done.world, done.from.id
    )))
}

#[cfg(feature = "resman-screenshots")]
fn screenshots(game: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::screenshots::Screenshots;
    let list = Screenshots::at(game).list().map_err(error)?;
    Ok(list
        .into_iter()
        .map(|shot| {
            let taken = shot
                .modified
                .map(crate::shared::date_of)
                .unwrap_or_default();
            ContentRow {
                // The real name is for the files, the clean one is shown
                name: clean(&shot.name),
                about: format!("{taken} UTC"),
                enabled: true,
                badges: vec![size(shot.size)],
                details: vec![
                    ("Size", size(shot.size)),
                    ("Taken", format!("{taken} UTC")),
                    ("File", clean(&super::library::short(&shot.path))),
                ],
                file: shot.name,
                path: shot.path,
                ..ContentRow::default()
            }
        })
        .collect())
}

#[cfg(feature = "resman-screenshots")]
pub use crate::shared::open;

#[cfg(feature = "resman-screenshots")]
pub fn delete(dir: &Path, name: &str) -> Outcome<String> {
    use rmlib::extra::resman::screenshots::Screenshots;
    Screenshots::at(dir).remove(&[name]).map_err(error)?;
    Ok(clean(&format!("deleted {name}")))
}

#[cfg(feature = "resman-servers")]
fn servers(game: &Path) -> Outcome<Vec<ContentRow>> {
    use rmlib::extra::resman::servers::Servers;
    /// The game's icons are 64 pixels a side.
    const MAX_ICON: usize = 256 * 1024;
    let servers = Servers::at(game);
    let list = servers.list().map_err(error)?;
    Ok(list
        .into_iter()
        .map(|server| {
            let address = clean(&server.address);
            let icon = server.icon_png().filter(|png| png.len() <= MAX_ICON);
            let mut details = vec![("Address", address.clone())];
            if server.hidden {
                details.push(("Hidden", "not in the game's list".into()));
            }
            ContentRow {
                path: servers.path(),
                file: address.clone(),
                name: clean(&server.name),
                about: address,
                enabled: true,
                badges: server.hidden.then(|| "hidden".into()).into_iter().collect(),
                details,
                icon: icon.map(|png| Source::Bytes(png.into())),
                server: Some(ServerRow {
                    index: server.index,
                    name: server.name,
                    address: server.address,
                }),
                ..ContentRow::default()
            }
        })
        .collect())
}

#[cfg(feature = "resman-servers")]
pub fn remove_server(dir: &Path, server: &ServerRow) -> Outcome<String> {
    use rmlib::extra::resman::servers::Servers;
    Servers::at(dir)
        .remove_at(server.index, &server.name, &server.address)
        .map_err(error)?;
    Ok(clean(&format!("removed {}", server.name)))
}
