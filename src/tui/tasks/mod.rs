//! Carries out [`Effect`]s on background tasks, so the event loop never waits.

mod command;
mod content;
mod curseforge;
#[cfg(feature = "server")]
mod hosting;
mod instances;
mod modrinth;
pub mod settings;
pub use crate::shared::suggest_find as suggest;
mod versions;

#[cfg(feature = "profiles")]
use crate::shared::accounts;
use crate::shared::logs;
use std::path::PathBuf;

use rmlib::core::cancellation::CancellationToken;
use rmlib::extra::instances::Instances;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio::task::{AbortHandle, JoinHandle};

use super::app::{Effect, Outcome, Reply, Site};
use super::process::Running;
use crate::shared::library;
pub use crate::shared::library::short;
pub use crate::shared::size;
use crate::shared::{date, error};

#[cfg(test)]
pub use crate::shared::tail::read_tail;
#[cfg(test)]
pub use curseforge::versions;
pub use modrinth::is_rule;
#[cfg(test)]
pub use modrinth::{own_builds_first, plain};
#[cfg(test)]
pub use versions::remove_in;

struct Counting(CancellationToken);

impl Drop for Counting {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub struct Tasks {
    /// Instead of those of the configuration, in tests.
    fixed: Option<Instances>,
    /// Game directories given on the command line.
    directories: Vec<PathBuf>,
    replies: UnboundedSender<Reply>,
    fetch: Option<AbortHandle>,
    search: Option<AbortHandle>,
    suggest: Option<AbortHandle>,
    job: Option<JoinHandle<()>>,
    /// Tells the running command to end.
    stop: Option<watch::Sender<bool>>,
    /// Ends the counting of sizes; also when this is dropped, or leaving would
    /// wait for it.
    sizes: Option<Counting>,
    #[cfg(unix)]
    interactive: Option<command::Interactive>,
}

impl Tasks {
    pub fn new(directories: Vec<PathBuf>, replies: UnboundedSender<Reply>) -> Self {
        Self {
            fixed: None,
            directories,
            replies,
            fetch: None,
            search: None,
            suggest: None,
            job: None,
            stop: None,
            sizes: None,
            #[cfg(unix)]
            interactive: None,
        }
    }

    /// Works on these instances and nothing else.
    #[cfg(test)]
    pub fn at(instances: Instances, replies: UnboundedSender<Reply>) -> Self {
        Self {
            fixed: Some(instances),
            ..Self::new(Vec::new(), replies)
        }
    }

    /// The change still being made, to wait for before leaving.
    pub fn running_job(&mut self) -> Option<JoinHandle<()>> {
        self.job.take().filter(|job| !job.is_finished())
    }

    /// Whether the job is a program in a terminal: it is ended, not waited for.
    pub fn in_terminal(&self) -> bool {
        #[cfg(unix)]
        let open = self.interactive.is_some();
        #[cfg(not(unix))]
        let open = false;
        open && self.job.as_ref().is_some_and(|job| !job.is_finished())
    }

    /// Ends the command that runs in the background, if one does.
    pub fn stop_command(&mut self) -> bool {
        self.stop.take().is_some_and(|stop| stop.send(true).is_ok())
    }

    /// The instances as configured now: the settings can move them.
    fn instances(&self) -> impl FnOnce() -> Outcome<Instances> + Send + 'static {
        let fixed = self.fixed.clone();
        move || match fixed {
            Some(instances) => Ok(instances),
            None => Instances::load().map_err(error),
        }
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

    /// A change of files.
    fn job(&mut self, work: impl FnOnce() -> Outcome<String> + Send + 'static) {
        let running = Running::start();
        let work = tokio::task::spawn_blocking(move || {
            let _running = running;
            Reply::JobDone(work())
        });
        self.job = Some(self.send(work, |e| Reply::JobDone(Err(e))));
    }

    /// A change of instances.
    fn instance_job(&mut self, work: impl FnOnce(&Instances) -> Outcome<String> + Send + 'static) {
        let instances = self.instances();
        self.job(move || work(&instances()?));
    }

    /// Reads something and answers with `wrap`.
    fn read<T: Send + 'static>(
        &self,
        wrap: impl Fn(Outcome<T>) -> Reply + Send + Sync + Clone + 'static,
        work: impl FnOnce() -> Outcome<T> + Send + 'static,
    ) {
        let failed = wrap.clone();
        let work = tokio::task::spawn_blocking(move || wrap(work()));
        self.send(work, move |e| failed(Err(e)));
    }

    /// Fetches something for an overlay; `Esc` drops it.
    fn fetch<T: Send + 'static>(
        &mut self,
        wrap: impl Fn(Outcome<T>) -> Reply + Send + Sync + Clone + 'static,
        work: impl Future<Output = Outcome<T>> + Send + 'static,
    ) {
        self.fetch = Some(self.online(wrap, work));
    }

    fn online<T: Send + 'static>(
        &self,
        wrap: impl Fn(Outcome<T>) -> Reply + Send + Sync + Clone + 'static,
        work: impl Future<Output = Outcome<T>> + Send + 'static,
    ) -> AbortHandle {
        let failed = wrap.clone();
        let work = tokio::spawn(async move {
            let done = work.await;
            wrap(done)
        });
        let handle = work.abort_handle();
        self.send(work, move |e| failed(Err(e)));
        handle
    }

    pub fn run(&mut self, effect: Effect) {
        match effect {
            #[cfg(feature = "server")]
            Effect::Host(effect) => self.host(effect),
            // Done by the event loop
            Effect::Quit | Effect::Redraw | Effect::FlushInput | Effect::Terminal(..) => {}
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
            Effect::Exec(invocation) => {
                #[cfg(unix)]
                {
                    self.interactive = None;
                }
                self.exec(invocation)
            }
            #[cfg(unix)]
            Effect::Type(bytes) => {
                if let Some(open) = &self.interactive {
                    open.send(bytes);
                }
            }
            #[cfg(unix)]
            Effect::Resize(size) => {
                if let Some(open) = &self.interactive {
                    open.resize(size);
                }
            }
            #[cfg(not(unix))]
            Effect::Type(_) | Effect::Resize(_) => {}
            Effect::StopExec => {
                self.stop_command();
            }
            Effect::LoadLibrary(n) => {
                let (instances, directories) = (self.instances(), self.directories.clone());
                let only = self.fixed.is_some();
                self.read(
                    move |r| Reply::Library(n, r),
                    move || library::rows(&instances()?, directories, only),
                );
            }
            Effect::AddDirectory(dir) => self.job(move || library::add(&dir)),
            Effect::ForgetDirectory(dir) => {
                self.directories.retain(|d| *d != dir);
                self.job(move || library::forget(&dir));
            }
            Effect::MakeDirectory(dir) => self.job(move || {
                std::fs::create_dir_all(&dir).map_err(error)?;
                Ok(format!("created {}", dir.display()))
            }),
            Effect::LoadContent(n, target, kind) => self.read(
                move |r| Reply::Content(n, r),
                move || content::rows(&target, kind),
            ),
            Effect::Toggle(kind, path) => self.job(move || content::toggle(kind, &path)),
            Effect::Remove(path) => self.job(move || content::remove(&path)),
            #[cfg(feature = "resman-screenshots")]
            Effect::OpenPicture(path) => self.read(Reply::Opened, move || content::open(&path)),
            #[cfg(feature = "resman-screenshots")]
            Effect::DeleteScreenshot(dir, name) => self.job(move || content::delete(&dir, &name)),
            #[cfg(feature = "resman-servers")]
            Effect::RemoveServer(dir, server) => {
                self.job(move || content::remove_server(&dir, &server))
            }
            #[cfg(not(feature = "resman-servers"))]
            Effect::RemoveServer(..) => {}
            #[cfg(not(feature = "resman-screenshots"))]
            Effect::OpenPicture(..) | Effect::DeleteScreenshot(..) => {}
            #[cfg(feature = "resman-worlds")]
            Effect::BackupWorld(dir, world) => {
                let replies = self.replies.clone();
                self.job(move || content::backup(&dir, &world, replies))
            }
            #[cfg(feature = "resman-worlds")]
            Effect::LoadBackups(n, dir, world) => self.read(
                move |r| Reply::Backups(n, r),
                move || content::backups(dir, world),
            ),
            #[cfg(feature = "resman-worlds")]
            Effect::RestoreWorld { dir, world, backup } => {
                let replies = self.replies.clone();
                self.job(move || content::restore(&dir, &world, backup, replies))
            }
            #[cfg(not(feature = "resman-worlds"))]
            Effect::BackupWorld(..) | Effect::LoadBackups(..) | Effect::RestoreWorld { .. } => {}
            Effect::Suggest(n, ask) => {
                if let Some(before) = self.suggest.take() {
                    before.abort();
                }
                let work = async move { Ok(suggest::find(*ask).await) };
                let reply = move |found: Outcome<_>| Reply::Suggested(n, found.unwrap_or_default());
                self.suggest = Some(self.online(reply, work));
            }
            Effect::Clone(source, name) => self.instance_job(move |i| {
                i.clone_instance(&source, &name).map_err(error)?;
                Ok(format!("copied {source} to {name}"))
            }),
            Effect::Delete(name) => self.instance_job(move |i| {
                i.delete(&name).map_err(error)?;
                Ok(format!("deleted {name}"))
            }),
            Effect::Snapshot(name, message) => {
                self.instance_job(move |i| instances::snapshot(i, &name, &message))
            }
            Effect::LoadSnapshots(n, name) => {
                let instances = self.instances();
                self.read(
                    move |r| Reply::Snapshots(n, r),
                    move || instances::snapshot_rows(&instances()?, &name),
                );
            }
            Effect::Recover(name) => self.instance_job(move |i| instances::recover(i, &name)),
            Effect::PlanRollback(n, name, id) => {
                let instances = self.instances();
                self.read(
                    move |r| Reply::RollbackPlan(n, r),
                    move || instances::rollback_plan(&instances()?, name.clone(), id),
                );
            }
            Effect::Rollback(name, id) => {
                self.instance_job(move |i| instances::rollback(i, &name, id))
            }
            Effect::PlanUpgrade(n, name, kind) => {
                let instances = self.instances();
                self.fetch(move |r| Reply::Plan(n, r), async move {
                    instances::plan_upgrade(instances()?, &name, kind, None).await
                });
            }
            Effect::PlanCurseforge(n, request) => {
                let instances = self.instances();
                self.fetch(move |r| Reply::Plan(n, r), async move {
                    curseforge::plan(instances()?, *request).await
                });
            }
            Effect::Releases(n, hit, game, loader) => {
                self.fetch(move |r| Reply::Releases(n, r), async move {
                    let rows = match hit.site {
                        Site::Modrinth => modrinth::releases(&hit.id, &game, &loader).await?,
                        Site::CurseForge => curseforge::releases(&hit.id, &game, &loader).await?,
                    };
                    Ok((hit, rows))
                });
            }
            Effect::Dependencies(n, request) => {
                self.fetch(move |r| Reply::Dependencies(n, r), async move {
                    match request.project.site {
                        Site::Modrinth => modrinth::dependencies(&request).await,
                        Site::CurseForge => curseforge::dependencies(&request).await,
                    }
                });
            }
            Effect::PlanInstalls(n, name, projects) => {
                let instances = self.instances();
                self.fetch(move |r| Reply::Plan(n, r), async move {
                    instances::plan_installs(instances()?, &name, &projects).await
                });
            }
            Effect::PlanInstall(n, name, project, version) => {
                let instances = self.instances();
                self.fetch(move |r| Reply::Plan(n, r), async move {
                    instances::plan_install(instances()?, &name, &project, &version).await
                });
            }
            Effect::Apply(None) => {}
            Effect::Apply(Some(plan)) => {
                let (instances, replies) = (self.instances(), self.replies.clone());
                self.long_job(async move { instances::apply(instances()?, &plan, replies).await });
            }
            Effect::InstallPack(version) => {
                let (instances, replies) = (self.instances(), self.replies.clone());
                self.long_job(async move {
                    modrinth::install_pack(instances()?, &version, replies).await
                });
            }
            Effect::Search(n, request) => {
                if let Some(old) = self.search.take() {
                    old.abort();
                }
                let work = async move {
                    match request.site {
                        Site::Modrinth => modrinth::find(&request).await,
                        Site::CurseForge => curseforge::find(&request).await,
                    }
                };
                self.search = Some(self.online(move |r| Reply::Search(n, r), work));
            }
            Effect::Project(n, id) => self
                .fetch(move |r| Reply::Project(n, r.map(Box::new)), async move {
                    modrinth::details(&id).await
                }),
            Effect::CurseforgeProject(n, id) => self
                .fetch(move |r| Reply::Project(n, r.map(Box::new)), async move {
                    curseforge::details(&id).await
                }),
            Effect::LoadVersions(n, offline) => {
                self.online(
                    move |r| Reply::Versions(n, r),
                    versions::game_versions(offline),
                );
            }
            Effect::LoadLoaders(n, loader, version, offline) => {
                self.online(move |r| Reply::Loaders(n, r), async move {
                    versions::loader_versions(loader, &version, offline).await
                });
            }
            Effect::LoadJava(n) => self.read(move |r| Reply::Java(n, r), versions::java),
            Effect::RemoveVersion(id) => self.job(move || versions::remove(&id)),
            Effect::LoadJavaNeeded(id) => {
                let version = id.clone();
                self.online(move |r| Reply::JavaNeeded(id.clone(), r), async move {
                    versions::java_needed(&version).await
                });
            }
            Effect::LoadAccounts(n) => {
                self.read(move |r| Reply::Accounts(n, r), || accounts::accounts(None))
            }
            #[cfg(feature = "ely")]
            Effect::LoadSkins(n, source, page, words) => {
                use crate::cli::commands::ely::filter_of;
                let filter = rmlib::extra::ely::skins::SkinFilter {
                    page,
                    ..filter_of(&words).unwrap_or_default()
                };
                let found = accounts::skins(source, filter, None);
                self.online(move |r| Reply::Skins(n, r), found);
            }
            #[cfg(not(feature = "ely"))]
            Effect::LoadSkins(..) | Effect::LoadSite(..) => {}
            #[cfg(feature = "ely")]
            Effect::LoadSite(n, offline) => {
                self.online(move |r| Reply::Site(n, r), accounts::site(offline));
            }
            Effect::LoadSettings(n) => self.read(move |r| Reply::Settings(n, r), settings::rows),
            Effect::LoadSizes(n) => {
                let cancel = CancellationToken::new();
                self.sizes = Some(Counting(cancel.clone()));
                let replies = self.replies.clone();
                tokio::task::spawn_blocking(move || {
                    settings::sizes(&cancel, |size| {
                        let _ = replies.send(Reply::Size(n, size));
                    })
                });
            }
            Effect::CancelSizes => self.sizes = None,
            Effect::SetPath(key, value) => self.job(move || settings::set(key, value.as_deref())),
            Effect::SaveTheme(name) => self.job(move || settings::save_theme(&name)),
            Effect::SaveSwitch(key, on) => self.job(move || settings::save_switch(key, on)),
            Effect::SaveBackground(effect) => self.job(move || settings::save_background(effect)),
            #[cfg(feature = "discord")]
            Effect::LoadDiscord(n) => self.read(
                move |r| Reply::Discord(n, r),
                || {
                    let dir = musutils::fs::config::config_dir("rml");
                    Ok(Box::new(crate::shared::discord::Draft::read(&dir)))
                },
            ),
            #[cfg(feature = "discord")]
            Effect::SaveDiscord(draft) => self.job(move || {
                draft.save(&musutils::fs::config::config_dir("rml"))?;
                Ok("saved the Discord activity".into())
            }),
            Effect::LoadLog(n, dir, source, stamp) => self.read(
                move |r| Reply::Log(n, r),
                move || logs::load(&dir, source, stamp),
            ),
            Effect::Crash(n, target) => self.read(
                move |r: Outcome<Vec<String>>| Reply::Crash(n, r.unwrap_or_else(|e| vec![e])),
                move || logs::crash(&target),
            ),
        }
    }

    /// A change that also downloads.
    fn long_job(&mut self, work: impl Future<Output = Outcome<String>> + Send + 'static) {
        let running = Running::start();
        let work = tokio::spawn(async move {
            let _running = running;
            Reply::JobDone(work.await)
        });
        self.job = Some(self.send(work, |e| Reply::JobDone(Err(e))));
    }
}
