//! Changes of instances, and plans of changes.

use std::path::PathBuf;
use std::sync::Arc;

use rmlib::extra::instances::{
    Change, Instances, ModSource, SnapshotEvent, SnapshotKind, UpgradeError, UpgradeEvent,
    UpgradeKind, UpgradeOptions, UpgradePlan,
};
use rmlib::extra::modrinth::VersionType;
use tokio::sync::mpsc::UnboundedSender;

use super::super::app::{Outcome, Page, PlanRequest, PlanView, Planned, Reply, SnapshotRow};
use super::super::text::clean;
use super::{date, error};
use crate::cli::commands::curseforge::key;

pub fn snapshot(instances: &Instances, name: &str, message: &str) -> Outcome<String> {
    let message = Some(message).filter(|m| !m.is_empty());
    let snapshot = instances
        .snapshots(name)
        .and_then(|s| s.create(message, |_| {}))
        .map_err(error)?;
    Ok(format!("snapshot {} of {name} saved", snapshot.id))
}

pub fn recover(instances: &Instances, name: &str) -> Outcome<String> {
    let restored = std::cell::Cell::new(None);
    instances
        .snapshots(name)
        .and_then(|s| {
            s.recover(|event| {
                if let SnapshotEvent::Recovered(id) = event {
                    restored.set(Some(id));
                }
            })
        })
        .map_err(error)?;
    Ok(match restored.get() {
        Some(id) => format!("restored snapshot {id} of {name}"),
        None => format!("nothing to undo in {name}"),
    })
}

pub fn rollback(instances: &Instances, name: &str, id: u64) -> Outcome<String> {
    let done = instances
        .snapshots(name)
        .and_then(|s| s.rollback(id, |_| {}))
        .map_err(error)?;
    Ok(match done.previous {
        Some(before) => format!("restored snapshot {id}; the state before is snapshot {before}"),
        None => format!("{name} already matches snapshot {id}"),
    })
}

pub fn snapshot_rows(instances: &Instances, name: &str) -> Outcome<(Vec<SnapshotRow>, bool)> {
    let snapshots = instances.snapshots(name).map_err(error)?;
    let mut rows: Vec<SnapshotRow> = snapshots
        .list()
        .map_err(error)?
        .into_iter()
        .map(|s| {
            let kind = match s.kind {
                SnapshotKind::Manual => "manual",
                SnapshotKind::Auto => "auto",
            };
            SnapshotRow {
                id: s.id,
                label: format!(
                    "{}  {} UTC  {kind}  {} files  {}",
                    s.id,
                    date(s.created),
                    s.files,
                    clean(s.message.as_deref().unwrap_or(""))
                ),
            }
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.id));
    Ok((rows, snapshots.pending()))
}

pub fn rollback_plan(
    instances: &Instances,
    name: String,
    id: u64,
) -> Outcome<(String, u64, Vec<String>)> {
    let plan = instances
        .snapshots(&name)
        .and_then(|s| s.plan_rollback(Some(id)))
        .map_err(error)?;
    let changes = plan
        .changes
        .iter()
        .map(|change| match change {
            Change::Add(path) => format!("restore  {}", clean(path)),
            Change::Replace(path) => format!("replace  {}", clean(path)),
            Change::Remove(path) => format!("remove   {}", clean(path)),
        })
        .collect();
    Ok((name, id, changes))
}

pub async fn plan_upgrade(
    instances: Instances,
    name: &str,
    kind: UpgradeKind,
    downloads: Option<PathBuf>,
) -> Outcome<PlanView> {
    let mut options = UpgradeOptions::default();
    options.kind = kind;
    options.channel = VersionType::Release;
    options.downloads = downloads;
    // A key that cannot be sent does not stop the upgrade from Modrinth
    let bad_key = match key::find() {
        Ok(client) => {
            options.curseforge = client;
            None
        }
        Err(e) => Some(e),
    };
    let mut plan = instances
        .plan_upgrade(name, &options)
        .await
        .map_err(error)?;
    plan.curseforge_error = plan.curseforge_error.or(bad_key);
    Ok(plan_view(&format!("Upgrade {kind}"), plan))
}

pub async fn plan_installs(
    instances: Instances,
    name: &str,
    projects: &[String],
) -> Outcome<PlanView> {
    let plan = instances
        .plan_mods_install(name, projects, VersionType::Release)
        .await;
    plan.map(|p| plan_view(INSTALL, p)).map_err(error)
}

pub async fn plan_install(
    instances: Instances,
    name: &str,
    project: &str,
    version: &str,
) -> Outcome<PlanView> {
    let plan = instances
        .plan_mod_version_install(name, project, version)
        .await;
    plan.map(|p| plan_view(INSTALL, p)).map_err(error)
}

pub async fn apply(
    instances: Instances,
    plan: &UpgradePlan,
    replies: UnboundedSender<Reply>,
) -> Outcome<String> {
    let progress = replies.clone();
    let done = instances
        .apply_upgrade(plan, false, move |event| {
            let text = match event {
                UpgradeEvent::Downloading { file, done, total } => {
                    format!("downloading {}/{total}: {}", done + 1, clean(&file))
                }
                UpgradeEvent::Installing(file) => format!("installing {}", clean(&file)),
                _ => return,
            };
            let _ = progress.send(Reply::Progress(text));
        })
        .await
        .map_err(|e| match e {
            // Found in the downloaded files, so they were not in the plan
            UpgradeError::Blocked(problems) => {
                let mut plan = plan.clone();
                plan.problems = problems;
                // Without the request it could not be planned again as it was
                plan.blocked.clear();
                let title = if plan.upgrades.is_empty() {
                    INSTALL.to_string()
                } else {
                    format!("Upgrade {}", plan.kind)
                };
                let _ = replies.send(Reply::Blocked(plan_view(&title, plan)));
                "the upgrade is blocked; nothing was changed".into()
            }
            e => error(e),
        })?;
    let undo = done
        .snapshot
        .map(|id| format!("; snapshot {id} undoes it (1, r)"))
        .unwrap_or_default();
    Ok(match done.upgraded {
        0 => format!("mods added: {}{undo}", done.added),
        n => format!("upgraded {n}, added {}{undo}", done.added),
    })
}

pub(super) const INSTALL: &str = "Install mod";

pub(super) fn plan_view(title: &str, plan: UpgradePlan) -> PlanView {
    let mut lines = vec![format!("{}: {}", plan.instance, plan.target())];
    // A chosen version may be older
    let word = if title.starts_with("Install") {
        "replace"
    } else {
        "upgrade"
    };
    // Without CurseForge there is only one site
    let from = |source: ModSource| match plan.asked_curseforge {
        true => format!(" from {source}"),
        false => String::new(),
    };
    for m in &plan.upgrades {
        lines.push(format!(
            "{word}  {} ({}) -> {} ({}){}",
            m.file,
            m.from_version,
            m.new_file,
            m.to_version,
            from(m.source)
        ));
    }
    for m in &plan.added {
        let by = if m.needed_by.is_empty() {
            String::new()
        } else {
            format!(", required by {}", m.needed_by)
        };
        let from = from(m.source);
        lines.push(format!("add      {} ({}){from}{by}", m.file, m.version));
    }
    for m in &plan.skipped {
        lines.push(format!("kept     {}: {}", m.file, m.reason));
    }
    for m in &plan.other_loaders {
        lines.push(format!("left out {m}"));
    }
    for problem in &plan.problems {
        lines.push(format!("problem  {problem}"));
    }
    for file in &plan.unknown {
        lines.push(format!("unknown  {file}, left alone"));
    }
    for file in &plan.blocked {
        lines.push(format!("browser  {}: {}", file.file_name, file.page));
    }
    if let Some(e) = &plan.curseforge_error {
        lines.push(format!("no answer from CurseForge: {e}"));
    }
    if !plan.up_to_date.is_empty() {
        lines.push(format!("{} up to date", plan.up_to_date.len()));
    }
    let empty = plan.is_empty();
    let blocked = !plan.problems.is_empty();
    if blocked {
        lines.push("Blocked by the problems above; m in Content upgrades with options.".into());
    } else if empty {
        lines.push("Nothing to change.".into());
    }
    let again = (!plan.blocked.is_empty()).then(|| PlanRequest {
        instance: plan.instance.clone(),
        what: Planned::Upgrade(plan.kind),
        downloads: false,
    });
    if again.is_some() {
        lines.push("Get the files for a browser from the pages; D then finds them.".into());
    }
    PlanView {
        page: Page::new(title, lines.iter().map(|line| clean(line)).collect()),
        empty,
        blocked,
        server: false,
        again,
        plan: Some(Arc::new(plan)),
    }
}
