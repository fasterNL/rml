//! The name of a server, a copy of it and the world of somewhere else.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use iced::Task;
use iced::widget::column;
use rmlib::extra::server::ServerError;

use super::server::{Message as Page, Open, ServerPage};
use super::{Env, background, names, servers};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pick::{self, Ask, Picked};
use crate::gui::route::Route;
use crate::gui::strings::{self, hosting as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::dialog::{self, Confirm, Dialog};
use crate::gui::widgets::input::{self, labelled};
use crate::gui::widgets::menu::Item;
use crate::gui::widgets::path;
use crate::gui::{rules, widgets};
use crate::shared::error;
use crate::shared::text::sanitize;

const NAME: &str = "server-name";
const WORLD: &str = "server-world-path";

#[derive(Debug)]
pub(super) enum Dialogs {
    /// A new name, for the server or for a copy of it.
    Name {
        copy: bool,
        name: String,
        /// The names there are.
        taken: Vec<String>,
        wrong: Option<String>,
    },
    Import {
        path: String,
        wrong: Option<&'static str>,
    },
}

#[derive(Default)]
pub struct State {
    /// The name the server gets from a job that waits or runs.
    renaming: Option<String>,
    /// A world that was not imported as it is of a newer version: the server it
    /// was for and its path, as the job left them.
    newer: Arc<Mutex<Option<(String, String)>>>,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// Whether for a copy.
    AskName(bool),
    Names(Vec<String>),
    Name(String),
    Submit,
    /// The server and what is typed already.
    AskImport(String, String),
    Path(String),
    /// Open the picker: for a folder, or else for a file.
    Browse(bool),
    Picked(Picked),
    Import,
    /// Whether the new name is there, and the old one is gone.
    Renamed(String, bool),
    ImportNewer(String),
}

/// What the menu of the server offers; all of it needs a stopped one.
pub(super) fn items<'a>(off: bool) -> [Item<'a, Page>; 3] {
    let item = |icon, word, message| match off {
        true => Item::Do(icon, word, Page::Manage(message)),
        false => Item::Off(icon, word, words::stop_first()),
    };
    [
        item(Icon::Edit, words::rename(), Message::AskName(false)),
        item(Icon::Copy, words::copy_server(), Message::AskName(true)),
        item(
            Icon::Folder,
            words::import_world(),
            Message::AskImport(String::new(), String::new()),
        ),
    ]
}

impl ServerPage {
    /// A job changed the servers.
    pub(super) fn managed(&mut self, env: &Env) -> Effect<Page> {
        let newer = {
            let mut slot = self.manage.newer.lock();
            let slot = slot.as_deref_mut().ok();
            slot.and_then(Option::take)
        };
        if let Some(new) = self.manage.renaming.clone() {
            let (servers, old) = (servers(env), self.name.clone());
            return Do::Run(Task::future(async move {
                let new_name = new.clone();
                let done = background(move || {
                    let servers = servers()?;
                    Ok(servers.get(&old).is_err() && servers.get(&new_name).is_ok())
                });
                let done = done.await.unwrap_or(false);
                Page::Manage(Message::Renamed(new, done))
            }))
            .into();
        }
        let load = self.load(env);
        match newer {
            Some((server, path)) if server == self.name => load.and(Do::Confirm(Confirm {
                title: words::newer_title().into(),
                text: words::newer_text().into(),
                button: words::newer_anyway(),
                danger: true,
                word: None,
                yes: Page::Manage(Message::ImportNewer(path)),
            })),
            _ => load,
        }
    }

    pub(super) fn manage_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::AskName(copy) => {
                self.close_menu();
                if let Some(refused) = self.refused() {
                    return refused;
                }
                let name = match copy {
                    true => format!("{} 2", self.name),
                    false => self.name.clone(),
                };
                self.open = Some(Open::Manage(Dialogs::Name {
                    copy,
                    name,
                    taken: Vec::new(),
                    wrong: None,
                }));
                let servers = servers(env);
                let read =
                    Task::future(async move { Page::Manage(Message::Names(names(servers).await)) });
                let focus = iced::widget::operation::focus(iced::widget::Id::new(NAME));
                return Effect::from(Do::Run(read)).and(Do::Run(focus));
            }
            Message::Names(found) => {
                if let Some(Open::Manage(Dialogs::Name { taken, .. })) = &mut self.open {
                    *taken = found;
                }
            }
            Message::Name(text) => {
                if let Some(Open::Manage(Dialogs::Name { name, wrong, .. })) = &mut self.open {
                    (*name, *wrong) = (text, None);
                }
            }
            Message::Submit => return self.submit_name(env),
            Message::AskImport(server, typed) => {
                self.close_menu();
                // A drop names the server; the menu is that of the page
                if !server.is_empty() && server != self.name {
                    return Effect::none();
                }
                if self.row.as_ref().is_some_and(|row| !row.off()) {
                    return Effect::toast(
                        crate::gui::widgets::feedback::Kind::Warning,
                        words::needs_stop(),
                    );
                }
                self.open = Some(Open::Manage(Dialogs::Import {
                    path: typed,
                    wrong: None,
                }));
            }
            Message::Path(text) => {
                if let Some(Open::Manage(Dialogs::Import { path, wrong })) = &mut self.open {
                    (*path, *wrong) = (text, None);
                }
            }
            Message::Browse(folder) => {
                let Some(Open::Manage(Dialogs::Import { path, .. })) = &self.open else {
                    return Effect::none();
                };
                let ask = match folder {
                    true => Ask::folder(words::import_path()),
                    false => Ask::file(words::import_path()),
                };
                return pick::ask(env, ask.from(path), |picked| {
                    Page::Manage(Message::Picked(picked))
                });
            }
            Message::Picked(picked) => {
                return pick::then(picked, |path| self.manage_update(Message::Path(path), env));
            }
            Message::Import => {
                let Some(Open::Manage(Dialogs::Import { path, wrong })) = &mut self.open else {
                    return Effect::none();
                };
                let typed = path.trim().to_string();
                let full = musutils::fs::expand(&typed);
                if !crate::gui::pages::is_full(&typed) || !full.exists() {
                    *wrong = Some(words::no_such_path());
                    return Effect::none();
                }
                self.open = None;
                return self.import(env, full, false);
            }
            Message::ImportNewer(path) => return self.import(env, PathBuf::from(path), true),
            Message::Renamed(new, done) => {
                if !done {
                    return self.load(env);
                }
                self.manage.renaming = None;
                let tab = self.tab();
                return Do::Go(Route::Server { name: new, tab }).into();
            }
        }
        Effect::none()
    }

    fn submit_name(&mut self, env: &Env) -> Effect<Page> {
        if let Some(refused) = self.refused() {
            return refused;
        }
        let Some(Open::Manage(Dialogs::Name {
            copy,
            name,
            taken,
            wrong,
        })) = &mut self.open
        else {
            return Effect::none();
        };
        let (copy, new) = (*copy, name.trim().to_string());
        if !copy && new == self.name {
            self.open = None;
            return Effect::none();
        }
        // Only the case may change when it is renamed
        let others: Vec<String> = taken
            .iter()
            .filter(|other| copy || **other != self.name)
            .cloned()
            .collect();
        if let Some(why) = rules::name_error(&new, &others) {
            *wrong = Some(why);
            return Effect::none();
        }
        self.open = None;
        let (servers, old) = (servers(env), self.name.clone());
        let shown = sanitize(&old);
        let job = if copy {
            Job::files(words::copying_server(&shown), Changed::Servers, move || {
                let made = servers()?.clone_server(&old, &new).map_err(error)?;
                Ok(words::copied_server(sanitize(&made.name)))
            })
        } else {
            self.manage.renaming = Some(new.clone());
            Job::files(words::renaming(&shown), Changed::Servers, move || {
                let made = servers()?.rename(&old, &new).map_err(error)?;
                Ok(words::renamed(sanitize(&made.name)))
            })
        };
        Do::Start(job).into()
    }

    fn import(&mut self, env: &Env, source: PathBuf, allow_newer: bool) -> Effect<Page> {
        if let Some(refused) = self.refused() {
            return refused;
        }
        let (servers, name) = (servers(env), self.name.clone());
        let slot = self.manage.newer.clone();
        let title = words::importing_world(sanitize(&name));
        let job = Job::online(title, Changed::Servers, move |_| async move {
            let servers = servers()?;
            match servers.import_world(&name, &source, allow_newer).await {
                Ok(done) => Ok(match &done.backup {
                    Some(backup) => {
                        words::world_imported_backup(sanitize(&name), sanitize(&backup.id))
                    }
                    None => words::world_imported(sanitize(&name)),
                }),
                Err(ServerError::NewerWorld { .. }) => {
                    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
                    *slot = Some((name, source.display().to_string()));
                    Err(words::newer_failed().into())
                }
                Err(e) => Err(error(e)),
            }
        })
        .whole();
        Do::Start(job).into()
    }

    /// As if the import had found the world to be of a newer version.
    #[cfg(test)]
    pub fn pretend_newer(&mut self, path: &str) {
        let mut slot = self.manage.newer.lock().unwrap();
        *slot = Some((self.name.clone(), path.to_string()));
    }
}

pub(super) fn dialog<'a>(env: &'a Env, open: &'a Dialogs) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let on = Page::Manage;
    match open {
        Dialogs::Name {
            copy,
            name,
            taken: _,
            wrong,
        } => {
            let (title, help, button) = if *copy {
                (words::copy_server(), words::copy_help(), words::copy_go())
            } else {
                (words::rename(), words::rename_help(), words::rename_go())
            };
            let field = input::field(ui, NAME, "", name, wrong.is_some(), move |t| {
                on(Message::Name(t))
            });
            dialog::form(
                ui,
                title.trim_end_matches('…'),
                (words::new_name(), field),
                help,
                wrong.as_deref(),
                (button, on(Message::Submit)),
                Page::Close,
            )
        }
        Dialogs::Import { path: typed, wrong } => {
            let field = input::field(ui, WORLD, "", typed, wrong.is_some(), move |t| {
                on(Message::Path(t))
            })
            .on_submit(on(Message::Import));
            let field = path::with_browse(ui, field, on(Message::Browse(false)));
            let folder = text_button(ui, words::choose_folder())
                .small()
                .ghost()
                .on_press(on(Message::Browse(true)));
            let body = column![
                ui.muted(words::import_text()),
                labelled(ui, words::import_path(), field, None, *wrong),
                folder,
            ]
            .spacing(ui.size.gap);
            Dialog {
                title: words::import_world().trim_end_matches('…').into(),
                body: widgets::Element::from(body),
                buttons: vec![
                    text_button(ui, strings::cancel())
                        .on_press(Page::Close)
                        .into(),
                    text_button(ui, words::import_go())
                        .primary()
                        .on_press(on(Message::Import))
                        .into(),
                ],
                close: Page::Close,
                drawer: false,
            }
        }
    }
}
