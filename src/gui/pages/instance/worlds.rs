//! The tabs Worlds, Servers and Screenshots.

use std::collections::HashSet;
use std::path::PathBuf;

use iced::widget::{column, container, image, row, space};
use iced::{Center, ContentFit, Fill};
use rmlib::extra::resman::servers::Servers;
use rmlib::extra::resman::worlds::{
    BackupInfo, BackupOptions, BackupReason, RestoreOptions, Worlds,
};

use super::friends;
use super::load::{Data, Row, World};
use super::{InstancePage, Message as Page, Open, PART, bar, form, more, unreadable};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::Env;
use crate::gui::route::InstanceTab;
use crate::gui::strings::size;
use crate::gui::strings::{self, instance as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, link, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{columns, list};
use crate::gui::widgets::dialog::{Confirm, Dialog};
use crate::gui::widgets::feedback;
use crate::gui::widgets::input::{self, Segment, check, labelled, segments};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::tiles::tiles;
use crate::gui::widgets::{Element, icon, picture, slot};
use crate::shared::content::{self, ServerRow};
use crate::shared::images::Source;
use crate::shared::text::{clean, sanitize};
use crate::shared::{date_of, error, versions};

const KEEP: &str = "instance-backup-keep";
const SERVER_NAME: &str = "instance-server-name";
const SERVER_ADDRESS: &str = "instance-server-address";
/// Screenshots shown at once.
const SHOTS: usize = 24;

#[derive(Default)]
pub struct State {
    /// The worlds whose backups are shown.
    open: HashSet<String>,
    /// Screenshots drawn above [`SHOTS`], and servers above [`PART`].
    shots: usize,
    servers: usize,
}

impl State {
    pub(super) fn reset(&mut self) {
        (self.shots, self.servers) = (0, 0);
    }

    pub(super) fn server_pictures(&self, data: &Data) -> Vec<Source> {
        let rows = data.servers.iter().flatten().take(PART + self.servers);
        rows.filter_map(|row| row.icon.clone()).collect()
    }

    pub(super) fn shot_pictures(&self, data: &Data) -> Vec<Source> {
        let rows = data.screenshots.iter().flatten().take(SHOTS + self.shots);
        rows.map(|row| Source::Screenshot(row.path.clone()))
            .collect()
    }
}

pub(super) fn world_pictures(data: &Data) -> Vec<Source> {
    let worlds = data.worlds.iter().flatten();
    let paths = worlds.filter_map(|w| w.path.as_ref());
    paths
        .map(|path| Source::File(path.join("icon.png")))
        .collect()
}

#[derive(Debug)]
pub(super) enum Dialogs {
    Backup {
        /// Absent for all worlds.
        world: Option<String>,
        keep: String,
        force: bool,
        wrong: Option<&'static str>,
    },
    Restore {
        world: String,
        backup: String,
        size: u64,
        /// As another world, of this name.
        copy: bool,
        name: String,
        force: bool,
        wrong: Option<&'static str>,
    },
    AddServer {
        name: String,
        address: String,
        wrong: Option<&'static str>,
    },
}

#[derive(Clone, Debug)]
pub enum Message {
    Backups(String),
    AskBackup(Option<String>),
    Keep(String),
    Force(bool),
    Backup,
    /// The world, the backup and its size.
    AskRestore(String, String, u64),
    AsCopy(bool),
    NewName(String),
    Restore,
    AskServer,
    ServerName(String),
    ServerAddress(String),
    AddServer,
    AskRemoveServer(ServerRow),
    RemoveServer(ServerRow),
    MoreServers,
    OpenShot(PathBuf),
    AskDeleteShot(String),
    DeleteShot(String),
    MoreShots,
}

/// `host`, `host:port` or `[IPv6]:port`.
fn address_fits(address: &str) -> bool {
    let (host, port) = if let Some(rest) = address.strip_prefix('[') {
        let Some((host, rest)) = rest.split_once(']') else {
            return false;
        };
        (
            host,
            rest.strip_prefix(':').or(rest.is_empty().then_some("1")),
        )
    } else {
        match address.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (address, Some("1")),
        }
    };
    !host.is_empty()
        && !host.contains(|c: char| c.is_whitespace() || c == '/')
        && port.is_some_and(|p| p.parse::<u16>().is_ok_and(|p| p > 0))
}

/// Versions from 1.20 open a world at the start.
fn quick_play(version: &str) -> bool {
    !version.starts_with(['a', 'b']) && versions::numbers(version).0 >= versions::numbers("1.20").0
}

impl InstancePage {
    pub(super) fn worlds_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::Backups(world) => {
                if !self.worlds.open.remove(&world) {
                    self.worlds.open.insert(world);
                }
            }
            Message::AskBackup(world) => {
                self.open = Some(Open::Worlds(Dialogs::Backup {
                    world,
                    keep: String::new(),
                    force: false,
                    wrong: None,
                }));
                return Self::focus(KEEP);
            }
            Message::Keep(text) => {
                if let Some(Open::Worlds(Dialogs::Backup { keep, wrong, .. })) = &mut self.open {
                    (*keep, *wrong) = (text, None);
                }
            }
            Message::Force(on) => {
                if let Some(Open::Worlds(
                    Dialogs::Backup { force, .. } | Dialogs::Restore { force, .. },
                )) = &mut self.open
                {
                    *force = on;
                }
            }
            Message::Backup => return self.back_up(env),
            Message::AskRestore(world, backup, bytes) => {
                let name = words::world_restored(&world);
                let gone = self.data.as_ref().is_some_and(|data| {
                    let mut worlds = data.worlds.iter().flatten();
                    worlds.any(|w| w.name == world && w.path.is_none())
                });
                self.open = Some(Open::Worlds(Dialogs::Restore {
                    world,
                    backup,
                    size: bytes,
                    copy: false,
                    name: if gone { String::new() } else { name },
                    force: false,
                    wrong: None,
                }));
            }
            Message::AsCopy(on) => {
                if let Some(Open::Worlds(Dialogs::Restore { copy, wrong, .. })) = &mut self.open {
                    (*copy, *wrong) = (on, None);
                }
            }
            Message::NewName(text) => {
                if let Some(Open::Worlds(Dialogs::Restore { name, wrong, .. })) = &mut self.open {
                    (*name, *wrong) = (text, None);
                }
            }
            Message::Restore => return self.restore(env),
            Message::AskServer => {
                if let Some(refused) = self.refused(env) {
                    return refused;
                }
                self.open = Some(Open::Worlds(Dialogs::AddServer {
                    name: String::new(),
                    address: String::new(),
                    wrong: None,
                }));
                return Self::focus(SERVER_NAME);
            }
            Message::ServerName(text) => {
                if let Some(Open::Worlds(Dialogs::AddServer { name, wrong, .. })) = &mut self.open {
                    (*name, *wrong) = (text, None);
                }
            }
            Message::ServerAddress(text) => {
                if let Some(Open::Worlds(Dialogs::AddServer { address, wrong, .. })) =
                    &mut self.open
                {
                    (*address, *wrong) = (text, None);
                }
            }
            Message::AddServer => return self.add_server(env),
            Message::AskRemoveServer(server) => {
                if let Some(refused) = self.refused(env) {
                    return refused;
                }
                return Do::Confirm(Confirm {
                    title: words::remove_what(&sanitize(&server.name)),
                    text: words::remove_server_text().into(),
                    button: words::remove(),
                    danger: true,
                    word: None,
                    yes: Page::Worlds(Message::RemoveServer(server)),
                })
                .into();
            }
            Message::RemoveServer(server) => {
                let Some(dir) = self.data.as_ref().map(|d| d.instance.dir.clone()) else {
                    return Effect::none();
                };
                let title = format!("{} {}", words::remove(), sanitize(&server.name));
                return self.job(env, title, move |_| content::remove_server(&dir, &server));
            }
            Message::MoreServers => {
                self.worlds.servers += PART;
                return self.pictures();
            }
            Message::OpenShot(path) => return Do::Open(path).into(),
            Message::AskDeleteShot(name) => {
                return Do::Confirm(Confirm {
                    title: words::delete_shot_title().into(),
                    text: clean(&name),
                    button: words::delete_word(),
                    danger: true,
                    word: None,
                    yes: Page::Worlds(Message::DeleteShot(name)),
                })
                .into();
            }
            Message::DeleteShot(name) => {
                let Some(dir) = self.data.as_ref().map(|d| d.instance.dir.clone()) else {
                    return Effect::none();
                };
                let work = move || content::delete(&dir, &name);
                let job = Job::files(words::delete_shot(), Changed::Library, work);
                return Do::Start(job).into();
            }
            Message::MoreShots => {
                self.worlds.shots += SHOTS;
                return self.pictures();
            }
        }
        Effect::none()
    }

    fn back_up(&mut self, env: &Env) -> Effect<Page> {
        let running = self.running(env);
        let Some(data) = &self.data else {
            return Effect::none();
        };
        let Some(Open::Worlds(Dialogs::Backup {
            world,
            keep,
            force,
            wrong,
        })) = &mut self.open
        else {
            return Effect::none();
        };
        let keep = match keep.trim() {
            "" => None,
            text => match text.parse::<u32>() {
                Ok(n) if n > 0 => Some(n),
                _ => {
                    *wrong = Some(words::keep_wrong());
                    return Effect::none();
                }
            },
        };
        let force = *force;
        if running && !force {
            return self.refused(env).unwrap_or_else(Effect::none);
        }
        let dir = data.instance.dir.clone();
        let names: Vec<String> = match world {
            Some(world) => vec![world.clone()],
            None => {
                let worlds = data.worlds.iter().flatten();
                let there = worlds.filter(|w| w.path.is_some());
                there.map(|w| w.name.clone()).collect()
            }
        };
        let title = match &names[..] {
            [one] => format!("{} {}", words::back_up(), sanitize(one)),
            _ => words::back_up_all().into(),
        };
        self.open = None;
        let work = move || {
            let worlds = Worlds::at(&dir);
            let mut options = BackupOptions::default();
            options.force = force;
            for name in &names {
                worlds.backup(name, &options).map_err(error)?;
                if let Some(keep) = keep {
                    worlds.rotate(name, keep, None).map_err(error)?;
                }
            }
            Ok(match &names[..] {
                [one] => words::backed_up_one(&sanitize(one)),
                all => words::backed_up_many(all.len()),
            })
        };
        Do::Start(Job::files(title, Changed::Library, work).holds(self.game_key())).into()
    }

    fn restore(&mut self, env: &Env) -> Effect<Page> {
        let running = self.running(env);
        let Some(data) = &self.data else {
            return Effect::none();
        };
        let Some(Open::Worlds(Dialogs::Restore {
            world,
            backup,
            copy,
            name,
            force,
            wrong,
            ..
        })) = &mut self.open
        else {
            return Effect::none();
        };
        let mut options = RestoreOptions::default();
        options.backup = Some(backup.clone());
        options.force = *force;
        if *copy {
            let name = name.trim();
            let taken = data.worlds.iter().flatten();
            let taken = taken
                .filter(|w| w.path.is_some())
                .any(|w| w.name.eq_ignore_ascii_case(name));
            if name.is_empty() || taken {
                *wrong = Some(words::name_taken());
                return Effect::none();
            }
            options.as_name = Some(name.to_string());
        } else {
            // It was asked for
            options.replace = true;
        }
        let (dir, world, force) = (data.instance.dir.clone(), world.clone(), *force);
        if running && !force {
            return self.refused(env).unwrap_or_else(Effect::none);
        }
        let title = format!("{} {}", words::restore_go(), sanitize(&world));
        self.open = None;
        let work = move || {
            let done = Worlds::at(&dir).restore(&world, &options).map_err(error)?;
            let text = words::restored_world(&done.world, &done.from.id);
            Ok(clean(&text))
        };
        Do::Start(Job::files(title, Changed::Library, work).holds(self.game_key())).into()
    }

    fn add_server(&mut self, env: &Env) -> Effect<Page> {
        let Some(Open::Worlds(Dialogs::AddServer {
            name,
            address,
            wrong,
        })) = &mut self.open
        else {
            return Effect::none();
        };
        let (name, address) = (name.trim().to_string(), address.trim().to_string());
        *wrong = if name.is_empty() {
            Some(words::name_none())
        } else if !address_fits(&address) {
            Some(words::address_wrong())
        } else {
            None
        };
        if wrong.is_some() {
            return Effect::none();
        }
        let Some(dir) = self.data.as_ref().map(|d| d.instance.dir.clone()) else {
            return Effect::none();
        };
        let title = format!("{} {}", words::add_server(), sanitize(&name));
        self.job(env, title, move |_| {
            Servers::at(&dir).add(&name, &address).map_err(error)?;
            Ok(words::added(&clean(&name)))
        })
    }

    // Drawing

    pub(super) fn worlds_view<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let worlds = match &data.worlds {
            Ok(worlds) => worlds,
            Err(e) => return unreadable(env, e, data.instance.dir.join("saves")),
        };
        if worlds.is_empty() {
            let play = text_button(ui, words::play_go())
                .icon(Icon::Play)
                .primary()
                .on_press(Page::Play(false));
            let import = text_button(ui, words::import_world())
                .on_press(Page::Friends(friends::Message::AskImport));
            return feedback::empty(
                ui,
                block("grass"),
                words::no_worlds(),
                words::no_worlds_text(),
                vec![
                    play.into(),
                    import.into(),
                    path::folder(ui, &data.instance.dir.join("saves"), Page::Path),
                ],
            );
        }
        let kept = data
            .keep
            .map_or_else(|| words::not_backed().to_string(), words::kept);
        let change = link(
            ui,
            words::change(),
            ui.md(),
            ui.c.accent_text,
            Page::Tab(InstanceTab::Settings),
        );
        let left = row![ui.muted(kept), change].spacing(8).align_y(Center);
        let all = text_button(ui, words::back_up_all())
            .icon(Icon::Save)
            .on_press(Page::Worlds(Message::AskBackup(None)));
        let version = data.instance.config.version_id.as_deref();
        let modern = version.is_some_and(quick_play);
        let rows = worlds.iter().map(|world| self.world(env, world, modern));
        let folder = path::folder(ui, &data.instance.dir.join("saves"), Page::Path);
        let import = text_button(ui, words::import_world())
            .icon(Icon::Plus)
            .on_press(Page::Friends(friends::Message::AskImport));
        column![
            bar(env, left, vec![import.into(), all.into(), folder]),
            list(ui, rows)
        ]
        .spacing(12)
        .into()
    }

    fn world<'a>(&'a self, env: &'a Env, world: &'a World, modern: bool) -> Element<'a, Page> {
        let ui = &env.ui;
        let own = world.path.as_ref().and_then(|path| {
            let source = Source::File(path.join("icon.png"));
            env.images.get(&source)
        });
        let mark: Element<'a, Page> = match own {
            Some(own) => picture(own, 36.0),
            None => icon(Icon::World, 18.0, ui.c.text_muted).into(),
        };
        let count = words::backup_count(world.backups.len());
        let about = match world.path {
            Some(_) => format!("{} · {count}", size(world.size)),
            None => format!("{} · {count}", words::deleted_world()),
        };
        let name = column![
            clamp(ui, sanitize(&world.name), 1).font(ui.fonts.medium),
            ui.small(about)
        ]
        .width(Fill);
        let small = |word, shape, message| {
            let button = text_button(ui, word).small().icon(shape);
            Element::from(button.on_press(message))
        };
        let shown = self.worlds.open.contains(&world.name);
        let backups = (!world.backups.is_empty()).then(|| {
            let word = if shown {
                words::hide_backups()
            } else {
                words::backups()
            };
            let shape = if shown {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            let message = Page::Worlds(Message::Backups(world.name.clone()));
            let button = text_button(ui, word).small().ghost().icon(shape);
            Element::from(button.on_press(message))
        });
        let there = world.path.is_some();
        let back_up = there.then(|| {
            let ask = Page::Worlds(Message::AskBackup(Some(world.name.clone())));
            small(words::back_up(), Icon::Save, ask)
        });
        let play = (there && modern && !self.running(env)).then(|| {
            let message = Page::PlayWorld(world.name.clone());
            small(words::play_go(), Icon::Play, message)
        });
        let friends = there.then(|| {
            let ask = friends::Message::AskFriends(world.name.clone());
            small(words::with_friends(), Icon::Globe, Page::Friends(ask))
        });
        let place = world.path.clone();
        let place = place.map(|dir| path::small(ui, Act::Open(dir), Page::Path));
        let head = row![
            slot(ui, 36.0, mark),
            name,
            backups,
            back_up,
            friends,
            play,
            place
        ]
        .spacing(8)
        .align_y(Center);
        let backups = shown.then(|| {
            let rows = world.backups.iter().map(|b| backup(env, world, b));
            container(list(ui, rows)).padding(iced::Padding::ZERO.left(48))
        });
        column![head, backups]
            .spacing(8)
            .padding([ui.size.row_y, 0.0])
            .into()
    }

    pub(super) fn servers_view<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let servers = match &data.servers {
            Ok(servers) => servers,
            Err(e) => return unreadable(env, e, data.instance.dir.clone()),
        };
        let add = |primary: bool| {
            let button = text_button(ui, words::add_server())
                .icon(Icon::Plus)
                .on_press(Page::Worlds(Message::AskServer));
            Element::from(if primary { button.primary() } else { button })
        };
        if servers.is_empty() {
            return feedback::empty(
                ui,
                block("server"),
                words::no_servers(),
                words::no_servers_text(),
                vec![add(true)],
            );
        }
        let count = PART + self.worlds.servers;
        let rows = servers.iter().take(count).map(|row| self.server(env, row));
        column![
            bar(env, ui.muted(words::servers_text()), vec![add(false)]),
            list(ui, rows),
            more(
                env,
                servers.len().saturating_sub(count),
                Page::Worlds(Message::MoreServers)
            )
        ]
        .spacing(12)
        .into()
    }

    fn server<'a>(&'a self, env: &'a Env, row: &'a Row) -> Element<'a, Page> {
        let ui = &env.ui;
        let own = row.icon.as_ref().and_then(|source| env.images.get(source));
        let mark = own.unwrap_or_else(|| block("unknown"));
        let words_of = column![
            clamp(ui, row.name.as_str(), 1).font(ui.fonts.medium),
            clamp(ui, crate::gui::strings::shared::about(&row.about), 1)
                .size(ui.sm())
                .font(ui.fonts.mono)
                .color(ui.c.text_muted)
        ]
        .width(Fill);
        let join = row.server.as_ref().map(|server| {
            text_button(ui, words::join())
                .small()
                .icon(Icon::Play)
                .on_press_maybe((!self.running(env)).then(|| Page::Join(server.address.clone())))
        });
        let remove = row.server.as_ref().map(|server| {
            let ask = Page::Worlds(Message::AskRemoveServer(server.clone()));
            icon_button(ui, Icon::Trash, words::remove(), true, ask)
        });
        let slot = slot(ui, 36.0, picture(mark, 36.0));
        row![slot, words_of, join, remove]
            .spacing(12)
            .align_y(Center)
            .padding([ui.size.row_y, 0.0])
            .into()
    }

    pub(super) fn shots_view<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let shots = match &data.screenshots {
            Ok(shots) => shots,
            Err(e) => return unreadable(env, e, data.instance.dir.join("screenshots")),
        };
        let Some(newest) = shots.first() else {
            return feedback::empty(
                ui,
                block("chest"),
                words::no_shots(),
                words::no_shots_text(),
                vec![path::folder(
                    ui,
                    &data.instance.dir.join("screenshots"),
                    Page::Path,
                )],
            );
        };
        let open = text_button(ui, words::open_newest())
            .icon(Icon::External)
            .on_press(Page::Worlds(Message::OpenShot(newest.path.clone())));
        let count = SHOTS + self.worlds.shots;
        let across = columns(ui, 240.0);
        let width = (ui.page_width() - (across as f32 - 1.0) * ui.size.gap) / across as f32;
        let all = shots.iter().take(count).map(|row| shot(env, row, width));
        column![
            bar(
                env,
                ui.muted(words::pictures(shots.len())),
                vec![
                    open.into(),
                    path::folder(ui, &data.instance.dir.join("screenshots"), Page::Path)
                ]
            ),
            tiles(ui, across, all),
            more(
                env,
                shots.len().saturating_sub(count),
                Page::Worlds(Message::MoreShots)
            )
        ]
        .spacing(12)
        .into()
    }
}

/// A screenshot, `width` pixels wide, with what can be done with it.
pub(super) fn view_shot<'a>(env: &'a Env, row: &'a Row, width: f32) -> Element<'a, Page> {
    let ui = &env.ui;
    let height = (width * 9.0 / 16.0).round();
    let source = Source::Screenshot(row.path.clone());
    let content: Element<'a, Page> = match env.images.get(&source) {
        Some(picture) => image(picture.handle.clone())
            .width(width)
            .height(height)
            .content_fit(ContentFit::Cover)
            .into(),
        None => container(icon(Icon::Image, 24.0, ui.c.text_quiet))
            .center_x(width)
            .center_y(height)
            .into(),
    };
    let background = ui.c.sunken;
    let content = container(content)
        .clip(true)
        .style(move |_| container::Style::default().background(background));
    crate::gui::widgets::button::surface(
        ui,
        content,
        None,
        0.0,
        Some(Page::Worlds(Message::OpenShot(row.path.clone()))),
    )
    .padding(0)
    .into()
}

fn shot<'a>(env: &'a Env, row: &'a Row, width: f32) -> Element<'a, Page> {
    let ui = &env.ui;
    let size = row
        .badges
        .first()
        .map_or_else(String::new, |s| crate::gui::strings::size_text(s));
    let caption = clamp(
        ui,
        format!(
            "{} · {size}",
            crate::gui::strings::shared::about(&row.about)
        ),
        1,
    )
    .size(ui.sm())
    .color(ui.c.text_muted);
    let open = Page::Worlds(Message::OpenShot(row.path.clone()));
    let delete = Page::Worlds(Message::AskDeleteShot(row.file.clone()));
    let under = row![
        container(caption).width(Fill),
        icon_button(ui, Icon::External, words::open_viewer(), true, open),
        icon_button(ui, Icon::Trash, words::delete_shot(), true, delete),
        path::small(ui, Act::Show(row.path.clone()), Page::Path),
    ]
    .spacing(4)
    .align_y(Center);
    column![view_shot(env, row, width), under].spacing(4).into()
}

fn backup<'a>(env: &'a Env, world: &'a World, b: &'a BackupInfo) -> Element<'a, Page> {
    let ui = &env.ui;
    let made = match b.reason {
        BackupReason::Launch => words::made_launch,
        BackupReason::Restore => words::made_restore,
        BackupReason::Update => words::made_update,
        _ => words::made_hand,
    };
    let words_of = column![
        ui.text(format!("{} UTC", date_of(b.created))),
        ui.small(made(&size(b.size)))
    ]
    .width(Fill);
    let ask = Message::AskRestore(world.name.clone(), b.id.clone(), b.size);
    let restore = text_button(ui, words::restore())
        .small()
        .on_press(Page::Worlds(ask));
    row![words_of, restore]
        .align_y(Center)
        .padding([ui.size.row_y, 0.0])
        .into()
}

pub(super) fn dialog<'a>(env: &'a Env, data: &'a Data, open: &'a Dialogs) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let _ = data;
    match open {
        Dialogs::Backup {
            world,
            keep,
            force,
            wrong,
        } => {
            let field = input::field(ui, KEEP, strings::all(), keep, wrong.is_some(), |t| {
                Page::Worlds(Message::Keep(t))
            })
            .on_submit(Page::Worlds(Message::Backup));
            let body = column![
                labelled(ui, words::keep(), field, Some(words::keep_help()), *wrong),
                check(ui, words::force_backup(), *force, |on| {
                    Page::Worlds(Message::Force(on))
                }),
                space(),
            ]
            .spacing(12);
            let title = world.as_ref().map_or_else(
                || words::back_up_all().to_string(),
                |w| format!("{} {}", words::back_up(), sanitize(w)),
            );
            let go = (words::back_up(), false, Page::Worlds(Message::Backup));
            form(env, title, body, Some(go))
        }
        Dialogs::Restore {
            world,
            backup,
            size: bytes,
            copy,
            name,
            force,
            wrong,
        } => {
            let choices = [
                (false, Segment::Word(words::replace())),
                (true, Segment::Word(words::as_copy())),
            ];
            let choose = segments(ui, choices, *copy, |on| Page::Worlds(Message::AsCopy(on)));
            let field = copy.then(|| {
                let field = input::field(ui, SERVER_NAME, "", name, wrong.is_some(), |t| {
                    Page::Worlds(Message::NewName(t))
                });
                labelled(ui, words::world_name(), field, None, *wrong)
            });
            let body = column![
                ui.muted(words::backup_of(&sanitize(backup), &size(*bytes))),
                choose,
                field,
                check(ui, words::force_restore(), *force, |on| {
                    Page::Worlds(Message::Force(on))
                }),
                ui.muted(words::restore_note()),
            ]
            .spacing(12);
            let title = format!("{} {}", words::restore_go(), sanitize(world));
            let go = (words::restore_go(), false, Page::Worlds(Message::Restore));
            form(env, title, body, Some(go))
        }
        Dialogs::AddServer {
            name,
            address,
            wrong,
        } => {
            let name = input::field(
                ui,
                SERVER_NAME,
                crate::gui::strings::friends(),
                name,
                false,
                |t| Page::Worlds(Message::ServerName(t)),
            )
            .on_submit(Page::Worlds(Message::AddServer));
            let address = input::field(
                ui,
                SERVER_ADDRESS,
                "play.example.net:25565",
                address,
                wrong.is_some(),
                |t| Page::Worlds(Message::ServerAddress(t)),
            )
            .font(ui.fonts.mono)
            .on_submit(Page::Worlds(Message::AddServer));
            let body = column![
                labelled(ui, words::name(), name, None, None),
                labelled(
                    ui,
                    words::address(),
                    address,
                    Some(words::address_help()),
                    *wrong
                ),
            ]
            .spacing(12);
            let add = (words::add_server(), false, Page::Worlds(Message::AddServer));
            form(env, words::add_server_title(), body, Some(add))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{address_fits, quick_play};

    #[test]
    fn addresses_and_versions() {
        for good in ["example.net", "192.0.2.5:25565", "[::1]:25565", "[::1]"] {
            assert!(address_fits(good), "{good}");
        }
        for bad in ["", "a b", "host:", "host:0", "host:70000", "[::1]x", "a/b"] {
            assert!(!address_fits(bad), "{bad}");
        }
        assert!(quick_play("1.21.1") && quick_play("26.2"));
        assert!(!quick_play("1.19.4") && !quick_play("b1.7.3"));
    }
}
