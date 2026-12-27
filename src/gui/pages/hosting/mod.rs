//! Your own servers: the list, one server and a new one. This file has what they
//! share: reading a server and starting or stopping it.

mod content;
pub mod list;
pub mod manage;
pub mod new;
mod players;
pub mod server;
mod settings;
mod world;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use iced::widget::{container, row};
use iced::{Center, Color};
use rmlib::extra::server::{
    DEFAULT_RAM, PendingRestart, ServerContent, ServerCore, ServerError, ServerEvent, ServerState,
    Servers,
};

use super::Env;
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::strings::{self, hosting as words};
use crate::gui::tasks::{Changed, Job, Progress};
use crate::gui::theme::Ui;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::dialog::Confirm;
use crate::gui::widgets::feedback::{Kind, state};
use crate::shared::hosting::{HostAction, Reach, reach};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

/// The servers as configured now; in tests, those beside the instances.
fn servers(env: &Env) -> impl FnOnce() -> Outcome<Servers> + Send + 'static {
    let fixed = env
        .fixed
        .as_ref()
        .map(|i| i.root().with_file_name("servers"));
    move || match fixed {
        Some(root) => Ok(Servers::at(root)),
        None => Servers::load().map_err(error),
    }
}

/// Reads or asks in the background: a server may be stuck.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Outcome<T> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| Err(strings::internal_error().into()))
        .map_err(|e| clean(&e))
}

/// One server as it is now. Everything in it is safe to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// As its folder is named: safe by the rules of `rmlib`.
    pub name: String,
    pub dir: PathBuf,
    /// Why it could not be read; then nothing else is filled in.
    pub broken: Option<String>,
    pub state: ServerState,
    pub version: String,
    pub core: ServerCore,
    pub build: Option<String>,
    /// The jar of a server that runs one of the user's own.
    pub jar: Option<String>,
    /// What it loads; `None` for vanilla, and if that is not known.
    pub content: Option<ServerContent>,
    /// What was chosen for the jar of a custom server.
    pub loads: Option<ServerContent>,
    pub players: Vec<String>,
    pub max_players: String,
    pub address: String,
    pub port: u16,
    /// Addresses in the local network, to be copied.
    pub lan: Vec<Reach>,
    pub pid: Option<u32>,
    pub started: Option<u64>,
    pub restarts: u32,
    pub exit: Option<String>,
    pub eula: bool,
    pub open: bool,
    pub ram: String,
    /// What a restart takes up; `None` if that is not known.
    pub waiting: Option<Vec<String>>,
    /// Why it crashed and what helps.
    pub crash: Option<(String, String)>,
    /// The picture of its icon.
    pub icon: Option<PathBuf>,
}

impl Row {
    /// What players type to join from this computer.
    pub fn join_address(&self) -> String {
        match self.address.parse::<std::net::IpAddr>() {
            Ok(ip) if ip.is_unspecified() => format!("127.0.0.1:{}", self.port),
            Ok(ip) => SocketAddr::new(ip, self.port).to_string(),
            Err(_) => format!("{}:{}", self.address, self.port),
        }
    }

    /// `Paper 45 · Minecraft 1.21.1`
    pub fn runs(&self) -> String {
        let mut text = core_text(self.core, self.jar.as_deref());
        if let Some(build) = &self.build {
            text.push(' ');
            text.push_str(build);
        }
        format!("{text} · {}", strings::minecraft(&self.version))
    }

    fn word(&self) -> &'static str {
        match self.state {
            ServerState::Stopped => words::stopped(),
            ServerState::Starting => words::starting(),
            ServerState::Running => words::running(),
            ServerState::Stopping => words::stopping(),
            ServerState::Crashed => words::crashed(),
            ServerState::Orphaned => words::orphaned(),
            _ => words::unknown(),
        }
    }

    fn color(&self, ui: &Ui) -> Color {
        match self.state {
            ServerState::Running => ui.c.success.mark,
            ServerState::Starting | ServerState::Stopping => ui.c.warning.mark,
            ServerState::Crashed | ServerState::Orphaned => ui.c.error.mark,
            _ => ui.c.text_quiet,
        }
    }

    pub fn state<'a, M: 'a>(&self, ui: &Ui) -> Element<'a, M> {
        state(ui, self.color(ui), self.word())
    }

    pub fn off(&self) -> bool {
        matches!(self.state, ServerState::Stopped | ServerState::Crashed)
    }
}

/// `Paper`, or `Custom (craftbukkit.jar)`.
fn core_text(core: ServerCore, jar: Option<&str>) -> String {
    match jar {
        Some(jar) => format!("{} ({})", core.title(), sanitize(jar)),
        None => core.title().to_string(),
    }
}

/// Reads the server `name`. `known` is its crash as read before: the logs are
/// only analysed once.
fn read_row(servers: &Servers, name: &str, known: Option<&Row>) -> Row {
    let broken = |e: ServerError| Row {
        name: name.to_string(),
        broken: Some(clean(&e.to_string())),
        ..Row::default()
    };
    let read = || -> Result<Row, ServerError> {
        let server = servers.get(name)?;
        let status = servers.status(name)?;
        let properties = server.properties()?;
        let crash = (status.state == ServerState::Crashed)
            .then(|| {
                let before = known
                    .filter(|k| k.state == ServerState::Crashed && k.started == status.started);
                before.and_then(|k| k.crash.clone()).or_else(|| {
                    let report = servers.crash_report(name).ok()?;
                    let finding = report.analysis.findings.first()?;
                    Some((clean(&finding.summary), clean(&finding.fix)))
                })
            })
            .flatten();
        Ok(Row {
            name: server.name.clone(),
            dir: server.dir.clone(),
            broken: None,
            state: status.state,
            version: sanitize(&status.version),
            core: status.core,
            build: status.build.as_deref().map(sanitize),
            jar: (status.core == ServerCore::Custom)
                .then(|| server.core().ok()?.jar)
                .flatten()
                .map(|jar| sanitize(&jar)),
            content: server.content().ok().flatten(),
            loads: server.chosen_content().ok().flatten(),
            players: status.players.iter().map(|p| sanitize(p)).collect(),
            max_players: sanitize(properties.get("max-players").unwrap_or("20")),
            address: sanitize(&status.address),
            port: status.port,
            lan: reach(&server).unwrap_or_default(),
            pid: status.pid,
            started: status.started,
            restarts: status.restarts,
            exit: status.exit.as_deref().map(clean),
            eula: server.eula_accepted()?,
            open: properties.open_to_anyone(),
            ram: sanitize(server.config.ram.as_deref().unwrap_or(DEFAULT_RAM)),
            waiting: match servers.pending_restart(name) {
                Ok(PendingRestart::NotRunning) => Some(Vec::new()),
                Ok(PendingRestart::Changes {
                    properties,
                    settings,
                }) => Some(
                    settings
                        .iter()
                        .chain(&properties)
                        .map(|key| sanitize(key))
                        .collect(),
                ),
                _ => None,
            },
            crash,
            icon: servers.icon_path(name).ok().flatten(),
        })
    };
    read().unwrap_or_else(broken)
}

/// Starting and stopping, as every page of a server does it.
#[derive(Clone, Debug)]
pub enum Control {
    /// Ask first, if something is lost or has to be agreed to.
    Ask(Arc<Row>, HostAction),
    Do(String, HostAction),
    Done(String, HostAction, Result<(), Vec<String>>),
}

/// The commands that were given and have not ended.
#[derive(Default)]
pub struct Pending(Vec<(String, HostAction)>);

impl Pending {
    pub fn of(&self, name: &str) -> Option<HostAction> {
        self.0.iter().rev().find(|p| p.0 == name).map(|p| p.1)
    }

    pub fn update(&mut self, control: Control) -> Effect<Control> {
        match control {
            Control::Ask(row, action) => return ask(&row, action),
            Control::Do(name, action) => {
                // Only a forced end does not wait for what runs
                let busy = self.of(&name);
                if busy.is_some_and(|doing| action != HostAction::Kill || doing == HostAction::Kill)
                {
                    return Effect::toast(Kind::Info, words::wait());
                }
                self.0.push((name.clone(), action));
                return Do::Run(Task::future(async move {
                    let done = crate::shared::hosting::run(&name, action).await;
                    Control::Done(name, action, done)
                }))
                .into();
            }
            Control::Done(name, action, done) => {
                if let Some(at) = self.0.iter().position(|p| p.0 == name && p.1 == action) {
                    self.0.remove(at);
                }
                if let Err(lines) = done {
                    let from = lines.len().saturating_sub(3);
                    let text = lines[from..].join("\n");
                    return Effect::toast(Kind::Error, words::failed(&name, &text));
                }
            }
        }
        Effect::none()
    }
}

/// The question before `action`, or the action at once.
fn ask(row: &Row, action: HostAction) -> Effect<Control> {
    let name = row.name.clone();
    let confirm = |title, text: String, button, danger, action| {
        Do::Confirm(Confirm {
            title,
            text,
            button,
            danger,
            word: None,
            yes: Control::Do(name.clone(), action),
        })
        .into()
    };
    let players = row.players.join(", ");
    match action {
        HostAction::Start { .. } if !row.eula => confirm(
            words::eula_title().into(),
            words::eula_text().into(),
            words::eula_button(),
            false,
            HostAction::Start { accept_eula: true },
        ),
        HostAction::Stop if !row.players.is_empty() => confirm(
            words::stop_what(&row.name),
            words::gone(&players),
            words::stop_button(),
            false,
            action,
        ),
        HostAction::Restart if !row.players.is_empty() => confirm(
            words::restart_what(&row.name),
            words::gone(&players),
            words::restart(),
            false,
            action,
        ),
        HostAction::Kill => confirm(
            words::kill_what(&row.name),
            words::kill_text().into(),
            words::kill_button(),
            true,
            action,
        ),
        _ => Effect::none().and(Do::Run(Task::done(Control::Do(name.clone(), action)))),
    }
}

/// The buttons that fit the state of the server.
fn controls<'a, M: Clone + 'a>(
    ui: &'a Ui,
    row_: &Arc<Row>,
    pending: Option<HostAction>,
    message: impl Fn(Control) -> M,
) -> Vec<Element<'a, M>> {
    let ask = |action| message(Control::Ask(row_.clone(), action));
    if let Some(action) = pending {
        return vec![ui.muted(format!("{}…", action.doing())).into()];
    }
    let button = |label, shape, action| text_button(ui, label).icon(shape).on_press(ask(action));
    let start = HostAction::Start { accept_eula: false };
    match row_.state {
        ServerState::Running => vec![
            icon_button(
                ui,
                Icon::Refresh,
                words::restart(),
                false,
                ask(HostAction::Restart),
            ),
            button(strings::stop(), Icon::Stop, HostAction::Stop).into(),
        ],
        ServerState::Starting => vec![button(strings::stop(), Icon::Stop, HostAction::Stop).into()],
        ServerState::Stopping => vec![button(words::kill(), Icon::Stop, HostAction::Kill).into()],
        ServerState::Orphaned => vec![
            button(words::kill(), Icon::Stop, HostAction::Kill)
                .danger()
                .into(),
        ],
        ServerState::Crashed => vec![
            button(words::start_again(), Icon::Play, start)
                .primary()
                .into(),
        ],
        _ => vec![button(words::start(), Icon::Play, start).primary().into()],
    }
}

/// Deletes a stopped server, after its name is typed.
fn delete<M>(name: &str, yes: M) -> Effect<M> {
    Do::Confirm(Confirm {
        title: words::delete_what(name),
        text: words::delete_text().into(),
        button: words::delete_button(),
        danger: true,
        word: Some(name.to_string()),
        yes,
    })
    .into()
}

/// The job that does it; `rmlib` refuses a server that runs.
fn delete_job(env: &Env, name: String) -> Job {
    let servers = servers(env);
    Job::files(words::deleting(&name), Changed::Servers, move || {
        servers()?.delete(&name).map_err(error)?;
        Ok(words::deleted(&name))
    })
}

/// What an installation of a server reports.
fn report(progress: &Progress, event: ServerEvent) {
    match event {
        ServerEvent::DownloadingServer { .. } => progress.stage(words::downloading()),
        ServerEvent::InstallingJava { .. } => progress.stage(strings::stage_java()),
        ServerEvent::Install(event) => progress.install(event),
        ServerEvent::DownloadingLibraries { .. } => progress.stage(words::libraries()),
        ServerEvent::RunningInstaller { .. } => progress.stage(words::installer()),
        _ => {}
    }
}

/// A line of words with a mark, for a note or a warning under something.
fn note<'a, M: 'a>(ui: &Ui, shape: Icon, color: Color, text: String) -> Element<'a, M> {
    let text = container(ui.small(text).color(color)).width(iced::Fill);
    row![crate::gui::widgets::icon(shape, 16.0, color), text]
        .spacing(8)
        .align_y(Center)
        .into()
}

/// The names of the servers there are.
pub async fn names(servers: impl FnOnce() -> Outcome<Servers> + Send + 'static) -> Vec<String> {
    let names = background(move || servers()?.names().map_err(error));
    names.await.unwrap_or_default()
}

/// A server with a world of an instance, installed. Also the mods that were left
/// out and those that nobody was asked about. The EULA was accepted in the form.
pub async fn from_instance(
    servers: Servers,
    instance: rmlib::extra::instances::Instance,
    world: String,
    name: String,
    progress: Progress,
) -> Outcome<(String, Vec<String>, Vec<String>)> {
    let told = progress.clone();
    let made = servers
        .create_from_instance(&instance, &world, &name, move |event| report(&told, event))
        .await
        .map_err(error)?;
    let name = made.server.name.clone();
    // Removed again unless all of it is done
    let mut unfinished = new::Unfinished {
        servers: servers.clone(),
        name: Some(name.clone()),
    };
    made.server.accept_eula().map_err(error)?;
    let told = progress.clone();
    servers
        .install(&name, move |event| report(&told, event))
        .await
        .map_err(error)?;
    unfinished.name = None;
    Ok((name, made.client_only, made.unchecked))
}

/// The servers of the configuration, or of a test.
pub fn of(env: &Env) -> impl FnOnce() -> Outcome<Servers> + Send + 'static {
    servers(env)
}

/// The tests of the whole interface reach the pages through these.
#[cfg(test)]
pub mod testing {
    pub use super::Control;
    pub use super::content::Message as ServerContent;
    pub use super::list::Message as ServerList;
    pub use super::manage::Message as ServerManage;
    pub use super::new::{Field as NewField, Message as ServerNewMessage, Want};
    pub use super::server::{Message as ServerMessage, ServerPage};
    pub use super::settings::{Key as ServerKey, Message as ServerSettings};
    pub use super::world::Message as ServerWorld;
}
