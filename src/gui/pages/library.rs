//! Instances, game folders and installed versions. The reference for other pages.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use iced::keyboard::Key;
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, FillPortion, Length, Task};

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::{Picture, block};
use crate::gui::pick::NoPicker;
use crate::gui::pick::{self, Ask};
use crate::gui::prefs::{Change, LibraryView};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::strings;
use crate::gui::strings::path as paths;
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, link, play_button, surface, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{badge, columns, list, properties, section};
use crate::gui::widgets::dialog::{self, Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, Segment, segments, select};
use crate::gui::widgets::menu::{Item, menu};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::tiles::tiles;
use crate::gui::widgets::{Element, icon, picture, slot};
use crate::shared::curseforge::Site;
use crate::shared::library::{self, LibraryRow, TargetKind};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, file_name, versions};

// State

#[derive(Default)]
pub struct Library {
    rows: Vec<Row>,
    /// What went wrong when the rows were read the last time.
    error: Option<String>,
    /// Read at least once.
    loaded: bool,
    /// How often they were asked for: only the last answer counts.
    asked: u64,
    /// When they were read, in seconds since 1970.
    now: u64,
    find: String,
    loader: Loader,
    sort: Sort,
    /// The row with an open menu, and where that is.
    menu: Option<(Row, Place)>,
    drawer: Option<Row>,
    /// What is typed in the dialog for a folder, while that is open.
    folder: Option<String>,
    folder_error: Option<&'static str>,
}

/// Shared with the messages, so that one always means the row it was made for.
type Row = Arc<LibraryRow>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loader {
    #[default]
    All,
    Vanilla,
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl Loader {
    const ALL: [Self; 6] = [
        Self::All,
        Self::Vanilla,
        Self::Fabric,
        Self::Quilt,
        Self::NeoForge,
        Self::Forge,
    ];

    fn id(self) -> Option<&'static str> {
        match self {
            Self::All | Self::Vanilla => None,
            Self::Fabric => Some("fabric"),
            Self::Quilt => Some("quilt"),
            Self::NeoForge => Some("neoforge"),
            Self::Forge => Some("forge"),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::All => strings::all(),
            _ => strings::loader_name(self.id()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Recent,
    Name,
    Time,
    Version,
}

impl Sort {
    const ALL: [Self; 4] = [Self::Recent, Self::Name, Self::Time, Self::Version];
}

impl std::fmt::Display for Sort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Recent => strings::sort_recent(),
            Self::Name => strings::sort_name(),
            Self::Time => strings::sort_time(),
            Self::Version => strings::sort_version(),
        })
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, u64, Outcome<Vec<Row>>),
    Reload,
    Find(String),
    Loader(Loader),
    Sort(Sort),
    View(LibraryView),
    ClearFilter,
    Go(Route),
    Menu(Row, Place),
    CloseMenu,
    Details(Row),
    CloseDetails,
    /// Whether offline.
    Play(Row, bool),
    Stop(Row),
    Open(PathBuf),
    Path(Act),
    AskDelete(Row),
    Delete(Row),
    AskForget(Row),
    Forget(Row),
    AskFolder,
    Picked(crate::gui::pick::Picked),
    Folder(String),
    AddFolder,
    CloseFolder,
}

/// Reads everything; to be called in the background.
fn load(env: &Env, asked: u64) -> Task<Message> {
    let instances = env.instances();
    let only_instances = env.fixed.is_some();
    Task::future(async move {
        let read = move || library::rows(&instances()?, Vec::new(), only_instances);
        let rows = tokio::task::spawn_blocking(read)
            .await
            .unwrap_or_else(|_| Err(strings::internal_error().into()));
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |d| d.as_secs());
        let rows = rows.map(|rows| rows.into_iter().map(Arc::new).collect());
        Message::Loaded(asked, now, rows.map_err(|e| clean(&e)))
    })
}

fn key(row: &LibraryRow) -> String {
    match row.target.kind {
        TargetKind::Version => Spec::version_key(&row.target.name),
        _ => Spec::instance_key(&row.target.name),
    }
}

impl Library {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        Do::Run(load(env, self.asked)).into()
    }

    /// The rows of a kind that the filter lets through, in the chosen order.
    fn shown(&self, kind: TargetKind) -> Vec<&Row> {
        let find = self.find.to_lowercase();
        let words: Vec<&str> = find.split_whitespace().collect();
        let fits = |row: &&Row| {
            let target = &row.target;
            let loader = match self.loader {
                Loader::All => true,
                // What a folder or version runs with is chosen at its start
                Loader::Vanilla => target.loader.is_none() && !row.broken,
                other => target.loader == other.id(),
            };
            let version = target.version.as_deref().unwrap_or_default();
            let text = format!(
                "{} {version} {}",
                target.name,
                strings::loader_name(target.loader)
            );
            let text = text.to_lowercase();
            target.kind == kind && loader && words.iter().all(|word| text.contains(word))
        };
        let mut rows: Vec<&Row> = self.rows.iter().filter(fits).collect();
        if kind == TargetKind::Instance {
            use std::cmp::Reverse;
            let version =
                |row: &&Row| versions::numbers(row.target.version.as_deref().unwrap_or_default());
            match self.sort {
                Sort::Recent => rows.sort_by_key(|row| Reverse(row.last_played)),
                Sort::Name => rows.sort_by_key(|row| row.target.name.to_lowercase()),
                Sort::Time => rows.sort_by_key(|row| Reverse(row.seconds)),
                Sort::Version => rows.sort_by_key(|row| Reverse(version(row))),
            }
        }
        rows
    }

    fn played(&self, row: &LibraryRow) -> String {
        row.last_played
            .map_or_else(|| strings::never().into(), |at| strings::ago(self.now, at))
    }

    fn add_folder(&mut self, env: &Env) -> Effect<Message> {
        let text = self.folder.clone().unwrap_or_default();
        let text = text.trim();
        let path = musutils::fs::expand(text);
        let known = |row: &Row| row.target.kind == TargetKind::Directory && row.target.dir == path;
        self.folder_error = if text.is_empty() {
            Some(strings::folder_none())
        } else if !super::is_full(text) {
            Some(strings::folder_relative())
        } else if self.rows.iter().any(known) {
            Some(strings::folder_known())
        } else {
            None
        };
        if self.folder_error.is_some() || env.fixed.is_some() {
            return Effect::none();
        }
        self.folder = None;
        let title = strings::adding(&clean(&file_name(&path)));
        let work = move || library::add(&path);
        Do::Start(Job::files(title, Changed::Library, work)).into()
    }
}

impl Page for Library {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        self.menu = None;
        self.drawer = None;
        self.folder = None;
        self.load(env)
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.load(env),
            Changed::Servers => Effect::none(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, ..) if asked != self.asked => {}
            Message::Loaded(_, now, Ok(rows)) => {
                (self.rows, self.now) = (rows, now);
                (self.loaded, self.error) = (true, None);
                let icons = self.rows.iter().filter_map(|row| row.icon.clone());
                return Effect(icons.map(Do::Image).collect());
            }
            Message::Loaded(_, _, Err(e)) => (self.loaded, self.error) = (true, Some(e)),
            Message::Reload => {
                (self.loaded, self.error) = (false, None);
                return Effect::from(Do::ForgetImages).and(Do::Run(load(env, {
                    self.asked += 1;
                    self.asked
                })));
            }
            Message::Find(text) => self.find = text,
            Message::Loader(loader) => self.loader = loader,
            Message::Sort(sort) => self.sort = sort,
            Message::View(view) => return Do::Set(Change::LibraryView(view)).into(),
            Message::ClearFilter => {
                self.find.clear();
                self.loader = Loader::All;
            }
            Message::Go(route) => return Do::Go(route).into(),
            Message::Menu(row, place) => self.menu = Some((row, place)),
            Message::CloseMenu => self.menu = None,
            Message::Details(row) => self.drawer = Some(row),
            Message::CloseDetails => self.drawer = None,
            Message::Play(row, offline) => {
                self.drawer = None;
                let target = &row.target;
                return Do::Play(match target.kind {
                    TargetKind::Version => Spec::version(&target.name),
                    _ => Spec::instance(&target.name, about(&row), offline),
                })
                .into();
            }
            Message::Stop(row) => return Do::StopGame(key(&row)).into(),
            Message::Path(act) => {
                self.menu = None;
                return act.effect();
            }
            Message::Open(path) => return Do::Open(path).into(),
            Message::AskDelete(row) => {
                if env.games.is_active(&key(&row)) {
                    return Effect::toast(Kind::Warning, strings::delete_running());
                }
                let name = sanitize(&row.target.name);
                return Do::Confirm(Confirm {
                    title: strings::delete_what(&name),
                    text: strings::delete_text().into(),
                    button: strings::delete_instance(),
                    danger: true,
                    word: Some(name),
                    yes: Message::Delete(row),
                })
                .into();
            }
            Message::Delete(row) => {
                let (name, instances) = (row.target.name.clone(), env.instances());
                let shown = sanitize(&name);
                let work = move || {
                    let deleted = instances()?.delete(&name);
                    deleted.map_err(crate::shared::error)?;
                    Ok(strings::deleted(&sanitize(&name)))
                };
                let job =
                    Job::files(strings::deleting(&shown), Changed::Library, work).holds(key(&row));
                return Do::Start(job).into();
            }
            Message::AskForget(row) => {
                return Do::Confirm(Confirm {
                    title: strings::forget_what(&folder_name(&row)),
                    text: strings::forget_text().into(),
                    button: strings::remove(),
                    danger: false,
                    word: None,
                    yes: Message::Forget(row),
                })
                .into();
            }
            Message::Forget(row) => {
                let title = strings::forgetting(&folder_name(&row));
                let work = move || library::forget(&row.target.dir);
                return Do::Start(Job::files(title, Changed::Library, work)).into();
            }
            Message::AskFolder => {
                self.folder = Some(String::new());
                self.folder_error = None;
                self.folder = None;
                return pick::ask(env, Ask::folder(strings::folder_title()), Message::Picked);
            }
            Message::Picked(Ok(Some(path))) => {
                self.folder = Some(path.display().to_string());
                return self.add_folder(env);
            }
            Message::Picked(Ok(None)) => {}
            // Without a picker the path is typed
            Message::Picked(Err(NoPicker)) => {
                self.folder = Some(String::new());
                let focus = iced::widget::operation::focus(Id::new(FOLDER));
                return Effect::from(Do::Run(focus))
                    .and_all(Effect::toast(Kind::Warning, paths::no_picker()));
            }
            Message::Folder(text) => {
                self.folder = Some(text);
                self.folder_error = None;
            }
            Message::AddFolder => return self.add_folder(env),
            Message::CloseFolder => self.folder = None,
        }
        Effect::none()
    }

    fn key(&mut self, key: &Key, env: &Env) -> Effect<Message> {
        match key.as_ref() {
            Key::Character("/") => Do::Run(iced::widget::operation::focus(Id::new(FIND))).into(),
            Key::Character("n") => Do::Go(Route::InstanceNew).into(),
            Key::Character("a") => self.update(Message::AskFolder, env),
            Key::Character("r") => self.update(Message::Reload, env),
            _ => Effect::none(),
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        Header {
            actions: vec![
                text_button(ui, strings::add_folder())
                    .icon(Icon::Folder)
                    .ghost()
                    .on_press(Message::AskFolder)
                    .into(),
                text_button(ui, strings::import())
                    .icon(Icon::Import)
                    .on_press(Message::Go(Route::InstanceImport))
                    .into(),
                text_button(ui, strings::new_instance())
                    .icon(Icon::Plus)
                    .primary()
                    .on_press(Message::Go(Route::InstanceNew))
                    .into(),
            ],
            toolbar: Some(self.toolbar(env)),
            ..Header::new(Section::Library.title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if let Some(error) = &self.error {
            let buttons = vec![
                text_button(ui, strings::try_again())
                    .icon(Icon::Refresh)
                    .on_press(Message::Reload)
                    .into(),
                text_button(ui, strings::open_settings())
                    .on_press(Message::Go(Route::Section(Section::Settings)))
                    .into(),
            ];
            return feedback::failed(ui, strings::library_failed(), error, buttons);
        }
        if !self.loaded {
            return feedback::loading_tiles(ui, columns(ui, TILE), 6);
        }
        if self.rows.is_empty() {
            return empty(env);
        }
        let instances = self.shown(TargetKind::Instance);
        let folders = self.shown(TargetKind::Directory);
        let versions = self.shown(TargetKind::Version);
        if instances.is_empty() && folders.is_empty() && versions.is_empty() {
            let clear = text_button(ui, strings::clear_filter())
                .small()
                .on_press(Message::ClearFilter);
            return row![ui.muted(strings::nothing_matches()), clear]
                .spacing(8)
                .align_y(Center)
                .into();
        }
        let count = instances.len();
        let content = if instances.is_empty() {
            ui.muted(strings::no_instance_matches()).into()
        } else if env.prefs.library_view == LibraryView::Grid {
            let all = instances.into_iter().map(|row| self.tile(env, row));
            tiles(ui, columns(ui, TILE), all)
        } else {
            self.table(env, instances)
        };
        column![
            section(ui, strings::instances(), Some(count), None, content),
            (!folders.is_empty()).then(|| {
                let rows = folders.into_iter().map(|row| self.folder(env, row));
                section(ui, strings::folders(), None, None, list(ui, rows))
            }),
            (!versions.is_empty()).then(|| {
                let rows = versions.into_iter().map(|row| self.version(env, row));
                let content = column![ui.muted(strings::installed_text()), list(ui, rows)];
                let versions = Message::Go(Route::Section(Section::Versions));
                let manage = link(
                    ui,
                    strings::manage_versions(),
                    ui.md(),
                    ui.c.accent_text,
                    versions,
                );
                section(
                    ui,
                    strings::installed(),
                    None,
                    Some(manage),
                    content.spacing(8),
                )
            }),
        ]
        .spacing(48)
        .into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        if let Some(path) = &self.folder {
            let wrong = self.folder_error;
            let field = input::field(
                ui,
                FOLDER,
                strings::folder_example(),
                path,
                wrong.is_some(),
                Message::Folder,
            );
            return Some(dialog::form(
                ui,
                strings::folder_title(),
                (strings::folder(), field.font(ui.fonts.mono)),
                strings::folder_help(),
                wrong,
                (strings::add_folder(), Message::AddFolder),
                Message::CloseFolder,
            ));
        }
        self.drawer.as_ref().map(|row| details(env, row))
    }
}

// Drawing

const FIND: &str = "library-find";
const FOLDER: &str = "library-folder";
/// The least width of a tile.
const TILE: f32 = 288.0;

/// The version and what is on top of it.
fn about(row: &LibraryRow) -> String {
    let version = row.target.version.as_deref().map(sanitize);
    let mut text = version.unwrap_or_else(|| strings::nothing().into());
    text.push_str(" · ");
    text.push_str(strings::loader_name(row.target.loader));
    text
}

/// Settings that cannot be read say why.
fn problem(row: &LibraryRow) -> &str {
    let problem = row.details.iter().find(|(name, _)| *name == "Problem");
    problem.map_or("", |(_, text)| text.as_str())
}

fn folder_name(row: &LibraryRow) -> String {
    sanitize(&file_name(&row.target.dir))
}

fn icon_of<'a>(env: &'a Env, row: &LibraryRow) -> &'a Picture {
    let own = row.icon.as_ref().and_then(|source| env.images.get(source));
    own.unwrap_or_else(|| block(if row.broken { "unknown" } else { "grass" }))
}

fn empty(env: &Env) -> Element<'_, Message> {
    let ui = &env.ui;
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
        text_button(ui, strings::find_packs())
            .icon(Icon::Compass)
            .on_press(Message::Go(Route::Find {
                site: Site::Modrinth,
                into: None,
                kind: rmlib::extra::modrinth::ProjectType::Modpack,
            }))
            .into(),
    ];
    let (title, text) = (strings::library_empty(), strings::library_empty_text());
    feedback::empty(ui, block("chest"), title, text, buttons)
}

impl Library {
    fn toolbar<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let find = input::search(
            ui,
            FIND,
            strings::library_find(),
            &self.find,
            288.0,
            Message::Find,
        );
        let loaders = Loader::ALL.map(|loader| (loader, Segment::Word(loader.word())));
        let loaders = segments(ui, loaders, self.loader, Message::Loader);
        let sort = select(ui, Sort::ALL.to_vec(), Some(self.sort), Message::Sort);
        let views = [
            (
                LibraryView::Grid,
                Segment::Icon(Icon::Grid, strings::grid()),
            ),
            (
                LibraryView::List,
                Segment::Icon(Icon::List, strings::list()),
            ),
        ];
        let views = segments(ui, views, env.prefs.library_view, Message::View);
        let reload = icon_button(ui, Icon::Refresh, strings::reload(), false, Message::Reload);
        let left = row![find, loaders].spacing(8).align_y(Center);
        let right = row![sort, views, reload].spacing(8).align_y(Center);
        if ui.page_width() < (28.0 * ui.size.control).max(1010.0) {
            column![left, right].spacing(8).into()
        } else {
            row![left, space().width(Fill), right]
                .align_y(Center)
                .into()
        }
    }

    fn play<'a>(&self, env: &'a Env, row: &'a Row) -> Element<'a, Message> {
        if env.games.is_active(&key(row)) {
            play_button(&env.ui, true, strings::stop(), Message::Stop(row.clone()))
        } else {
            let play = Message::Play(row.clone(), false);
            play_button(&env.ui, false, strings::play(), play)
        }
    }

    /// The menu of `row`, if it is open at this place.
    fn menu_at<'a>(
        &self,
        env: &'a Env,
        row: &'a Row,
        pointer: bool,
    ) -> Option<Element<'a, Message>> {
        let (of, place) = self.menu.as_ref()?;
        let here = Arc::ptr_eq(of, row) && pointer == (*place == Place::Pointer);
        here.then(|| {
            let items = match row.target.kind {
                TargetKind::Version => version_menu(row),
                _ => instance_menu(env, row),
            };
            menu(&env.ui, items)
        })
    }

    /// The button with the menu of `row`.
    fn more<'a>(&self, env: &'a Env, row: &'a Row) -> Element<'a, Message> {
        let open = Message::Menu(row.clone(), Place::End);
        let button = icon_button(&env.ui, Icon::More, strings::more(), true, open);
        let menu = self.menu_at(env, row, false);
        popup(button, menu, Place::End, Message::CloseMenu).into()
    }

    /// Opens the menu with the right button as well.
    fn with_menu<'a>(
        &self,
        env: &'a Env,
        row: &'a Row,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let menu = self.menu_at(env, row, true);
        popup(content, menu, Place::Pointer, Message::CloseMenu)
            .on_context(Message::Menu(row.clone(), Place::Pointer))
            .into()
    }

    fn tile<'a>(&self, env: &'a Env, row: &'a Row) -> Element<'a, Message> {
        let ui = &env.ui;
        let name = clamp(ui, sanitize(&row.target.name), 2)
            .font(ui.fonts.bold)
            .tight();
        let line = |text: String| clamp(ui, text, 1).size(ui.sm()).color(ui.c.text_muted);
        let (body, actions) = if row.broken {
            let body = column![
                name,
                badge(
                    ui,
                    Some(ui.c.error),
                    Some(Icon::Error),
                    strings::unreadable()
                ),
                line(problem(row).to_string())
            ];
            let open = Message::Open(row.target.dir.clone());
            let folder = icon_button(ui, Icon::Folder, strings::open_folder(), true, open);
            let copy = Message::Path(Act::Copy(row.target.dir.clone()));
            let copy = icon_button(ui, Icon::Copy, paths::copy(), true, copy);
            (body, column![folder, copy])
        } else {
            let mut about = about(row);
            if !row.pack.is_empty() {
                about.push_str(strings::is_pack());
            }
            let last = if env.games.is_active(&key(row)) {
                line(strings::game_running().into()).color(ui.c.success.text)
            } else if row.seconds == 0 {
                line(self.played(row))
            } else {
                let time = strings::hours(row.seconds);
                line(format!("{} · {time}", self.played(row)))
            };
            let body = column![name, unfinished(env, row), line(about), last];
            (body, column![self.play(env, row), self.more(env, row)])
        };
        let content = row![
            slot(ui, 64.0, picture(icon_of(env, row), 64.0)),
            body.spacing(1).width(Fill),
            actions.spacing(4).align_x(Center)
        ]
        .spacing(12)
        .align_y(Center);
        let open = (!row.broken).then(|| Message::Go(instance(row, InstanceTab::Overview)));
        let tile = surface(
            ui,
            container(content).width(Fill).align_y(Center),
            Some(ui.c.raised),
            ui.size.radius_large(),
            open,
        )
        .padding(12);
        self.with_menu(env, row, tile)
    }

    fn table<'a>(&self, env: &'a Env, rows: Vec<&'a Row>) -> Element<'a, Message> {
        let ui = &env.ui;
        let wide = ui.page_width() > 736.0;
        let line = move |cells: [Element<'a, Message>; 6]| {
            let [name, version, loader, played, time, actions] = cells;
            let cell = |content, part| container(content).width(FillPortion(part));
            row![
                cell(name, 45),
                cell(version, 13),
                wide.then(|| cell(loader, 12)),
                cell(played, 15),
                wide.then(|| cell(time, 8).align_right(FillPortion(8))),
                container(actions)
                    .align_right(Length::Fixed(ui.size.control + ui.size.control_small + 4.0))
            ]
            .spacing(12)
            .align_y(Center)
        };
        let head = |word| {
            ui.sized(word, ui.sm())
                .font(ui.fonts.medium)
                .color(ui.c.text_quiet)
                .into()
        };
        let head = line([
            head(strings::column_name()),
            head(strings::column_version()),
            head(strings::column_loader()),
            head(strings::column_played()),
            head(strings::column_time()),
            space().into(),
        ]);
        let head = container(head).padding([8, 12]).into();
        let rows = rows.into_iter().map(|row| {
            let broken = row.broken.then(|| {
                let mark = Some(ui.c.error);
                badge(ui, mark, Some(Icon::Error), strings::unreadable())
            });
            let name = clamp(ui, sanitize(&row.target.name), 1).font(ui.fonts.medium);
            let name = row![
                slot(ui, 36.0, picture(icon_of(env, row), 36.0)),
                column![name, broken, unfinished(env, row)].spacing(2)
            ]
            .spacing(12)
            .align_y(Center);
            let text = |text: String| clamp(ui, text, 1).into();
            let nothing = || strings::nothing().to_string();
            let version = row.target.version.as_deref().map(sanitize);
            let actions = if row.broken {
                let open = Message::Open(row.target.dir.clone());
                icon_button(ui, Icon::Folder, strings::open_folder(), true, open)
            } else {
                row![self.play(env, row), self.more(env, row)]
                    .spacing(4)
                    .align_y(Center)
                    .into()
            };
            let content = line([
                name.into(),
                text(version.unwrap_or_else(nothing)),
                text(if row.broken {
                    nothing()
                } else {
                    strings::loader_name(row.target.loader).into()
                }),
                text(if row.broken {
                    nothing()
                } else {
                    self.played(row)
                }),
                ui.text(strings::hours(row.seconds)).into(),
                actions,
            ]);
            let open = (!row.broken).then(|| Message::Go(instance(row, InstanceTab::Overview)));
            let content = surface(ui, content, None, 0.0, open).padding([ui.size.row_y, 12.0]);
            self.with_menu(env, row, content)
        });
        list(ui, std::iter::once(head).chain(rows))
    }

    fn folder<'a>(&self, env: &'a Env, row: &'a Row) -> Element<'a, Message> {
        let ui = &env.ui;
        let usual = row.target.dir == library::usual();
        let mark = if row.broken {
            let tone = Some(ui.c.warning);
            Some(badge(ui, tone, None, strings::folder_missing()))
        } else {
            usual.then(|| badge(ui, None, None, strings::found()))
        };
        let title = row![
            clamp(ui, folder_name(row), 1)
                .font(ui.fonts.medium)
                .shrink(),
            mark
        ]
        .spacing(8)
        .align_y(Center);
        let path = clamp(ui, row.target.name.as_str(), 1)
            .size(ui.sm() * 0.94)
            .font(ui.fonts.mono)
            .color(ui.c.text_muted);
        let launch = Route::Launch(row.target.dir.display().to_string());
        let play = text_button(ui, strings::play_with())
            .small()
            .on_press_maybe((!row.broken).then_some(Message::Go(launch)));
        let details = Message::Details(row.clone());
        let details = icon_button(ui, Icon::Info, strings::details(), true, details);
        let place = Act::Open(row.target.dir.clone());
        let place = path::small(ui, place, Message::Path);
        let remove = (!usual).then(|| {
            let ask = Message::AskForget(row.clone());
            icon_button(ui, Icon::Close, strings::forget_folder(), true, ask)
        });
        let mark = icon(Icon::Folder, 18.0, ui.c.text_muted).into();
        let actions = row![play, details, place, remove]
            .spacing(8)
            .align_y(Center);
        item(env, mark, column![title, path], actions.into())
    }

    fn version<'a>(&self, env: &'a Env, row: &'a Row) -> Element<'a, Message> {
        let ui = &env.ui;
        let title = clamp(ui, sanitize(&row.target.name), 1).font(ui.fonts.medium);
        let loaders = row.details.iter().find(|(name, _)| *name == "Loaders");
        let loaders = loaders.map(|(_, text)| ui.small(text.as_str()));
        let actions = row![self.play(env, row), self.more(env, row)]
            .spacing(8)
            .align_y(Center);
        let mark = picture(block("grass"), 36.0);
        let content = item(env, mark, column![title, loaders], actions.into());
        self.with_menu(env, row, content)
    }
}

fn unfinished<'a>(env: &'a Env, row: &Row) -> Option<Element<'a, Message>> {
    let mark = Some(env.ui.c.warning);
    let word = crate::gui::strings::curseforge::unfinished();
    (row.waits > 0).then(|| badge(&env.ui, mark, Some(Icon::Warning), word))
}

/// A row with a picture, words and buttons.
fn item<'a>(
    env: &'a Env,
    mark: Element<'a, Message>,
    words: iced::widget::Column<'a, Message>,
    actions: Element<'a, Message>,
) -> Element<'a, Message> {
    let ui = &env.ui;
    container(
        row![slot(ui, 36.0, mark), words.width(Fill), actions]
            .spacing(12)
            .align_y(Center),
    )
    .padding([ui.size.row_y, 8.0])
    .into()
}

fn instance(row: &LibraryRow, tab: InstanceTab) -> Route {
    Route::Instance {
        name: row.target.name.clone(),
        tab,
    }
}

fn instance_menu<'a>(env: &Env, row: &Row) -> Vec<Item<'a, Message>> {
    let open = Item::Do(
        Icon::Folder,
        strings::open_folder(),
        Message::Open(row.target.dir.clone()),
    );
    let copy = Item::Do(
        Icon::Copy,
        paths::copy(),
        Message::Path(Act::Copy(row.target.dir.clone())),
    );
    let delete = Item::Danger(
        Icon::Trash,
        strings::delete(),
        Message::AskDelete(row.clone()),
    );
    if row.broken {
        return vec![open, copy, Item::Line, delete];
    }
    let go = |shape, word, tab| Item::Do(shape, word, Message::Go(instance(row, tab)));
    let key = key(row);
    let mut items = if env.games.is_active(&key) {
        vec![Item::Do(
            Icon::Stop,
            strings::stop(),
            Message::Stop(row.clone()),
        )]
    } else {
        vec![
            Item::Do(
                Icon::Play,
                strings::play(),
                Message::Play(row.clone(), false),
            ),
            Item::Do(
                Icon::Offline,
                strings::play_offline(),
                Message::Play(row.clone(), true),
            ),
            Item::Do(
                Icon::Sliders,
                strings::play_options(),
                Message::Go(Route::Launch(row.target.name.clone())),
            ),
        ]
    };
    if env.games.get(&key).is_some() {
        let log = Message::Go(Route::Game(key));
        items.push(Item::Do(Icon::Log, strings::show_log(), log));
    }
    items.push(Item::Line);
    if row.waits > 0 {
        let word = crate::gui::strings::curseforge::finish();
        items.push(go(Icon::Download, word, InstanceTab::Overview));
    }
    items.extend([
        Item::Do(
            Icon::Info,
            strings::details(),
            Message::Details(row.clone()),
        ),
        go(Icon::Mod, strings::contents(), InstanceTab::Mods),
        go(Icon::Edit, strings::edit_settings(), InstanceTab::Settings),
        go(Icon::Snapshot, strings::snapshots(), InstanceTab::Snapshots),
        open,
        copy,
        Item::Line,
        delete,
    ]);
    items
}

fn version_menu<'a>(row: &Row) -> Vec<Item<'a, Message>> {
    // Told from an instance of the same name, which cannot hold a colon
    let launch = Route::Launch(format!("version:{}", row.target.name));
    vec![
        Item::Do(
            Icon::Play,
            strings::play(),
            Message::Play(row.clone(), false),
        ),
        Item::Do(Icon::Sliders, strings::play_options(), Message::Go(launch)),
        Item::Do(
            Icon::Info,
            strings::details(),
            Message::Details(row.clone()),
        ),
    ]
}

fn details<'a>(env: &'a Env, row: &'a Row) -> Dialog<'a, Message> {
    let ui = &env.ui;
    // The settings of a folder without any tell about keys of the terminal
    let useful = |(name, _): &&(&'static str, String)| *name != "Settings";
    let rows = row.details.iter().filter(useful);
    let rows = rows.map(|(name, value)| {
        let value = crate::gui::strings::shared::value(name, value);
        (crate::gui::strings::shared::label(name), value)
    });
    let (title, buttons) = match row.target.kind {
        TargetKind::Directory => {
            let launch = Route::Launch(row.target.dir.display().to_string());
            let play = text_button(ui, strings::play_with())
                .primary()
                .on_press_maybe((!row.broken).then_some(Message::Go(launch)));
            (folder_name(row), vec![play.into()])
        }
        kind => {
            let play = text_button(ui, strings::play())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::Play(row.clone(), false));
            let mut buttons = vec![play.into()];
            if kind == TargetKind::Instance {
                let open = text_button(ui, strings::open_instance())
                    .on_press(Message::Go(instance(row, InstanceTab::Overview)));
                buttons.insert(0, open.into());
            }
            (sanitize(&row.target.name), buttons)
        }
    };
    Dialog {
        title,
        body: properties(ui, rows),
        buttons,
        close: Message::CloseDetails,
        drawer: true,
    }
}

#[cfg(test)]
impl Library {
    /// As if this had been read, `now` seconds after 1970.
    pub fn show(&mut self, now: u64, rows: Outcome<Vec<LibraryRow>>, env: &Env) -> Effect<Message> {
        let rows = rows.map(|rows| rows.into_iter().map(Arc::new).collect());
        self.update(Message::Loaded(self.asked, now, rows), env)
    }

    pub fn names(&self) -> Vec<&str> {
        let rows = self.shown(TargetKind::Instance);
        rows.into_iter().map(|r| r.target.name.as_str()).collect()
    }

    pub fn row(&self, name: &str) -> Arc<LibraryRow> {
        let row = self.rows.iter().find(|r| r.target.name == name);
        row.expect("a row of this name").clone()
    }
}
