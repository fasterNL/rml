//! Carries out [`Effect`]s on background tasks, so the event loop never waits.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use rmlib::extra::instances::crash::{CrashContext, inspect};
use rmlib::extra::instances::{
    Change, Instance, Instances, Loader, SnapshotEvent, SnapshotKind, UpgradeEvent, UpgradeOptions,
    UpgradePlan,
};
use rmlib::extra::modrinth::{ProjectType, SearchOptions, VersionType, project, search};
use rmlib::extra::profiles::InstanceConfig;
use rmlib::extra::resman::mods as rm;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::{AbortHandle, JoinHandle};

use crate::cli::commands::instance::playtime::duration;

use super::app::{
    Effect, Hit, InstanceRow, LogSource, ModRow, Outcome, Page, PlanView, Reply, SnapshotRow, Stamp,
};
use super::process::Running;
use super::text::{clean, clean_lines, sanitize};

/// How much of the end of a log is shown.
const LOG_TAIL: u64 = 1024 * 1024;

pub struct Tasks {
    instances: Instances,
    replies: UnboundedSender<Reply>,
    fetch: Option<AbortHandle>,
    search: Option<AbortHandle>,
    job: Option<JoinHandle<()>>,
}

fn error(e: impl std::fmt::Display) -> String {
    clean(&e.to_string())
}

impl Tasks {
    pub fn new(instances: Instances, replies: UnboundedSender<Reply>) -> Self {
        Self {
            instances,
            replies,
            fetch: None,
            search: None,
            job: None,
        }
    }

    /// The change still being made, to wait for before leaving.
    pub fn running_job(&mut self) -> Option<JoinHandle<()>> {
        self.job.take().filter(|job| !job.is_finished())
    }

    /// Sends the answer of `work`, or `failed` if it panicked.
    fn send(
        &self,
        work: JoinHandle<Reply>,
        failed: impl FnOnce(String) -> Reply + Send + 'static,
    ) -> JoinHandle<()> {
        let replies = self.replies.clone();
        tokio::spawn(async move {
            let reply = match work.await {
                Ok(reply) => reply,
                Err(e) if e.is_cancelled() => return,
                Err(_) => failed("internal error".into()),
            };
            let _ = replies.send(reply);
        })
    }

    fn job(&mut self, work: impl FnOnce(&Instances) -> Outcome<String> + Send + 'static) {
        let instances = self.instances.clone();
        let running = Running::start();
        let work = tokio::task::spawn_blocking(move || {
            let _running = running;
            Reply::JobDone(work(&instances))
        });
        self.job = Some(self.send(work, |e| Reply::JobDone(Err(e))));
    }

    fn blocking(
        &self,
        work: impl FnOnce(&Instances) -> Reply + Send + 'static,
        failed: impl FnOnce(String) -> Reply + Send + 'static,
    ) {
        let instances = self.instances.clone();
        let work = tokio::task::spawn_blocking(move || work(&instances));
        self.send(work, failed);
    }

    pub fn run(&mut self, effect: Effect) {
        match effect {
            // Done by the event loop
            Effect::Quit | Effect::Redraw | Effect::FlushInput | Effect::Play { .. } => {}
            Effect::CancelFetch => {
                if let Some(task) = self.fetch.take() {
                    task.abort();
                }
            }
            Effect::CancelSearch => {
                if let Some(task) = self.search.take() {
                    task.abort();
                }
            }
            Effect::LoadInstances(n) => self.blocking(
                move |i| Reply::Instances(n, instance_rows(i)),
                move |e| Reply::Instances(n, Err(e)),
            ),
            Effect::LoadMods(n, name) => self.blocking(
                move |i| Reply::Mods(n, mod_rows(i, &name)),
                move |e| Reply::Mods(n, Err(e)),
            ),
            Effect::Toggle(path) => self.job(move |_| {
                let (path, enabled) = rm::toggle(&path).map_err(error)?;
                let state = if enabled { "enabled" } else { "disabled" };
                let name = file_name(&path);
                Ok(format!("{state} {}", name.trim_end_matches(".disabled")))
            }),
            Effect::Remove(path) => self.job(move |_| remove_mod(&path)),
            Effect::Create {
                name,
                version,
                loader,
                loader_version,
            } => self.job(move |instances| {
                let release = Some(loader_version)
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "latest".into());
                let config = InstanceConfig {
                    version_id: Some(version),
                    fabric: (loader == "fabric").then(|| release.clone()),
                    neoforge: (loader == "neoforge").then_some(release),
                    ..Default::default()
                };
                instances.create(&name, &config).map_err(error)?;
                Ok(format!("created {name}; p installs and starts it"))
            }),
            Effect::Clone(source, name) => self.job(move |instances| {
                instances.clone_instance(&source, &name).map_err(error)?;
                Ok(format!("copied {source} to {name}"))
            }),
            Effect::Delete(name) => self.job(move |instances| {
                instances.delete(&name).map_err(error)?;
                Ok(format!("deleted {name}"))
            }),
            Effect::Snapshot(name, message) => self.job(move |instances| {
                let message = Some(message.as_str()).filter(|m| !m.is_empty());
                let snapshot = instances
                    .snapshots(&name)
                    .and_then(|s| s.create(message, |_| {}))
                    .map_err(error)?;
                Ok(format!("snapshot {} of {name} saved", snapshot.id))
            }),
            Effect::LoadSnapshots(n, name) => self.blocking(
                move |i| Reply::Snapshots(n, snapshot_rows(i, &name)),
                move |e| Reply::Snapshots(n, Err(e)),
            ),
            Effect::Recover(name) => self.job(move |instances| {
                let restored = std::cell::Cell::new(None);
                instances
                    .snapshots(&name)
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
            }),
            Effect::PlanRollback(n, name, id) => self.blocking(
                move |i| Reply::RollbackPlan(n, rollback_plan(i, name, id)),
                move |e| Reply::RollbackPlan(n, Err(e)),
            ),
            Effect::Rollback(name, id) => self.job(move |instances| {
                let done = instances
                    .snapshots(&name)
                    .and_then(|s| s.rollback(id, |_| {}))
                    .map_err(error)?;
                Ok(match done.previous {
                    Some(before) => {
                        format!("restored snapshot {id}; the state before is snapshot {before}")
                    }
                    None => format!("{name} already matches snapshot {id}"),
                })
            }),
            Effect::PlanUpgrade(n, name) => {
                let instances = self.instances.clone();
                let work = tokio::spawn(async move {
                    let mut options = UpgradeOptions::default();
                    options.channel = VersionType::Release;
                    let plan = instances.plan_upgrade(&name, &options).await;
                    Reply::Plan(n, plan.map(|p| plan_view("Upgrade mods", p)).map_err(error))
                });
                self.fetch = Some(work.abort_handle());
                self.send(work, move |e| Reply::Plan(n, Err(e)));
            }
            Effect::PlanInstall(n, name, id) => {
                let instances = self.instances.clone();
                let work = tokio::spawn(async move {
                    let plan = instances
                        .plan_mod_install(&name, &id, VersionType::Release)
                        .await;
                    Reply::Plan(n, plan.map(|p| plan_view("Install mod", p)).map_err(error))
                });
                self.fetch = Some(work.abort_handle());
                self.send(work, move |e| Reply::Plan(n, Err(e)));
            }
            Effect::Apply(plan) => {
                let Some(plan) = plan else { return };
                let instances = self.instances.clone();
                let replies = self.replies.clone();
                let running = Running::start();
                let work = tokio::spawn(async move {
                    let _running = running;
                    let progress = replies.clone();
                    let done = instances
                        .apply_upgrade(&plan, false, move |event| {
                            let text = match event {
                                UpgradeEvent::Downloading { file, done, total } => {
                                    format!("downloading {}/{total}: {}", done + 1, clean(&file))
                                }
                                UpgradeEvent::Installing(file) => {
                                    format!("installing {}", clean(&file))
                                }
                                _ => return,
                            };
                            let _ = progress.send(Reply::Progress(text));
                        })
                        .await;
                    Reply::JobDone(done.map_err(error).map(|done| {
                        let undo = done
                            .snapshot
                            .map(|id| format!("; snapshot {id} undoes it (r)"))
                            .unwrap_or_default();
                        match done.upgraded {
                            0 => format!("mods added: {}{undo}", done.added),
                            n => format!("upgraded {n}, added {}{undo}", done.added),
                        }
                    }))
                });
                self.job = Some(self.send(work, |e| Reply::JobDone(Err(e))));
            }
            Effect::Search {
                request,
                query,
                game_version,
                loader,
            } => {
                if let Some(old) = self.search.take() {
                    old.abort();
                }
                let work = tokio::spawn(async move {
                    let options = SearchOptions {
                        query: Some(query),
                        project_type: Some(ProjectType::Mod),
                        game_versions: vec![game_version],
                        loaders: vec![loader.into()],
                        limit: Some(50),
                        ..Default::default()
                    };
                    let found = search(&options).await.map_err(error).map(|response| {
                        response
                            .hits
                            .into_iter()
                            .map(|hit| Hit {
                                id: hit.project_id,
                                title: clean(&hit.title),
                                author: clean(&hit.author),
                                description: clean(&hit.description),
                                downloads: hit.downloads,
                            })
                            .collect()
                    });
                    Reply::Search(request, found)
                });
                self.search = Some(work.abort_handle());
                self.send(work, move |e| Reply::Search(request, Err(e)));
            }
            Effect::Details(n, id) => {
                let work = tokio::spawn(async move {
                    let found = project::get_project(&id).await.map_err(error).map(|p| {
                        let mut lines = vec![
                            clean(&p.description),
                            String::new(),
                            format!("downloads: {}  followers: {}", p.downloads, p.followers),
                            format!(
                                "client: {}  server: {}",
                                clean(&p.client_side),
                                clean(&p.server_side)
                            ),
                        ];
                        if let Some(license) = &p.license {
                            lines.push(format!("license: {}", clean(&license.id)));
                        }
                        lines.push(format!("https://modrinth.com/mod/{}", clean(&p.slug)));
                        lines.push(String::new());
                        lines.extend(clean_lines(&p.body));
                        let page = Page {
                            title: clean(&p.title),
                            lines,
                            scroll: 0,
                        };
                        (p.id, page)
                    });
                    Reply::Details(n, found)
                });
                self.fetch = Some(work.abort_handle());
                self.send(work, move |e| Reply::Details(n, Err(e)));
            }
            Effect::LoadLog(n, name, source, stamp) => self.blocking(
                move |i| Reply::Log(n, load_log(i, &name, source, stamp)),
                move |e| Reply::Log(n, Err(e)),
            ),
            Effect::Crash(n, name) => self.blocking(
                move |i| Reply::Crash(n, crash_lines(i, &name)),
                move |e| Reply::Crash(n, vec![e]),
            ),
        }
    }
}

fn file_name(path: &Path) -> String {
    clean(&path.file_name().unwrap_or_default().to_string_lossy())
}

fn loader_id(instance: &Instance) -> Option<&'static str> {
    instance.loader().map(|(loader, _)| match loader {
        Loader::Fabric => "fabric",
        Loader::NeoForge => "neoforge",
    })
}

fn instance_row(instances: &Instances, instance: &Instance) -> InstanceRow {
    let config = &instance.config;
    let version = config.version_id.clone().unwrap_or_default();
    let pack = instance
        .pack
        .as_ref()
        .map(|p| clean(format!("{} {}", p.name, p.version).trim()))
        .unwrap_or_default();
    let mut details = vec![
        format!("Minecraft: {version}"),
        match instance.loader() {
            Some((loader, release)) => format!("Loader:    {loader} {release}"),
            None => "Loader:    none".into(),
        },
    ];
    if !pack.is_empty() {
        details.push(format!("Pack:      {pack}"));
    }
    let account = match (&config.username, config.profile.unwrap_or(false)) {
        (Some(name), true) => format!("saved account {name}"),
        (Some(name), false) => format!("offline, {name}"),
        (None, _) => "offline".into(),
    };
    details.push(format!("Account:   {account}"));
    for (label, value) in [
        ("Memory:    ", config.ram.clone()),
        (
            "Java:      ",
            config.java.as_ref().map(|j| j.display().to_string()),
        ),
        ("JVM args:  ", config.jvm_args.clone()),
        ("Game args: ", config.game_args.clone()),
    ] {
        if let Some(value) = value {
            details.push(format!("{label}{value}"));
        }
    }
    match instances.launch_settings(&instance.name) {
        Ok(settings) => {
            if let Some(wrapper) = &settings.wrapper {
                details.push(format!("Wrapper:   {wrapper}"));
            }
            // Names only: a value may be a secret
            if !settings.env.is_empty() {
                let names: Vec<&str> = settings.env.keys().map(String::as_str).collect();
                details.push(format!("Env:       {}", names.join(", ")));
            }
            if let Some(size) = settings.window {
                details.push(format!("Window:    {}x{}", size.width, size.height));
            }
        }
        Err(e) => details.push(e.to_string()),
    }
    match instances.playtime(&instance.name) {
        Ok(played) if played.launches > 0 => {
            details.push(format!(
                "Playtime:  {} ({} launches)",
                duration(played.total_seconds),
                played.launches
            ));
            details.push(format!(
                "Last:      {}",
                duration(played.last_session_seconds)
            ));
            if let Some(at) = played.last_played {
                details.push(format!("Played:    {} UTC", date(at)));
            }
        }
        Ok(_) => details.push("Playtime:  never played".into()),
        Err(e) => details.push(format!("Playtime:  {e}")),
    }
    details.push(format!("Folder:    {}", instance.dir.display()));
    InstanceRow {
        name: instance.name.clone(),
        version: sanitize(&version),
        loader: loader_id(instance),
        pack,
        details: details.iter().map(|line| clean(line)).collect(),
    }
}

fn instance_rows(instances: &Instances) -> Outcome<Vec<InstanceRow>> {
    let names = instances.names().map_err(error)?;
    Ok(names
        .into_iter()
        .map(|name| match instances.get(&name) {
            Ok(instance) => instance_row(instances, &instance),
            // Listed all the same, so it can be seen and deleted
            Err(e) => InstanceRow {
                version: "broken".into(),
                details: vec![error(e)],
                name,
                ..Default::default()
            },
        })
        .collect())
}

fn mod_rows(instances: &Instances, name: &str) -> Outcome<Vec<ModRow>> {
    let dir = instances.get(name).map_err(error)?.dir.join("mods");
    let mods = rm::scan_dir(&dir).map_err(error)?;
    Ok(mods
        .into_iter()
        .map(|m| ModRow {
            file: file_name(&m.path),
            name: clean(m.name.as_deref().unwrap_or("")),
            version: clean(m.version.as_deref().unwrap_or("")),
            enabled: m.enabled,
            path: m.path,
        })
        .collect())
}

/// Like `rml resman mods remove`: a copy stays as `*.removed`.
fn remove_mod(path: &Path) -> Outcome<String> {
    if path.is_symlink() || !path.is_file() {
        return Err("only a regular file can be removed here".into());
    }
    let copy = crate::cli::commands::resman::manage::backup(path)
        .map_err(|e| error(format!("cannot create backup: {e}")))?;
    std::fs::remove_file(path).map_err(error)?;
    Ok(format!("moved to {}", file_name(&copy)))
}

/// `seconds` since the epoch as `YYYY-MM-DD HH:MM` in UTC.
fn date(seconds: u64) -> String {
    crate::cli::commands::instance::snapshot::date(seconds)
}

fn snapshot_rows(instances: &Instances, name: &str) -> Outcome<(Vec<SnapshotRow>, bool)> {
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

fn rollback_plan(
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

fn plan_view(title: &str, plan: UpgradePlan) -> PlanView {
    let mut lines = vec![format!(
        "{}: Minecraft {}, {}",
        plan.instance, plan.game_version, plan.loader
    )];
    for m in &plan.upgrades {
        lines.push(format!(
            "upgrade  {} ({}) -> {} ({})",
            m.file, m.from_version, m.new_file, m.to_version
        ));
    }
    for m in &plan.added {
        let by = if m.needed_by.is_empty() {
            String::new()
        } else {
            format!(", required by {}", m.needed_by)
        };
        lines.push(format!("add      {} ({}){by}", m.file, m.version));
    }
    for m in &plan.skipped {
        lines.push(format!("kept     {}: {}", m.file, m.reason));
    }
    for problem in &plan.problems {
        lines.push(format!("problem  {problem}"));
    }
    for file in &plan.unknown {
        lines.push(format!("unknown  {file}, left alone"));
    }
    if !plan.up_to_date.is_empty() {
        lines.push(format!("{} up to date", plan.up_to_date.len()));
    }
    let empty = plan.is_empty();
    let blocked = !plan.problems.is_empty();
    if blocked {
        lines.push("Blocked by the problems above; see `rml mods upgrade`.".into());
    } else if empty {
        lines.push("Nothing to change.".into());
    }
    PlanView {
        page: Page {
            title: title.into(),
            lines: lines.iter().map(|line| clean(line)).collect(),
            scroll: 0,
        },
        empty,
        blocked,
        plan: Some(Arc::new(plan)),
    }
}

/// The last lines of a log, or `None` if it is as `known`.
fn load_log(
    instances: &Instances,
    name: &str,
    source: LogSource,
    known: Option<Stamp>,
) -> Outcome<Option<(Vec<String>, Option<Stamp>)>> {
    let dir = instances.dir(name).map_err(error)?;
    read_tail(&dir.join("logs").join(source.file()), known)
}

pub fn read_tail(
    path: &Path,
    known: Option<Stamp>,
) -> Outcome<Option<(Vec<String>, Option<Stamp>)>> {
    // Never a pipe or a device: reading it could block
    let metadata = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m,
        _ => {
            let missing = format!("no {} yet", file_name(path));
            return Ok(Some((vec![missing], None)));
        }
    };
    let stamp = metadata.modified().ok().map(|time| (metadata.len(), time));
    if stamp.is_some() && stamp == known {
        return Ok(None);
    }
    let mut file = std::fs::File::open(path).map_err(error)?;
    let start = metadata.len().saturating_sub(LOG_TAIL);
    file.seek(SeekFrom::Start(start)).map_err(error)?;
    let mut bytes = Vec::new();
    file.take(LOG_TAIL).read_to_end(&mut bytes).map_err(error)?;
    let mut text = &bytes[..];
    // The first line is cut off
    if start > 0
        && let Some(end) = text.iter().position(|&b| b == b'\n')
    {
        text = &text[end + 1..];
    }
    Ok(Some((clean_lines(&String::from_utf8_lossy(text)), stamp)))
}

fn crash_lines(instances: &Instances, name: &str) -> Vec<String> {
    let report = instances.get(name).map_err(error).and_then(|instance| {
        let mut context = CrashContext::default();
        context.instance = Some(instance.name.clone());
        context.minecraft = instance.config.version_id.clone();
        context.loader = loader_id(&instance).map(str::to_string);
        context.game_dir = Some(instance.dir.clone());
        inspect(&instance.dir, &context).map_err(error)
    });
    let report = match report {
        Ok(report) => report,
        Err(e) => return vec![e],
    };
    if report.sources.is_empty() {
        return vec!["No log or crash report: start the game first.".into()];
    }
    let mut lines: Vec<String> = report
        .sources
        .iter()
        .map(|p| format!("read: {}", p.display()))
        .collect();
    let analysis = &report.analysis;
    if analysis.is_unknown() {
        lines.push(String::new());
        lines.push("The cause is unknown (or the game did not crash).".into());
        lines.extend(analysis.exceptions.iter().map(|e| format!("  {e}")));
        if !analysis.suspected_mods.is_empty() {
            lines.push(format!(
                "mods in the stack trace (not necessarily at fault): {}",
                analysis.suspected_mods.join(", ")
            ));
        }
        if !analysis.findings.is_empty() {
            lines.push("hints that may be unrelated:".into());
        }
    }
    for finding in &analysis.findings {
        lines.push(String::new());
        lines.push(format!(
            "{} (confidence: {})",
            finding.cause.title(),
            finding.confidence.as_str()
        ));
        lines.push(format!("  {}", finding.summary));
        lines.push(format!("  evidence: {}", finding.evidence));
        if !finding.mods.is_empty() {
            lines.push(format!("  mods: {}", finding.mods.join(", ")));
        }
        lines.push(format!("  fix: {}", finding.fix));
        if let Some(command) = &finding.command {
            lines.push(format!("  run: {command}"));
        }
    }
    lines.iter().map(|line| clean(line)).collect()
}
