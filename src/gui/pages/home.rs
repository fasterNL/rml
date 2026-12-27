//! Where to go on: the last game, the other instances and what is new.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use iced::widget::{column, container, image, row, space, stack};
use iced::{Center, ContentFit, Fill, Task};

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::{Picture, block};
use crate::gui::prefs::HomeBlock;
use crate::gui::route::{InstanceTab, Route, Section, ServerTab};
use crate::gui::strings;
use crate::gui::tasks::Changed;
use crate::gui::theme::{self, Ui};
use crate::gui::widgets::button::{icon_button, link, play_button, surface, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{badge, columns, list, section};
use crate::gui::widgets::feedback;
use crate::gui::widgets::menu::{Item, menu};
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::tiles::tiles;
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::curseforge::Site;
use crate::shared::images::Source;
use crate::shared::library::{self, LibraryRow, TargetKind};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

/// The height of the card to continue with.
const CARD: f32 = 272.0;
/// Rows of the short lists.
const FEW: usize = 4;

#[derive(Default)]
pub struct Home {
    local: Net<Local>,
    servers: Net<Vec<OwnServer>>,
    updates: Net<Vec<Update>>,
    discover: Net<Vec<Project>>,
    /// The menu of the card to continue with.
    more: bool,
    /// When the instances were read, in seconds since 1970.
    now: u64,
}

/// Something that is loaded in the background.
#[derive(Debug)]
struct Net<T> {
    asked: u64,
    busy: bool,
    value: Option<Result<T, String>>,
}

impl<T> Default for Net<T> {
    fn default() -> Self {
        Self {
            asked: 0,
            busy: false,
            value: None,
        }
    }
}

impl<T> Net<T> {
    fn ask(&mut self) -> u64 {
        self.asked += 1;
        self.busy = true;
        self.asked
    }

    /// Takes the answer to the last question; what was there stays on an error.
    fn take(&mut self, asked: u64, answer: Outcome<T>) {
        if asked != self.asked {
            return;
        }
        self.busy = false;
        if answer.is_ok() || !matches!(self.value, Some(Ok(_))) {
            self.value = Some(answer);
        }
    }

    fn get(&self) -> Option<&T> {
        self.value.as_ref()?.as_ref().ok()
    }

    fn failed(&self) -> bool {
        !self.busy && matches!(self.value, Some(Err(_)))
    }
}

/// What is read from the instances on the disk.
#[derive(Clone, Debug, Default)]
pub struct Local {
    /// The last played first.
    pub instances: Vec<Arc<LibraryRow>>,
    /// Of the first of them.
    pub account: String,
    pub world: Option<String>,
    /// The name and address of its first server.
    pub server: Option<(String, String)>,
    /// The newest screenshot of it.
    pub cover: Option<Source>,
    /// The icon of the world played last, or else of its first server.
    pub emblem: Option<Source>,
    /// The newest first: the file, the instance and the date.
    pub shots: Vec<(PathBuf, String, String)>,
}

#[derive(Clone, Debug)]
pub struct OwnServer {
    pub name: String,
    pub about: String,
    pub state: ServerWord,
    pub icon: Option<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ServerWord {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
    Orphaned,
}

#[derive(Clone, Debug)]
pub struct Update {
    pub name: String,
    pub about: String,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub about: String,
    pub icon: Option<Source>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Local(u64, u64, Outcome<Local>),
    Servers(u64, Outcome<Vec<OwnServer>>),
    Updates(u64, Outcome<Vec<Update>>),
    Discover(u64, Outcome<Vec<Project>>),
    Reload,
    LoadServers,
    CheckUpdates,
    LoadDiscover,
    Go(Route),
    Play(Arc<LibraryRow>),
    Stop(String),
    More(bool),
    /// Play the last game with these options of `rml run`.
    With(Arc<LibraryRow>, Vec<String>),
    Open(PathBuf),
}

/// Runs `work` off the thread of the window.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Outcome<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(strings::internal_error().into()))
}

#[cfg(feature = "resman-worlds")]
fn first_world(dir: &std::path::Path) -> Option<String> {
    let saves = std::fs::read_dir(dir.join("saves")).ok()?;
    let mut worlds: Vec<(SystemTime, String)> = saves
        .flatten()
        .filter_map(|entry| {
            let level = entry.path().join("level.dat").metadata().ok()?;
            let name = entry.file_name().into_string().ok()?;
            Some((level.modified().ok()?, name))
        })
        .collect();
    worlds.sort();
    worlds.pop().map(|(_, name)| name)
}

#[cfg(feature = "resman-servers")]
fn first_server(dir: &std::path::Path) -> Option<(String, String, Option<Source>)> {
    let servers = rmlib::extra::resman::servers::Servers::at(dir).list();
    let server = servers.ok()?.into_iter().find(|s| !s.hidden)?;
    let icon = server.icon_png().map(|png| Source::Bytes(png.into()));
    Some((server.name, server.address, icon))
}

#[cfg(feature = "resman-screenshots")]
fn screenshots(rows: &[Arc<LibraryRow>]) -> Vec<(PathBuf, String, String)> {
    use rmlib::extra::resman::screenshots::Screenshots;
    let mut all = Vec::new();
    for row in rows {
        let shots = Screenshots::at(&row.target.dir).list();
        for shot in shots.into_iter().flatten().take(FEW) {
            all.push((shot.modified, shot.path, row.target.name.clone()));
        }
    }
    all.sort_by_key(|shot| std::cmp::Reverse(shot.0));
    all.truncate(FEW);
    let date = |time: Option<SystemTime>| time.map(crate::shared::date_of).unwrap_or_default();
    all.into_iter()
        .map(|(time, path, name)| (path, name, date(time).chars().take(10).collect()))
        .collect()
}

fn load_local(env: &Env, asked: u64) -> Task<Message> {
    let instances = env.instances();
    Task::future(async move {
        let read = move || {
            let instances = instances()?;
            let mut rows = library::rows(&instances, Vec::new(), true)?;
            rows.retain(|row| row.target.kind == TargetKind::Instance && !row.broken);
            rows.sort_by_key(|row| std::cmp::Reverse(row.last_played));
            let rows: Vec<Arc<LibraryRow>> = rows.into_iter().map(Arc::new).collect();
            let mut local = Local {
                instances: rows,
                ..Local::default()
            };
            if let Some(first) = local.instances.first() {
                let config = instances.get(&first.target.name).map_err(error)?.config;
                local.account = config.username.unwrap_or_default();
                #[cfg(feature = "resman-worlds")]
                {
                    local.world = first_world(&first.target.dir);
                    let saves = first.target.dir.join("saves");
                    let icon = local.world.as_ref().map(|w| saves.join(w).join("icon.png"));
                    local.emblem = icon.filter(|i| i.is_file()).map(Source::File);
                }
                #[cfg(feature = "resman-servers")]
                {
                    if let Some((name, address, icon)) = first_server(&first.target.dir) {
                        local.server = Some((name, address));
                        local.emblem = local.emblem.or(icon);
                    }
                }
            }
            #[cfg(feature = "resman-screenshots")]
            {
                use rmlib::extra::resman::screenshots::Screenshots;
                let first = local.instances.first();
                let shots = first.map(|row| Screenshots::at(&row.target.dir).list());
                // Already newest first
                let newest = shots
                    .and_then(Result::ok)
                    .and_then(|s| s.into_iter().next());
                local.cover = newest.map(|shot| Source::Banner(shot.path));
                local.shots = screenshots(&local.instances);
            }
            Ok(local)
        };
        let local = blocking(read).await.map_err(|e| clean(&e));
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        Message::Local(asked, now.map_or(0, |d| d.as_secs()), local)
    })
}

/// The servers that run, start or stop, wherever they were started.
#[cfg(feature = "server")]
pub fn active_servers() -> Vec<OwnServer> {
    let mut servers = own_servers(usize::MAX).unwrap_or_default();
    servers.retain(|s| {
        matches!(
            s.state,
            ServerWord::Starting | ServerWord::Running | ServerWord::Stopping
        )
    });
    servers
}

#[cfg(feature = "server")]
fn own_servers(few: usize) -> Outcome<Vec<OwnServer>> {
    use rmlib::extra::server::{ServerState, Servers};
    let servers = Servers::load().map_err(error)?;
    let names = servers.names().map_err(error)?;
    let rows = names.into_iter().take(few).map(|name| {
        let server = servers.get(&name).ok();
        let status = servers.status(&name).ok();
        let mut about = server.as_ref().map_or_else(String::new, |s| {
            let core = s.core().map(|c| c.core.to_string()).unwrap_or_default();
            format!("{core} {}", s.config.version_id).trim().to_string()
        });
        let state = match status.as_ref().map(|s| &s.state) {
            Some(ServerState::Starting) => ServerWord::Starting,
            Some(ServerState::Running) => ServerWord::Running,
            Some(ServerState::Stopping) => ServerWord::Stopping,
            Some(ServerState::Crashed) => ServerWord::Crashed,
            Some(ServerState::Orphaned) => ServerWord::Orphaned,
            _ => ServerWord::Stopped,
        };
        if state == ServerWord::Running
            && let Some(players) = status.as_ref().map(|s| s.players.len())
        {
            about.push_str(" · ");
            about.push_str(&strings::online(players));
        }
        let icon = server.map(|s| s.dir.join("server-icon.png"));
        OwnServer {
            about: clean(&about),
            state,
            icon: icon.filter(|i| i.is_file()).map(Source::File),
            name,
        }
    });
    Ok(rows.collect())
}

async fn find_updates(
    instances: crate::shared::Outcome<rmlib::extra::instances::Instances>,
) -> Outcome<Vec<Update>> {
    use rmlib::extra::instances::UpgradeOptions;
    let plans = instances?
        .plan_upgrades(&UpgradeOptions::default(), FEW)
        .await
        .map_err(error)?;
    // Nothing is known when every instance failed, as without a network
    if !plans.is_empty() && plans.iter().all(|(_, plan)| plan.is_err()) {
        let first = plans.into_iter().find_map(|(_, plan)| plan.err());
        return Err(first.map_or_else(|| strings::not_loaded().into(), error));
    }
    let updates = plans.into_iter().filter_map(|(name, plan)| {
        let plan = plan.ok()?;
        let first = plan.upgrades.first()?;
        let about = strings::updates_of(
            plan.upgrades.len(),
            &first.file,
            &first.from_version,
            &first.to_version,
        );
        Some(Update {
            about: clean(&about),
            name,
        })
    });
    Ok(updates.collect())
}

#[cfg(feature = "modrinth")]
async fn find_projects() -> Outcome<Vec<Project>> {
    use rmlib::extra::modrinth::{ProjectType, SearchIndex, SearchOptions, search};
    let options = SearchOptions {
        project_type: Some(ProjectType::Modpack),
        index: Some(SearchIndex::Follows),
        limit: Some(FEW as u32),
        ..SearchOptions::default()
    };
    let found = search(&options).await.map_err(error)?;
    let projects = found.hits.into_iter().map(|hit| Project {
        id: hit.project_id.clone(),
        title: sanitize(&hit.title),
        about: sanitize(&hit.description),
        icon: hit.icon_url.filter(|url| !url.is_empty()).map(Source::Url),
    });
    Ok(projects.collect())
}

impl Home {
    fn shows(env: &Env, block: HomeBlock) -> bool {
        let built = match block {
            HomeBlock::Servers => cfg!(feature = "server"),
            HomeBlock::Discover => cfg!(feature = "modrinth"),
            HomeBlock::Screenshots => cfg!(feature = "resman-screenshots"),
            _ => true,
        };
        built && !env.prefs.home_hidden.contains(&block)
    }

    fn local(&mut self, env: &Env) -> Effect<Message> {
        let asked = self.local.ask();
        Do::Run(load_local(env, asked)).into()
    }

    /// Asks for the servers; in tests there is nothing but the given instances.
    fn servers(&mut self, env: &Env) -> Effect<Message> {
        #[cfg(feature = "server")]
        if env.fixed.is_none() {
            let asked = self.servers.ask();
            return Do::Run(Task::future(async move {
                Message::Servers(asked, blocking(|| own_servers(FEW)).await)
            }))
            .into();
        }
        let asked = self.servers.ask();
        self.servers.take(asked, Ok(Vec::new()));
        Effect::none()
    }

    fn updates(&mut self, env: &Env) -> Effect<Message> {
        let asked = self.updates.ask();
        if env.fixed.is_some() || env.offline {
            let offline = Err(strings::offline_here().into());
            self.updates.take(asked, offline);
            return Effect::none();
        }
        let instances = env.instances();
        Do::Run(Task::future(async move {
            let found = find_updates(instances()).await;
            Message::Updates(asked, found)
        }))
        .into()
    }

    fn discover(&mut self, env: &Env) -> Effect<Message> {
        let asked = self.discover.ask();
        #[cfg(feature = "modrinth")]
        if env.fixed.is_none() {
            return Do::Run(Task::future(async move {
                Message::Discover(asked, find_projects().await)
            }))
            .into();
        }
        let _ = env;
        self.discover
            .take(asked, Err(strings::offline_here().into()));
        Effect::none()
    }

    fn pictures(&self) -> Effect<Message> {
        let local = self.local.get();
        let rows = local.into_iter().flat_map(|l| &l.instances);
        let icons = rows.filter_map(|row| row.icon.clone());
        let shots = local.into_iter().flat_map(|l| &l.shots);
        let shots = shots.map(|shot| Source::Screenshot(shot.0.clone()));
        let card = local.into_iter().flat_map(|l| [&l.cover, &l.emblem]);
        let card = card.flatten().cloned();
        Effect(icons.chain(shots).chain(card).map(Do::Image).collect())
    }
}

impl Page for Home {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        self.more = false;
        let mut effect = self.local(env);
        if Self::shows(env, HomeBlock::Servers) {
            effect.0.extend(self.servers(env).0);
        }
        // The network is asked once; the user asks for it again
        if Self::shows(env, HomeBlock::Updates) && self.updates.get().is_none() {
            effect.0.extend(self.updates(env).0);
        }
        if Self::shows(env, HomeBlock::Discover) && self.discover.get().is_none() {
            effect.0.extend(self.discover(env).0);
        }
        effect
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.local(env),
            Changed::Servers if Self::shows(env, HomeBlock::Servers) => self.servers(env),
            Changed::Servers => Effect::none(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Local(asked, now, local) => {
                self.now = now;
                self.local.take(asked, local);
                return self.pictures();
            }
            Message::Servers(asked, found) => {
                self.servers.take(asked, found);
                let found = self.servers.get().into_iter().flatten();
                let icons = found.filter_map(|s| s.icon.clone());
                return Effect(icons.map(Do::Image).collect());
            }
            Message::Updates(asked, found) => self.updates.take(asked, found),
            Message::Discover(asked, found) => {
                self.discover.take(asked, found);
                let found = self.discover.get().into_iter().flatten();
                let icons = found.filter_map(|p| p.icon.clone());
                return Effect(icons.map(Do::Image).collect());
            }
            Message::Reload => return self.local(env),
            Message::LoadServers => return self.servers(env),
            Message::CheckUpdates => return self.updates(env),
            Message::LoadDiscover => return self.discover(env),
            Message::Go(route) => return Do::Go(route).into(),
            Message::Play(row) => {
                self.more = false;
                return Do::Play(spec(&row, false)).into();
            }
            Message::With(row, args) => {
                self.more = false;
                let offline = args.iter().any(|a| a == "--offline");
                let args = args.into_iter().filter(|a| a != "--offline");
                return Do::Play(spec(&row, offline).with(args)).into();
            }
            Message::Stop(key) => return Do::StopGame(key).into(),
            Message::More(open) => self.more = open,
            Message::Open(path) => return Do::Open(path).into(),
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        Header {
            actions: vec![
                text_button(ui, strings::arrange())
                    .icon(Icon::Sliders)
                    .ghost()
                    .on_press(Message::Go(Route::Section(Section::Appearance)))
                    .into(),
                text_button(ui, strings::new_instance())
                    .icon(Icon::Plus)
                    .on_press(Message::Go(Route::InstanceNew))
                    .into(),
            ],
            ..Header::new(Section::Home.title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let local = match &self.local.value {
            None => return feedback::loading_tiles(ui, columns(ui, 288.0), 6),
            Some(Err(e)) => {
                let again = text_button(ui, strings::try_again())
                    .icon(Icon::Refresh)
                    .on_press(Message::Reload);
                let settings = text_button(ui, strings::open_settings())
                    .on_press(Message::Go(Route::Section(Section::Settings)));
                let buttons = vec![again.into(), settings.into()];
                return feedback::failed(ui, strings::home_failed(), e, buttons);
            }
            Some(Ok(local)) => local,
        };
        if local.instances.is_empty() {
            let buttons = vec![
                text_button(ui, strings::new_instance())
                    .icon(Icon::Plus)
                    .primary()
                    .on_press(Message::Go(Route::InstanceNew))
                    .into(),
                text_button(ui, strings::import())
                    .icon(Icon::Import)
                    .on_press(Message::Go(Route::InstanceImport))
                    .into(),
            ];
            let (title, text) = (strings::library_empty(), strings::home_empty_text());
            return feedback::empty(ui, block("grass"), title, text, buttons);
        }
        let order = env.prefs.home_order.iter().copied();
        let shown: Vec<HomeBlock> = order.filter(|b| Self::shows(env, *b)).collect();
        if shown.is_empty() {
            let some = Message::Go(Route::Section(Section::Appearance));
            let some = link(ui, strings::show_some(), ui.md(), ui.c.accent_text, some);
            return row![ui.muted(strings::all_hidden()), some]
                .spacing(8)
                .into();
        }
        let two = ui.page_width() > 700.0;
        let wide = |b| matches!(b, HomeBlock::Play | HomeBlock::Screenshots);
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        let mut left = None;
        for one in shown {
            let content = self.block(env, local, one);
            if two && !wide(one) {
                match left.take() {
                    None => left = Some(content),
                    Some(first) => rows.push(
                        row![container(first).width(Fill), container(content).width(Fill)]
                            .spacing(32)
                            .into(),
                    ),
                }
            } else {
                // One that would stand alone in its row takes all of it
                rows.extend(left.take());
                rows.push(content);
            }
        }
        rows.extend(left);
        column(rows).spacing(32).into()
    }
}

fn spec(row: &LibraryRow, offline: bool) -> Spec {
    let version = row.target.version.as_deref().map(sanitize);
    let about = format!(
        "{} · {}",
        version.unwrap_or_default(),
        strings::loader_name(row.target.loader)
    );
    Spec::instance(&row.target.name, about, offline)
}

fn meta(row: &LibraryRow) -> String {
    let version = row.target.version.as_deref().map(sanitize);
    format!(
        "{} · {}",
        version.unwrap_or_else(|| strings::nothing().into()),
        strings::loader_name(row.target.loader)
    )
}

fn icon_of<'a>(env: &'a Env, row: &LibraryRow) -> &'a Picture {
    let own = row.icon.as_ref().and_then(|source| env.images.get(source));
    own.unwrap_or_else(|| block("grass"))
}

/// The screenshot behind the card to continue with, cut to the shape of a card of
/// this width. It is cut here: not every renderer cuts a picture that covers.
fn cut(shot: &Picture, width: f32) -> image::Handle {
    type Cut = (iced::advanced::image::Id, u32, image::Handle);
    static CUT: Mutex<Option<Cut>> = Mutex::new(None);
    let image::Handle::Rgba {
        id,
        width: all_wide,
        height: all_high,
        pixels,
    } = &shot.handle
    else {
        return shot.handle.clone();
    };
    // In steps, so that resizing the window does not cut it at every pixel
    let width = ((width / 32.0).round() as u32).max(1) * 32;
    let mut cut = CUT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, made, handle)) = &*cut
        && of == id
        && *made == width
    {
        return handle.clone();
    }
    let shape = width as f32 / CARD;
    let wide = (*all_wide).min((*all_high as f32 * shape) as u32).max(1);
    let high = (*all_high).min((*all_wide as f32 / shape) as u32).max(1);
    // The middle is kept
    let (left, top) = ((all_wide - wide) / 2, (all_high - high) / 2);
    let line = |y: u32| {
        let start = ((y * all_wide + left) * 4) as usize;
        &pixels[start..start + wide as usize * 4]
    };
    let part: Vec<u8> = (top..top + high).flat_map(line).copied().collect();
    let handle = image::Handle::from_rgba(wide, high, part);
    *cut = Some((*id, width, handle.clone()));
    handle
}

/// A line with a mark, a name, words below it and something at the end.
fn entry<'a>(
    ui: &Ui,
    mark: Element<'a, Message>,
    name: String,
    about: String,
    end: Element<'a, Message>,
    press: Option<Message>,
) -> Element<'a, Message> {
    let words = column![
        clamp(ui, name, 1).font(ui.fonts.medium),
        clamp(ui, about, 1).size(ui.sm()).color(ui.c.text_muted)
    ]
    .width(Fill);
    let content = row![mark, words, end].spacing(12).align_y(Center);
    let content = container(content).padding([ui.size.row_y, 8.0]);
    surface(ui, content, None, 0.0, press).into()
}

/// What a block of the network shows while there is nothing to show.
fn waiting<'a, T>(ui: &'a Ui, net: &'a Net<T>, again: Message) -> Element<'a, Message> {
    if net.failed() {
        let again = text_button(ui, strings::try_again())
            .icon(Icon::Refresh)
            .small()
            .on_press(again);
        row![ui.muted(strings::not_loaded()), again]
            .spacing(12)
            .align_y(Center)
            .into()
    } else {
        ui.muted(strings::loading()).into()
    }
}

impl Home {
    fn block<'a>(&'a self, env: &'a Env, local: &'a Local, one: HomeBlock) -> Element<'a, Message> {
        let ui = &env.ui;
        let more = |label, section: Section| {
            let go = Message::Go(Route::Section(section));
            link(ui, label, ui.md(), ui.c.accent_text, go)
        };
        match one {
            HomeBlock::Play => self.card(env, local),
            HomeBlock::Instances => {
                let rows = local.instances.iter().skip(1).take(FEW).map(|row| {
                    let key = Spec::instance_key(&row.target.name);
                    let play = if env.games.is_active(&key) {
                        play_button(ui, true, strings::stop(), Message::Stop(key))
                    } else {
                        play_button(ui, false, strings::play(), Message::Play(row.clone()))
                    };
                    let when = row
                        .last_played
                        .map_or_else(|| strings::never().into(), |at| strings::ago(self.now, at));
                    let mark = slot(ui, 36.0, picture(icon_of(env, row), 36.0));
                    let open = Route::Instance {
                        name: row.target.name.clone(),
                        tab: InstanceTab::Overview,
                    };
                    entry(
                        ui,
                        mark,
                        sanitize(&row.target.name),
                        format!("{} · {when}", meta(row)),
                        play,
                        Some(Message::Go(open)),
                    )
                });
                let library = Some(more(Section::Library.title(), Section::Library));
                section(ui, strings::recently(), None, library, list(ui, rows))
            }
            HomeBlock::Updates => {
                let body = match self.updates.get() {
                    _ if self.updates.busy => ui.muted(strings::checking()).into(),
                    None => waiting(ui, &self.updates, Message::CheckUpdates),
                    Some(found) if found.is_empty() => ui.muted(strings::no_updates()).into(),
                    Some(found) => list(
                        ui,
                        found.iter().take(FEW).map(|update| {
                            let go = Message::Go(Route::Instance {
                                name: update.name.clone(),
                                tab: InstanceTab::Mods,
                            });
                            let review = text_button(ui, strings::review())
                                .small()
                                .on_press(go.clone());
                            let mark = crate::gui::widgets::forms::mark_slot(ui, 36.0, Icon::Mod);
                            let name = sanitize(&update.name);
                            entry(ui, mark, name, update.about.clone(), review.into(), None)
                        }),
                    ),
                };
                let check = text_button(ui, strings::check_all())
                    .icon(Icon::Refresh)
                    .ghost()
                    .small()
                    .on_press_maybe((!self.updates.busy).then_some(Message::CheckUpdates));
                section(ui, strings::updates(), None, Some(check.into()), body)
            }
            HomeBlock::Servers => {
                let body = match self.servers.get() {
                    None => waiting(ui, &self.servers, Message::LoadServers),
                    Some(found) if found.is_empty() => {
                        let new = more(strings::create_one(), Section::Servers);
                        row![ui.muted(strings::no_servers()), new].spacing(8).into()
                    }
                    Some(found) => list(ui, found.iter().map(|server| server_entry(env, server))),
                };
                let all = Some(more(strings::all_servers(), Section::Servers));
                section(ui, strings::your_servers(), None, all, body)
            }
            HomeBlock::Discover => {
                let body = match self.discover.get() {
                    None => waiting(ui, &self.discover, Message::LoadDiscover),
                    Some(found) => list(
                        ui,
                        found.iter().map(|project| {
                            let icon = project.icon.as_ref().and_then(|i| env.images.get(i));
                            let icon = icon.unwrap_or_else(|| block("chest"));
                            let mark = slot(ui, 36.0, picture(icon, 36.0));
                            let kind = badge(ui, None, None, strings::modpack());
                            let go = Message::Go(Route::Project {
                                site: Site::Modrinth,
                                id: project.id.clone(),
                                into: None,
                                install: false,
                                version: None,
                            });
                            let (name, about) = (project.title.clone(), project.about.clone());
                            entry(ui, mark, name, about, kind, Some(go))
                        }),
                    ),
                };
                let find = Message::Go(Route::Find {
                    site: Site::Modrinth,
                    into: None,
                    kind: rmlib::extra::modrinth::ProjectType::Modpack,
                });
                let browse = link(ui, strings::browse(), ui.md(), ui.c.accent_text, find);
                section(ui, strings::discover(), None, Some(browse), body)
            }
            HomeBlock::Screenshots => {
                let body = if local.shots.is_empty() {
                    ui.muted(strings::no_screenshots()).into()
                } else {
                    let columns = columns(ui, 208.0).min(FEW);
                    let width =
                        (ui.page_width() - ui.size.gap * (columns as f32 - 1.0)) / columns as f32;
                    let shots = local.shots.iter().map(|(path, name, date)| {
                        let source = Source::Screenshot(path.clone());
                        let height = (width * 9.0 / 16.0).round();
                        let picture: Element<'a, Message> = match env.images.get(&source) {
                            Some(shot) => image(shot.handle.clone())
                                .content_fit(ContentFit::Cover)
                                .width(Fill)
                                .height(height)
                                .into(),
                            None => space().width(Fill).height(height).into(),
                        };
                        let words = format!("{} · {date}", sanitize(name));
                        let words = clamp(ui, words, 1).size(ui.sm()).color(ui.c.text_muted);
                        let content = column![picture, words].spacing(4);
                        let open = Some(Message::Open(path.clone()));
                        surface(ui, content, None, 0.0, open).into()
                    });
                    tiles(ui, columns, shots)
                };
                let all = local.instances.first().map(|row| {
                    let go = Message::Go(Route::Instance {
                        name: row.target.name.clone(),
                        tab: InstanceTab::Overview,
                    });
                    let words = strings::all_of(&sanitize(&row.target.name));
                    link(ui, words, ui.md(), ui.c.accent_text, go)
                });
                section(ui, strings::screenshots(), None, all, body)
            }
        }
    }

    /// The last game, to go on with.
    fn card<'a>(&'a self, env: &'a Env, local: &'a Local) -> Element<'a, Message> {
        let ui = &env.ui;
        let Some(row) = local.instances.first() else {
            return space().into();
        };
        let key = Spec::instance_key(&row.target.name);
        let when = row
            .last_played
            .map_or_else(|| strings::never().into(), |at| strings::ago(self.now, at));
        let title = match row.last_played {
            Some(_) => strings::continue_played(&when),
            None => when,
        };
        let mut about = vec![meta(row)];
        if !local.account.is_empty() {
            about.push(sanitize(&local.account));
        }
        if row.seconds > 0 {
            about.push(strings::played_for(&strings::hours(row.seconds)));
        }
        let name = row![
            slot(ui, 72.0, picture(icon_of(env, row), 72.0)),
            column![
                clamp(ui, sanitize(&row.target.name), 2)
                    .size(theme::XL)
                    .font(ui.fonts.bold),
                clamp(ui, about.join(" · "), 2).color(ui.c.text_muted)
            ]
            .spacing(2)
        ]
        .spacing(16)
        .align_y(Center);
        let running = env.games.is_active(&key);
        let play: Element<'a, Message> = if running {
            text_button(ui, strings::stop())
                .icon(Icon::Stop)
                .danger()
                .on_press(Message::Stop(key.clone()))
                .into()
        } else {
            let play = text_button(ui, strings::play())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::Play(row.clone()));
            let with = |shape, word: String, args: Vec<String>| {
                Item::Say(shape, word, Message::With(row.clone(), args))
            };
            let mut items = vec![with(
                Icon::Offline,
                strings::play_offline().into(),
                vec!["--offline".into()],
            )];
            if let Some(world) = &local.world {
                let word = strings::open_world(&sanitize(world));
                items.push(with(Icon::World, word, vec![format!("--world={world}")]));
            }
            if let Some((name, address)) = &local.server {
                let word = strings::join(&sanitize(name));
                items.push(with(
                    Icon::Server,
                    word,
                    vec![format!("--server={address}")],
                ));
            }
            items.push(Item::Do(
                Icon::Sliders,
                strings::play_options(),
                Message::Go(Route::Launch(row.target.name.clone())),
            ));
            let chevron = icon_button(
                ui,
                Icon::ChevronDown,
                strings::more_ways(),
                false,
                Message::More(!self.more),
            );
            let open = self.more.then(|| menu(ui, items));
            let more = popup(chevron, open, Place::End, Message::More(false));
            row![play, more].spacing(4).align_y(Center).into()
        };
        let open =
            text_button(ui, strings::open_instance()).on_press(Message::Go(Route::Instance {
                name: row.target.name.clone(),
                tab: InstanceTab::Overview,
            }));
        let shown = env.games.get(&key).is_some().then(|| {
            let go = Message::Go(Route::Game(key.clone()));
            let show = link(ui, strings::show_game(), ui.md(), ui.c.accent_text, go);
            let word =
                running.then(|| feedback::state(ui, ui.c.success.mark, strings::already_running()));
            iced::widget::Row::new()
                .push(word)
                .push(show)
                .spacing(12)
                .align_y(Center)
        });
        let body = column![
            ui.muted(title),
            name,
            row![play, open].spacing(12).align_y(Center),
            shown
        ]
        .spacing(12)
        .max_width(512);
        let body = container(body)
            .width(Fill)
            .height(CARD)
            .align_y(iced::Bottom)
            .padding(24);
        let (ground, radius) = (ui.c.raised, ui.size.radius_large());
        let narrow = ui.page_width() < 640.0;
        let veil = container(space().width(Fill).height(CARD)).style(move |_| {
            let fade = |at: f32, alpha: f32| iced::gradient::ColorStop {
                offset: at,
                color: ground.scale_alpha(alpha),
            };
            let stops = if narrow {
                [fade(0.0, 0.86), fade(0.48, 0.86), fade(1.0, 0.86)]
            } else {
                [fade(0.0, 1.0), fade(0.48, 0.92), fade(0.82, 0.0)]
            };
            let mut gradient = iced::gradient::Linear::new(iced::Degrees(90.0));
            for stop in stops {
                gradient = gradient.add_stop(stop.offset, stop.color);
            }
            container::Style {
                background: Some(gradient.into()),
                border: crate::gui::widgets::rounded(radius),
                ..container::Style::default()
            }
        });
        let base = container(space().width(Fill).height(CARD)).style(move |_| container::Style {
            background: Some(ground.into()),
            border: crate::gui::widgets::rounded(radius),
            ..container::Style::default()
        });
        let find = |source: &Option<Source>| source.as_ref().and_then(|s| env.images.get(s));
        if let Some(shot) = find(&local.cover) {
            let shot = image(cut(shot, ui.page_width()))
                .content_fit(ContentFit::Fill)
                .width(Fill)
                .height(CARD)
                .border_radius(radius);
            return stack![base, shot, veil, body].into();
        }
        let emblem = find(&local.emblem).filter(|_| !narrow).map(|icon| {
            container(picture(icon, 216.0))
                .width(Fill)
                .height(CARD)
                .padding(iced::Padding::ZERO.right(48))
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(Center)
        });
        stack![base, emblem, body].into()
    }
}

fn server_entry<'a>(env: &'a Env, server: &'a OwnServer) -> Element<'a, Message> {
    let ui = &env.ui;
    let icon = server.icon.as_ref().and_then(|i| env.images.get(i));
    let mark = slot(
        ui,
        36.0,
        picture(icon.unwrap_or_else(|| block("server")), 36.0),
    );
    let (color, word) = match server.state {
        ServerWord::Stopped => (ui.c.text_quiet, strings::state_stopped()),
        ServerWord::Starting => (ui.c.info.mark, strings::state_starting()),
        ServerWord::Running => (ui.c.success.mark, strings::state_running()),
        ServerWord::Stopping => (ui.c.warning.mark, strings::state_stopping()),
        ServerWord::Crashed => (ui.c.error.mark, strings::state_crashed()),
        ServerWord::Orphaned => (ui.c.warning.mark, strings::state_orphaned()),
    };
    let state = feedback::state(ui, color, word);
    let go = Message::Go(Route::Server {
        name: server.name.clone(),
        tab: ServerTab::Console,
    });
    let name = sanitize(&server.name);
    entry(ui, mark, name, server.about.clone(), state, Some(go))
}

#[cfg(test)]
impl Home {
    pub fn names(&self) -> Vec<String> {
        let local = self.local.get().into_iter().flat_map(|l| &l.instances);
        local.map(|row| row.target.name.clone()).collect()
    }
}
