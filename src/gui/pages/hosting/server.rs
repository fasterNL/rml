//! One server with its tabs. This file has what they share and the console; each
//! other tab is a file of its own.

use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::{Key, key::Named};
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::server::{ServerError, ServerState, Servers, public_ip};

use super::manage;
use super::{
    Control, Pending, Row, background, content, controls, delete, delete_job, note, players,
    read_row, servers, settings, world,
};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::{Env, Header, Page};
use crate::gui::route::{Route, Section, ServerTab};
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, hosting as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, link, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::console::{Level, Line, Log, Position, console, to_end};
use crate::gui::widgets::data::list;
use crate::gui::widgets::dialog::{self, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, Segment, search, segments, tabs};
use crate::gui::widgets::menu::{Item, menu};
use crate::gui::widgets::path::Act;
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::Outcome;
use crate::shared::content::ContentRow;
use crate::shared::hosting::{HostAction, Reach};
use crate::shared::images::Source;
use crate::shared::library::{self, TargetKind};
use crate::shared::tail::{Stamp, Tail, read_tail};
use crate::shared::text::{clean_lines, sanitize};

const CONSOLE: &str = "server-console";
const FIND: &str = "server-find";
const COMMAND: &str = "server-command";
/// Commands kept for the arrow keys.
const HISTORY: usize = 100;

/// What the tab shown needs besides the server itself.
#[derive(Clone, Debug)]
pub enum Part {
    None,
    Players(Arc<players::Lists>),
    Settings(Arc<settings::Stored>),
    World(Arc<world::World>),
    Content(Arc<Vec<ContentRow>>),
}

fn read_part(servers: &Servers, name: &str, tab: ServerTab) -> Part {
    match tab {
        ServerTab::Console => Part::None,
        ServerTab::Players => Part::Players(Arc::new(players::read(servers, name))),
        ServerTab::Settings => match settings::read(servers, name) {
            Ok(stored) => Part::Settings(Arc::new(stored)),
            Err(_) => Part::None,
        },
        ServerTab::World => Part::World(Arc::new(world::read(servers, name))),
        ServerTab::Content => Part::Content(Arc::new(content::read(servers, name))),
    }
}

/// What a look at the console found.
#[derive(Clone, Debug)]
pub enum Output {
    /// Lines of the server that runs, and where to go on.
    Live(Vec<String>, u64),
    /// The end of a log file.
    File(Tail),
}

fn read_output(
    servers: &Servers,
    name: &str,
    after: u64,
    stamp: Option<Stamp>,
    before: bool,
) -> Outcome<Output> {
    let file = || {
        let log = servers
            .get(name)
            .map_err(crate::shared::error)?
            .console_log();
        let log = if before {
            log.with_file_name("rml-console.1.log")
        } else {
            log
        };
        Ok(Output::File(read_tail(&log, stamp)?))
    };
    if before {
        return file();
    }
    let client = match servers.connect(name) {
        Ok(client) => client,
        Err(ServerError::NotRunning(_) | ServerError::Orphaned { .. }) => return file(),
        Err(e) => return Err(crate::shared::error(e)),
    };
    let (mut lines, mut next) = (Vec::new(), after);
    // One answer holds only so much
    for _ in 0..8 {
        let found = match client.lines(next, Duration::ZERO) {
            Ok(found) => found,
            Err(ServerError::NotRunning(_)) => return file(),
            Err(e) => return Err(crate::shared::error(e)),
        };
        next = found.next;
        if found.lines.is_empty() {
            break;
        }
        lines.extend(found.lines);
    }
    if !lines.is_empty() {
        lines = clean_lines(&lines.join("\n"));
    }
    Ok(Output::Live(lines, next))
}

#[derive(Default)]
pub struct Console {
    log: Log,
    after: u64,
    live: bool,
    stamp: Option<Stamp>,
    /// The output of the start before the last one.
    before: bool,
    reading: bool,
    /// Which answers still count.
    asked: u64,
    position: Position,
    command: String,
    history: Vec<String>,
    /// Where in the history the command is from.
    at: usize,
    draft: String,
    /// Whether the menu of commands is open.
    quick: bool,
    find: String,
    level: u8,
}

impl Console {
    /// Forgets the lines, so that the next look reads anew.
    fn reset(&mut self) {
        self.log = Log::default();
        (self.after, self.live, self.stamp) = (0, false, None);
        self.asked += 1;
        self.reading = false;
    }

    fn accept(&mut self, output: Output) -> bool {
        match output {
            Output::Live(lines, next) => {
                if !self.live {
                    self.log = Log::default();
                    (self.live, self.stamp) = (true, None);
                }
                // Another run of the server counts anew
                if next < self.after {
                    self.reset();
                    return false;
                }
                self.after = next;
                let new = !lines.is_empty();
                self.log.extend(lines);
                new
            }
            Output::File(Some((lines, stamp))) => {
                (self.live, self.after, self.stamp) = (false, 0, stamp);
                self.log = Log::default();
                self.log.extend(lines);
                true
            }
            Output::File(None) => false,
        }
    }

    fn shown(&self, line: &Line, find: &str) -> bool {
        let level = match self.level {
            1 => line.level != Level::Normal,
            2 => line.level == Level::Error,
            _ => true,
        };
        level && (find.is_empty() || line.text.to_lowercase().contains(find))
    }

    fn remember(&mut self, command: &str) {
        if self.history.last().map(String::as_str) != Some(command) {
            self.history.push(command.to_string());
            let extra = self.history.len().saturating_sub(HISTORY);
            self.history.drain(..extra);
        }
        self.at = self.history.len();
    }

    /// One step back or forth in what was typed.
    fn step(&mut self, back: bool) {
        if self.history.is_empty() {
            return;
        }
        if self.at >= self.history.len() {
            self.at = self.history.len();
            self.draft.clone_from(&self.command);
        }
        self.at = if back {
            self.at.saturating_sub(1)
        } else {
            (self.at + 1).min(self.history.len())
        };
        let found = self.history.get(self.at).unwrap_or(&self.draft);
        self.command.clone_from(found);
    }
}

/// An instance the server can be joined with.
#[derive(Clone, Debug)]
pub struct Joiner {
    name: String,
    version: Option<String>,
}

#[derive(Debug)]
pub(super) enum Open {
    Join(Option<Vec<Joiner>>),
    Friends,
    Players(players::Ask),
    Change(settings::Change),
    Plan(content::Plan),
    Manage(manage::Dialogs),
}

#[derive(Default)]
pub struct ServerPage {
    pub(super) name: String,
    tab: Option<ServerTab>,
    pub(super) row: Option<Arc<Row>>,
    error: Option<String>,
    pub(super) part: Option<Part>,
    asked: u64,
    reading: bool,
    pending: Pending,
    more: bool,
    pub(super) open: Option<Open>,
    console: Console,
    /// The address on the internet, once it was asked for.
    public: Option<Outcome<String>>,
    asking_public: bool,
    pub(super) players: players::State,
    pub(super) settings: settings::State,
    pub(super) world: world::State,
    pub(super) content: content::State,
    pub(super) manage: manage::State,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<(Arc<Row>, Part)>),
    Polled(u64, Arc<Row>, Part),
    Reload,
    Tab(ServerTab),
    Go(Route),
    Copy(String),
    Folder,
    Path(Act),
    More,
    CloseMore,
    Close,
    Control(Control),
    AskDelete,
    Delete,
    AskJoin,
    Joiners(Vec<Joiner>),
    Join(String),
    AskPublic,
    Friends,
    /// A line of server.properties that makes the server open or safe.
    Property(&'static str, &'static str),
    Backup,
    Quick(bool),
    /// A command that is sent at once.
    SendThis(&'static str),
    /// A command that is only begun.
    Begin(&'static str),
    Public(Outcome<String>),
    Output(u64, Outcome<Output>),
    Scrolled(Position),
    Command(String),
    Send,
    Sent(Outcome<()>),
    Find(String),
    Level(u8),
    Before(bool),
    Players(players::Message),
    Settings(settings::Message),
    World(world::Message),
    Content(content::Message),
    Manage(manage::Message),
}

impl ServerPage {
    pub(super) fn tab(&self) -> ServerTab {
        self.tab.unwrap_or(ServerTab::Console)
    }

    pub(super) fn off(&self) -> bool {
        self.row.as_ref().is_some_and(|r| r.off())
    }

    /// The warning for what needs a stopped server, if it is not.
    pub(super) fn refused(&self) -> Option<Effect<Message>> {
        (!self.off()).then(|| Effect::toast(Kind::Warning, words::needs_stop()))
    }

    pub(super) fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        self.reading = true;
        let (asked, servers) = (self.asked, servers(env));
        let (name, tab, known) = (self.name.clone(), self.tab(), self.row.clone());
        Do::Run(Task::future(async move {
            let read = background(move || {
                let servers = servers()?;
                let row = read_row(&servers, &name, known.as_deref());
                match &row.broken {
                    Some(broken) => Err(broken.clone()),
                    None => Ok((Arc::new(row), read_part(&servers, &name, tab))),
                }
            });
            Message::Loaded(asked, read.await)
        }))
        .into()
    }

    fn look(&mut self, env: &Env) -> Effect<Message> {
        if self.tab() != ServerTab::Console || self.console.reading {
            return Effect::none();
        }
        self.console.reading = true;
        let (servers, name) = (servers(env), self.name.clone());
        let console = &self.console;
        let (asked, after, before) = (console.asked, console.after, console.before);
        let stamp = console.stamp;
        Do::Run(Task::future(async move {
            let read = background(move || read_output(&servers()?, &name, after, stamp, before));
            Message::Output(asked, read.await)
        }))
        .into()
    }

    fn pictures(&self) -> Effect<Message> {
        let own = self.row.as_ref().and_then(|r| r.icon.clone());
        let mut all: Vec<Source> = own.map(Source::File).into_iter().collect();
        if let Some(Part::Content(rows)) = &self.part {
            all.extend(rows.iter().filter_map(|r| r.icon.clone()));
        }
        if let Some(Part::Settings(stored)) = &self.part {
            all.extend(stored.icons.pictures());
        }
        Effect(all.into_iter().map(Do::Image).collect())
    }

    fn accept_row(&mut self, row: Arc<Row>) {
        let old = self.row.as_ref();
        if old.is_some_and(|old| old.started != row.started) && !self.console.before {
            self.console.reset();
        }
        self.row = Some(row);
    }

    fn part_loaded(&mut self) {
        if let Some(Part::Settings(stored)) = &self.part {
            self.settings.loaded(stored);
        }
    }

    fn joiners(env: &Env) -> Effect<Message> {
        let instances = env.instances();
        Do::Run(Task::future(async move {
            let read = background(move || {
                let rows = library::rows(&instances()?, Vec::new(), true)?;
                let targets = rows.into_iter().filter(|r| !r.broken).map(|r| r.target);
                Ok(targets
                    .filter(|t| t.kind == TargetKind::Instance)
                    .map(|t| Joiner {
                        name: t.name,
                        version: t.version,
                    })
                    .collect::<Vec<_>>())
            });
            Message::Joiners(read.await.unwrap_or_default())
        }))
        .into()
    }

    fn subtitle(&self, row: &Row) -> String {
        let mut text = row.runs();
        if let Some(started) = row.started.filter(|_| !row.off()) {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(started, |d| d.as_secs());
            let up = strings::hours(now.saturating_sub(started).max(1));
            text = words::uptime(&text, &up);
        }
        text
    }

    fn actions<'a>(&'a self, env: &'a Env) -> Vec<Element<'a, Message>> {
        let ui = &env.ui;
        let Some(server) = &self.row else {
            return Vec::new();
        };
        let mut actions = controls(ui, server, self.pending.of(&self.name), Message::Control);
        if server.state == ServerState::Running {
            let join = text_button(ui, words::play_join())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::AskJoin);
            actions.push(join.into());
        }
        let more = icon_button(ui, Icon::More, strings::more(), false, Message::More);
        let mut items = vec![
            Item::Do(Icon::Globe, words::friends(), Message::Friends),
            Item::Do(Icon::Archive, words::back_up_world(), Message::Backup),
            Item::Do(Icon::Folder, words::folder(), Message::Folder),
            Item::Do(
                Icon::Copy,
                paths::copy(),
                Message::Path(Act::Copy(server.dir.clone())),
            ),
        ];
        items.push(Item::Line);
        items.extend(manage::items(server.off()));
        items.push(Item::Line);
        if server.off() {
            items.push(Item::Danger(
                Icon::Trash,
                words::delete(),
                Message::AskDelete,
            ));
        } else {
            let kill = Control::Ask(server.clone(), HostAction::Kill);
            items.push(Item::Danger(
                Icon::Stop,
                words::kill(),
                Message::Control(kill),
            ));
        }
        let items = self.more.then(|| menu(ui, items));
        actions.push(popup(more, items, Place::End, Message::CloseMore).into());
        actions
    }

    fn tab_bar<'a>(&'a self, env: &'a Env, server: &Row) -> Element<'a, Message> {
        let players = (server.state == ServerState::Running && !server.players.is_empty())
            .then_some(server.players.len());
        let content = match server.content.map(|c| c.dir()) {
            Some("plugins") => words::tab_plugins(),
            _ => words::tab_mods(),
        };
        let list = [
            (ServerTab::Console, words::tab_console(), None),
            (ServerTab::Players, words::tab_players(), players),
            (ServerTab::Settings, words::tab_settings(), None),
            (ServerTab::World, words::tab_world(), None),
            (ServerTab::Content, content, None),
        ];
        tabs(&env.ui, list, self.tab(), Message::Tab)
    }

    /// What the user has to know whatever the tab.
    fn notices<'a>(&'a self, env: &'a Env, server: &'a Row) -> Vec<Element<'a, Message>> {
        let ui = &env.ui;
        let mut all: Vec<Element<'a, Message>> = Vec::new();
        if server.state == ServerState::Crashed {
            let text = match &server.crash {
                Some((why, fix)) => format!("{why} {fix}"),
                None => words::exit(server.exit.as_deref().unwrap_or(strings::nothing())),
            };
            all.push(note(ui, Icon::Crash, ui.c.error.text, text));
        }
        if server.state == ServerState::Orphaned {
            all.push(note(
                ui,
                Icon::Warning,
                ui.c.error.text,
                words::orphan_text().into(),
            ));
        }
        if server.open {
            let check = text_button(ui, words::check_accounts())
                .small()
                .on_press(Message::Property("online-mode", "true"));
            let text = words::open_warning().into();
            let text = container(note(ui, Icon::Warning, ui.c.warning.text, text)).width(Fill);
            all.push(row![text, check].spacing(12).align_y(Center).into());
        }
        if !server.off() {
            let waits = match &server.waiting {
                Some(changes) if changes.is_empty() => None,
                Some(changes) => Some(words::waits(&changes.join(", "))),
                None => Some(words::waits_unknown().into()),
            };
            let restart = (server.state == ServerState::Running).then(|| {
                let restart = Control::Ask(Arc::new(server.clone()), HostAction::Restart);
                text_button(ui, words::restart())
                    .small()
                    .icon(Icon::Refresh)
                    .on_press(Message::Control(restart))
            });
            all.extend(waits.map(|text| {
                let text = container(note(ui, Icon::Info, ui.c.info.text, text)).width(Fill);
                row![text, restart].spacing(12).align_y(Center).into()
            }));
        }
        all
    }

    fn address<'a>(&'a self, env: &'a Env, address: String) -> Element<'a, Message> {
        let ui = &env.ui;
        let text = container(ui.sized(address.clone(), ui.sm()).font(ui.fonts.mono)).width(Fill);
        let copy = icon_button(ui, Icon::Copy, words::copy(), true, Message::Copy(address));
        row![text, copy].spacing(8).align_y(Center).into()
    }

    /// An address with the network it is in.
    fn reach<'a>(&'a self, env: &'a Env, one: &Reach) -> Element<'a, Message> {
        let ui = &env.ui;
        let kind = one.vpn.unwrap_or(words::local_network());
        let text = if one.adapter.is_empty() {
            kind.to_string()
        } else {
            format!("{kind} · {}", one.adapter)
        };
        let label = ui.small(text).color(ui.c.text_quiet);
        column![self.address(env, one.address.clone()), label].into()
    }

    fn side<'a>(&'a self, env: &'a Env, server: &'a Row) -> Element<'a, Message> {
        let ui = &env.ui;
        let title = |text: String| ui.strong(text).color(ui.c.title);
        let running = server.state == ServerState::Running;
        let online: Element<_> = if !running {
            ui.muted(words::while_running()).into()
        } else if server.players.is_empty() {
            ui.muted(words::nobody()).into()
        } else {
            list(
                ui,
                server
                    .players
                    .iter()
                    .map(|p| container(ui.text(p.as_str())).padding([3, 0]).into()),
            )
        };
        let heading = if running {
            words::online(server.players.len(), &server.max_players)
        } else {
            words::players().into()
        };
        let local = server.lan.is_empty();
        let mut address = column![title(words::address().into())].spacing(4);
        if local {
            address = address.push(self.address(env, server.join_address()));
        }
        for lan in &server.lan {
            address = address.push(self.reach(env, lan));
        }
        let kind = if local {
            words::only_here()
        } else {
            words::for_network()
        };
        address = address.push(ui.small(kind).color(ui.c.text_quiet));
        if !local {
            match &self.public {
                Some(Ok(found)) => {
                    address = address
                        .push(self.address(env, found.clone()))
                        .push(ui.small(words::public_text()).color(ui.c.text_quiet));
                }
                other => {
                    let label = if self.asking_public {
                        words::public_asking()
                    } else {
                        words::public()
                    };
                    let button: Element<_> = if self.asking_public {
                        ui.small(label).color(ui.c.text_quiet).into()
                    } else {
                        link(ui, label, ui.sm(), ui.c.text_muted, Message::AskPublic)
                    };
                    address = address.push(button);
                    if let Some(Err(e)) = other {
                        address = address.push(ui.small(e.as_str()).color(ui.c.error.text));
                    }
                }
            }
        }
        let friends = text_button(ui, words::friends()).small();
        address = address.push(friends.on_press(Message::Friends));
        let pid = server.pid.map(|p| p.to_string());
        let restarts = server.restarts.to_string();
        let ended = server
            .exit
            .clone()
            .unwrap_or_else(|| strings::nothing().into());
        let mut run: Vec<(&str, String)> = Vec::new();
        if let Some(pid) = pid {
            run.push((words::process(), pid));
            run.push((words::restarts(), restarts));
        } else {
            run.push((words::stopped(), ended));
        }
        run.push((words::memory(), server.ram.clone()));
        let run = column(run.into_iter().map(|(name, value)| {
            row![
                container(ui.small(name).color(ui.c.text_quiet)).width(112),
                container(ui.small(value)).width(Fill)
            ]
            .into()
        }))
        .spacing(4);
        let side = column![
            column![title(heading), online].spacing(6),
            address,
            column![title(words::this_run().into()), run].spacing(6),
        ]
        .spacing(20);
        dialog::scroll(ui, container(side).padding(iced::Padding::ZERO.right(10)))
            .height(Fill)
            .into()
    }

    fn console_view<'a>(&'a self, env: &'a Env, server: &'a Row) -> Element<'a, Message> {
        let ui = &env.ui;
        let state = &self.console;
        let wide = ui.page_width() >= 760.0;
        let side_width = 240.0;
        let width = if wide {
            ui.page_width() - side_width - ui.size.gap
        } else {
            ui.page_width()
        };
        let find = state.find.to_lowercase();
        let found = (!find.is_empty() || state.level > 0).then(|| {
            let count = state.log.lines().filter(|l| state.shown(l, &find)).count();
            ui.small(words::found(count)).color(ui.c.text_muted)
        });
        let levels = segments(
            ui,
            [
                (0, Segment::Word(words::all())),
                (1, Segment::Word(words::warnings())),
                (2, Segment::Word(words::errors())),
            ],
            state.level,
            Message::Level,
        );
        let which = segments(
            ui,
            [
                (false, Segment::Word(words::this_start())),
                (true, Segment::Word(words::start_before())),
            ],
            state.before,
            Message::Before,
        );
        let field = search(
            ui,
            FIND,
            words::find_lines(),
            &state.find,
            220.0,
            Message::Find,
        );
        let bar = row![field, found, levels, which]
            .spacing(8)
            .align_y(Center)
            .wrap();
        let output: Element<_> = if state.log.is_empty() {
            container(ui.muted(words::no_output())).center(Fill).into()
        } else {
            console(
                ui,
                CONSOLE,
                &state.log,
                move |line| state.shown(line, &find),
                state.position,
                width,
                Message::Scrolled,
            )
        };
        let takes = matches!(server.state, ServerState::Running | ServerState::Starting);
        let takes = takes && !state.before;
        let hint = if takes {
            words::command()
        } else if state.before {
            words::command_before()
        } else {
            words::command_off()
        };
        let command = input::field(ui, COMMAND, hint, &state.command, false, Message::Command)
            .font(ui.fonts.mono)
            .on_input_maybe(takes.then_some(Message::Command))
            .on_submit_maybe(takes.then_some(Message::Send));
        let send = text_button(ui, words::send())
            .icon(Icon::Send)
            .on_press_maybe((takes && !state.command.trim().is_empty()).then_some(Message::Send));
        let quick =
            text_button(ui, words::quick()).on_press_maybe(takes.then_some(Message::Quick(true)));
        let items = (state.quick && takes).then(|| {
            let send = |word, command| Item::Do(Icon::Send, word, Message::SendThis(command));
            let begin = |word, command| Item::Do(Icon::Edit, word, Message::Begin(command));
            let items = [
                send(words::quick_list(), "list"),
                send(words::quick_save(), "save-all"),
                begin(words::quick_say(), "say "),
                send(words::quick_day(), "time set day"),
                send(words::quick_clear(), "weather clear"),
                send(words::quick_reload(), "reload"),
                send(words::quick_help(), "help"),
            ];
            menu(ui, items)
        });
        let quick = popup(quick, items, Place::End, Message::Quick(false));
        let line = row![command, quick, send].spacing(8).align_y(Center);
        let main = column![bar, container(output).height(Fill), line]
            .spacing(8)
            .height(Fill);
        if wide {
            row![main, container(self.side(env, server)).width(side_width)]
                .spacing(ui.size.gap)
                .height(Fill)
                .into()
        } else {
            let address = server.lan.first().map(|r| r.address.clone());
            let address = address.unwrap_or_else(|| server.join_address());
            column![self.address(env, address), main]
                .spacing(8)
                .height(Fill)
                .into()
        }
    }

    /// How others reach the server, from the nearest to the farthest.
    fn friends_dialog<'a>(&'a self, env: &'a Env, server: &'a Row) -> Dialog<'a, Message> {
        let ui = &env.ui;
        let title = |text| ui.strong(text).color(ui.c.title);
        let mut home = column![title(words::friends_home())].spacing(6);
        if server.lan.is_empty() {
            // Else the next step would let anyone in under any name
            let open = text_button(ui, words::friends_open())
                .primary()
                .small()
                .on_press(Message::Property("server-ip", "0.0.0.0"));
            home = home.push(ui.muted(words::friends_closed())).push(open);
        } else {
            home = home.push(ui.muted(words::friends_firewall()));
            for lan in &server.lan {
                home = home.push(self.reach(env, lan));
            }
        }
        let mut far = column![
            title(words::friends_far()),
            ui.muted(words::friends_forward(server.port))
        ]
        .spacing(6);
        far = match &self.public {
            Some(Ok(found)) => far.push(self.address(env, found.clone())),
            Some(Err(e)) => far.push(ui.text(e.as_str()).color(ui.c.error.text)),
            None if self.asking_public => far.push(ui.muted(words::public_asking())),
            None => far.push(
                text_button(ui, words::public())
                    .small()
                    .on_press(Message::AskPublic),
            ),
        };
        far = far.push(ui.muted(words::friends_vpn()));
        let here = column![
            title(words::friends_here()),
            self.address(env, server.join_address())
        ]
        .spacing(6);
        let names = ui.muted(words::friends_accounts());
        let body = column![here, home, far, names].spacing(20);
        let body = container(dialog::scroll(ui, body)).max_height(env.ui.window.height - 220.0);
        form(env, words::friends_of(&self.name), body, Vec::new())
    }

    fn join_dialog<'a>(
        &'a self,
        env: &'a Env,
        list_of: Option<&'a [Joiner]>,
    ) -> Dialog<'a, Message> {
        let ui = &env.ui;
        let version = self.row.as_ref().map(|r| r.version.clone());
        let body: Element<_> = match list_of {
            None => ui.muted(strings::nothing()).into(),
            Some([]) => ui.muted(words::no_content()).into(),
            Some(all) => list(
                ui,
                all.iter().map(|one| {
                    let other = one.version.as_deref() != version.as_deref();
                    let color = if other {
                        ui.c.warning.text
                    } else {
                        ui.c.text_muted
                    };
                    let its = one.version.as_deref().map(sanitize);
                    let its = strings::minecraft(its.as_deref().unwrap_or(strings::nothing()));
                    let text = column![
                        clamp(ui, sanitize(&one.name), 1),
                        ui.small(its).color(color)
                    ]
                    .width(Fill);
                    let join = text_button(ui, words::join())
                        .small()
                        .on_press(Message::Join(one.name.clone()));
                    row![text, join]
                        .spacing(8)
                        .padding([6, 0])
                        .align_y(Center)
                        .into()
                }),
            ),
        };
        let body = container(dialog::scroll(ui, body)).max_height(env.ui.window.height - 220.0);
        form(env, words::play_join(), body, Vec::new())
    }
}

/// A dialog of the page: a body with Cancel and these buttons.
pub(super) fn form<'a>(
    env: &'a Env,
    title: impl Into<String>,
    body: impl Into<Element<'a, Message>>,
    actions: Vec<Element<'a, Message>>,
) -> Dialog<'a, Message> {
    let ui = &env.ui;
    let word = if actions.is_empty() {
        strings::close()
    } else {
        strings::cancel()
    };
    let close = text_button(ui, word).on_press(Message::Close);
    let mut buttons = vec![close.into()];
    buttons.extend(actions);
    Dialog {
        title: title.into(),
        body: body.into(),
        buttons,
        close: Message::Close,
        drawer: false,
    }
}

impl Page for ServerPage {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        let Route::Server { name, tab } = route else {
            return Effect::none();
        };
        if *name != self.name {
            *self = Self {
                name: name.clone(),
                asked: self.asked,
                pending: std::mem::take(&mut self.pending),
                ..Self::default()
            };
        }
        self.tab = Some(*tab);
        (self.more, self.open, self.part) = (false, None, None);
        self.console.reset();
        let effect = self.load(env);
        effect.and_all(self.look(env))
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Servers => self.managed(env),
            Changed::Library => Effect::none(),
        }
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_millis(if self.tab() == ServerTab::Console {
            500
        } else {
            1000
        }))
    }

    fn poll(&mut self, env: &Env) -> Effect<Message> {
        let look = self.look(env);
        if self.reading || self.error.is_some() {
            return look;
        }
        self.reading = true;
        let (asked, servers) = (self.asked, servers(env));
        let (name, known) = (self.name.clone(), self.row.clone());
        // The lists of players change while the server runs; the rest on demand
        let tab = match self.tab() {
            ServerTab::Players => ServerTab::Players,
            _ => ServerTab::Console,
        };
        let read = Task::future(async move {
            let read = background(move || {
                let servers = servers()?;
                let row = read_row(&servers, &name, known.as_deref());
                Ok((Arc::new(row), read_part(&servers, &name, tab)))
            });
            match read.await {
                Ok((row, part)) => Message::Polled(asked, row, part),
                Err(e) => Message::Loaded(asked, Err(e)),
            }
        });
        look.and(Do::Run(read))
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) | Message::Polled(asked, ..) if asked != self.asked => {}
            Message::Loaded(_, Ok((row, part))) => {
                (self.error, self.reading) = (None, false);
                self.accept_row(row);
                self.part = Some(part);
                self.part_loaded();
                return self.pictures();
            }
            Message::Loaded(_, Err(e)) => {
                (self.row, self.part, self.error) = (None, None, Some(e));
                self.reading = false;
            }
            Message::Polled(_, row, part) => {
                self.reading = false;
                if let Some(broken) = &row.broken {
                    (self.error, self.row) = (Some(broken.clone()), None);
                } else {
                    self.accept_row(row);
                    if !matches!(part, Part::None) {
                        self.part = Some(part);
                    }
                }
            }
            Message::Reload => {
                self.error = None;
                return self.load(env);
            }
            Message::Tab(tab) => {
                self.tab = Some(tab);
                self.part = None;
                (self.more, self.open) = (false, None);
                self.console.reset();
                let load = self.load(env);
                return load.and_all(self.look(env));
            }
            Message::Go(route) => {
                self.open = None;
                return Do::Go(route).into();
            }
            Message::Copy(text) => return Do::Run(iced::clipboard::write(text)).into(),
            Message::Path(act) => {
                self.more = false;
                return act.effect();
            }
            Message::Folder => {
                self.more = false;
                if let Some(row) = &self.row {
                    return Do::Open(row.dir.clone()).into();
                }
            }
            Message::More => self.more = true,
            Message::CloseMore => self.more = false,
            Message::Close => self.open = None,
            Message::Control(control) => {
                self.more = false;
                let done = matches!(control, Control::Done(..));
                let effect = self.pending.update(control).map(Message::Control);
                return if done {
                    effect.and_all(self.load(env))
                } else {
                    effect
                };
            }
            Message::AskDelete => {
                self.more = false;
                if let Some(refused) = self.refused() {
                    return refused;
                }
                return delete(&self.name, Message::Delete);
            }
            Message::Delete => {
                let job = delete_job(env, self.name.clone());
                return Effect::from(Do::Start(job)).and(Do::Go(Route::Section(Section::Servers)));
            }
            Message::AskJoin => {
                self.open = Some(Open::Join(None));
                return Self::joiners(env);
            }
            Message::Joiners(found) => {
                if let Some(Open::Join(list)) = &mut self.open {
                    *list = Some(found);
                }
            }
            Message::Join(instance) => {
                self.open = None;
                if let Some(row) = &self.row {
                    let address = row.join_address();
                    let spec = Spec::instance(&instance, sanitize(&self.name), false)
                        .with(["--server", &address]);
                    return Do::Play(spec).into();
                }
            }
            Message::Friends => {
                self.more = false;
                self.open = Some(Open::Friends);
            }
            Message::Property(key, value) => {
                let (servers, name) = (servers(env), self.name.clone());
                let title = words::setting(key);
                let job = Job::files(title, Changed::Servers, move || {
                    let server = servers()?.get(&name).map_err(crate::shared::error)?;
                    let mut all = server.properties().map_err(crate::shared::error)?;
                    all.set(key, value);
                    server.save_properties(&all).map_err(crate::shared::error)?;
                    Ok(words::was_set(key))
                });
                return Do::Start(job).into();
            }
            Message::Backup => {
                self.more = false;
                return self.world_update(world::Message::Backup(None), env);
            }
            Message::Quick(open) => self.console.quick = open,
            Message::SendThis(command) => {
                self.console.quick = false;
                return self.send(env, command.to_string());
            }
            Message::Begin(command) => {
                self.console.quick = false;
                self.console.command = command.to_string();
                return Do::Run(iced::widget::operation::focus(Id::new(COMMAND))).into();
            }
            Message::AskPublic => {
                let Some(port) = self.row.as_ref().map(|r| r.port) else {
                    return Effect::none();
                };
                self.asking_public = true;
                return Do::Run(Task::future(async move {
                    let found = background(move || {
                        let ip = public_ip().map_err(crate::shared::error)?;
                        Ok(std::net::SocketAddr::new(ip, port).to_string())
                    });
                    Message::Public(found.await)
                }))
                .into();
            }
            Message::Public(found) => (self.public, self.asking_public) = (Some(found), false),
            Message::Output(asked, _) if asked != self.console.asked => {}
            Message::Output(_, output) => {
                self.console.reading = false;
                if let Ok(output) = output
                    && self.console.accept(output)
                    && self.console.position.follows
                {
                    return Do::Run(to_end(CONSOLE)).into();
                }
            }
            Message::Scrolled(position) => self.console.position.moved(position),
            Message::Command(text) => self.console.command = text,
            Message::Send => {
                let command = std::mem::take(&mut self.console.command);
                return self.send(env, command);
            }
            Message::Sent(Ok(())) => return self.look(env),
            Message::Sent(Err(e)) => return Effect::toast(Kind::Error, e),
            Message::Find(text) => self.console.find = text,
            Message::Level(level) => self.console.level = level,
            Message::Before(before) => {
                self.console.before = before;
                self.console.position = Position::default();
                self.console.reset();
                return self.look(env);
            }
            Message::Players(message) => return self.players_update(message, env),
            Message::Settings(message) => return self.settings_update(message, env),
            Message::World(message) => return self.world_update(message, env),
            Message::Content(message) => return self.content_update(message, env),
            Message::Manage(message) => return self.manage_update(message, env),
        }
        Effect::none()
    }

    fn key(&mut self, key: &Key, env: &Env) -> Effect<Message> {
        let console = self.tab() == ServerTab::Console;
        match key.as_ref() {
            Key::Named(Named::ArrowUp) if console => self.console.step(true),
            Key::Named(Named::ArrowDown) if console => self.console.step(false),
            Key::Named(Named::End) if console => {
                self.console.position = Position::default();
                return Do::Run(to_end(CONSOLE)).into();
            }
            Key::Character("/") if console => {
                return Do::Run(iced::widget::operation::focus(Id::new(FIND))).into();
            }
            Key::Character("r") => return self.update(Message::Reload, env),
            _ => {}
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let crumbs = vec![(
            Section::Servers.title().to_string(),
            Route::Section(Section::Servers),
        )];
        let Some(server) = &self.row else {
            return Header {
                crumbs,
                ..Header::new(sanitize(&self.name))
            };
        };
        let own = server
            .icon
            .clone()
            .and_then(|p| env.images.get(&Source::File(p)));
        let lead = picture(own.unwrap_or_else(|| block("server")), 72.0);
        let subtitle = self.subtitle(server);
        let state = server.state(ui);
        let mut actions = vec![state];
        actions.extend(self.actions(env));
        Header {
            subtitle,
            crumbs,
            lead: Some(slot(ui, 72.0, lead)),
            actions,
            tabs: Some(self.tab_bar(env, server)),
            fill: self.tab() == ServerTab::Console,
            ..Header::new(sanitize(&self.name))
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if let Some(error) = &self.error {
            let again = text_button(ui, strings::try_again())
                .icon(Icon::Refresh)
                .on_press(Message::Reload);
            let back = text_button(ui, strings::back())
                .on_press(Message::Go(Route::Section(Section::Servers)));
            let buttons = vec![again.into(), back.into()];
            return feedback::failed(ui, words::one_unreadable(), error, buttons);
        }
        let Some(server) = &self.row else {
            return feedback::loading_tiles(ui, 1, 6);
        };
        let body: Element<_> = match (self.tab(), &self.part) {
            (ServerTab::Console, _) => self.console_view(env, server),
            (_, Some(Part::Players(lists))) => self.players_view(env, server, lists),
            (_, Some(Part::Settings(stored))) => self.settings_view(env, server, stored),
            (_, Some(Part::World(world))) => self.world_view(env, server, world),
            (_, Some(Part::Content(rows))) => self.content_view(env, server, rows),
            _ => feedback::loading_tiles(ui, 1, 4),
        };
        let notices = self.notices(env, server);
        if notices.is_empty() {
            return body;
        }
        let page = column![column(notices).spacing(6), space().height(0), body].spacing(8);
        if self.tab() == ServerTab::Console {
            page.height(Fill).into()
        } else {
            page.into()
        }
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        Some(match self.open.as_ref()? {
            Open::Join(list) => self.join_dialog(env, list.as_deref()),
            Open::Friends => self.friends_dialog(env, self.row.as_deref()?),
            Open::Players(ask) => players::dialog(env, ask),
            Open::Change(change) => settings::dialog(env, change),
            Open::Plan(plan) => content::dialog(env, plan),
            Open::Manage(open) => manage::dialog(env, open),
        })
    }
}

impl ServerPage {
    pub(super) fn close_menu(&mut self) {
        self.more = false;
    }

    fn send(&mut self, env: &Env, command: String) -> Effect<Message> {
        let command = command.trim().to_string();
        if command.is_empty() {
            return Effect::none();
        }
        self.console.remember(&command);
        // Its echo comes with the output
        let (servers, name) = (servers(env), self.name.clone());
        Do::Run(Task::future(async move {
            let sent = background(move || {
                let client = servers()?.connect(&name).map_err(crate::shared::error)?;
                client
                    .send(&command)
                    .map(drop)
                    .map_err(crate::shared::error)
            });
            Message::Sent(sent.await)
        }))
        .into()
    }
}

#[cfg(test)]
use rmlib::extra::server::ServerContent;

#[cfg(test)]
impl ServerPage {
    /// What the server loads and how many files of it are listed.
    pub fn listed(&self) -> Option<(Option<ServerContent>, usize)> {
        let Some(Part::Content(rows)) = &self.part else {
            return None;
        };
        Some((self.row.as_ref()?.content, rows.len()))
    }

    /// As if the server ran with these players.
    pub fn pretend_runs(&mut self, players: &[&str]) {
        let mut row = (**self.row.as_ref().expect("the server was read")).clone();
        row.state = ServerState::Running;
        row.players = players.iter().map(|p| p.to_string()).collect();
        row.lan = vec![
            Reach {
                address: "192.0.2.10:25565".into(),
                adapter: "wlan0".into(),
                vpn: None,
            },
            Reach {
                address: "198.51.100.7:25565".into(),
                adapter: "zt6q3klagi".into(),
                vpn: Some("ZeroTier"),
            },
        ];
        row.pid = Some(4711);
        row.eula = true;
        self.row = Some(Arc::new(row));
    }

    pub fn row(&self) -> Arc<Row> {
        self.row.clone().expect("the server was read")
    }
}

#[cfg(test)]
impl ServerPage {
    /// What the tab Settings holds, as text.
    pub fn stored(&self) -> String {
        format!("{:?}", self.part)
    }
}
