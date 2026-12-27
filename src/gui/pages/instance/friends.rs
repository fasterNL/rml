//! A server made of a world of the instance, and a world that comes from elsewhere.

use std::sync::{Arc, Mutex, PoisonError};

use iced::Task;
use iced::widget::{column, row};
use rmlib::extra::resman::worlds::Worlds;
use rmlib::extra::server::EULA_URL;

use super::{Env, InstancePage, Message as Page, Open};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pages::{self, is_full};
use crate::gui::pick::{self, Ask, Picked};
use crate::gui::route::{Route, ServerTab};
use crate::gui::rules;
use crate::gui::strings::{self, hosting, instance as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback::{Kind, Toast};
use crate::gui::widgets::input::{self, check, labelled};
use crate::gui::widgets::path;
use crate::shared::error;
use crate::shared::text::{clean, sanitize};

const NAME: &str = "friends-name";
const WORLD: &str = "import-world-path";
/// How many names of mods are told.
const NAMED: usize = 5;

#[derive(Debug)]
pub(super) enum Dialogs {
    Friends {
        world: String,
        name: String,
        /// The names of the servers there are.
        taken: Vec<String>,
        eula: bool,
        wrong: Option<String>,
    },
    Import {
        path: String,
        wrong: Option<&'static str>,
    },
}

/// The server a job made, and what there is to say about it.
pub(super) type Made = Arc<Mutex<Option<(String, String)>>>;

#[derive(Clone, Debug)]
pub enum Message {
    /// The world.
    AskFriends(String),
    Names(Vec<String>),
    Name(String),
    Eula(bool),
    CopyEula,
    Create,
    AskImport,
    Path(String),
    /// Open the picker: for a folder, or else for a file.
    Browse(bool),
    Picked(Picked),
    Import,
}

/// The first few names, and how many more there are.
fn named(files: &[String]) -> String {
    let shown: Vec<String> = files.iter().take(NAMED).map(|f| sanitize(f)).collect();
    let shown = shown.join(", ");
    match files.len().saturating_sub(NAMED) {
        0 => shown,
        more => words::names_more(shown, more),
    }
}

impl InstancePage {
    pub(super) fn friends_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::AskFriends(world) => {
                if let Some(refused) = self.refused(env) {
                    return refused;
                }
                self.open = Some(Open::Friends(Dialogs::Friends {
                    name: world.clone(),
                    world,
                    taken: Vec::new(),
                    eula: false,
                    wrong: None,
                }));
                let servers = pages::servers_of(env);
                let read = Task::future(async move {
                    Page::Friends(Message::Names(pages::server_names(servers).await))
                });
                return Effect::from(Do::Run(read)).and_all(Self::focus(NAME));
            }
            Message::Names(found) => {
                if let Some(Open::Friends(Dialogs::Friends { taken, .. })) = &mut self.open {
                    *taken = found;
                }
            }
            Message::Name(text) => {
                if let Some(Open::Friends(Dialogs::Friends { name, wrong, .. })) = &mut self.open {
                    (*name, *wrong) = (text, None);
                }
            }
            Message::Eula(on) => {
                if let Some(Open::Friends(Dialogs::Friends { eula, wrong, .. })) = &mut self.open {
                    (*eula, *wrong) = (on, None);
                }
            }
            Message::CopyEula => {
                return Do::Run(iced::clipboard::write(EULA_URL.to_string())).into();
            }
            Message::Create => return self.make_server(env),
            Message::AskImport => {
                if let Some(refused) = self.refused(env) {
                    return refused;
                }
                self.open = Some(Open::Friends(Dialogs::Import {
                    path: String::new(),
                    wrong: None,
                }));
                return Self::focus(WORLD);
            }
            Message::Path(text) => {
                if let Some(Open::Friends(Dialogs::Import { path, wrong })) = &mut self.open {
                    (*path, *wrong) = (text, None);
                }
            }
            Message::Browse(folder) => {
                let Some(Open::Friends(Dialogs::Import { path, .. })) = &self.open else {
                    return Effect::none();
                };
                let ask = match folder {
                    true => Ask::folder(hosting::import_path()),
                    false => Ask::file(hosting::import_path()),
                };
                return pick::ask(env, ask.from(path), |picked| {
                    Page::Friends(Message::Picked(picked))
                });
            }
            Message::Picked(picked) => {
                return pick::then(picked, |path| self.friends_update(Message::Path(path), env));
            }
            Message::Import => return self.import_world(env),
        }
        Effect::none()
    }

    fn make_server(&mut self, env: &Env) -> Effect<Page> {
        if let Some(refused) = self.refused(env) {
            return refused;
        }
        let Some(instance) = self.data.as_ref().map(|d| d.instance.clone()) else {
            return Effect::none();
        };
        let Some(Open::Friends(Dialogs::Friends {
            world,
            name,
            taken,
            eula,
            wrong,
        })) = &mut self.open
        else {
            return Effect::none();
        };
        let name = name.trim().to_string();
        *wrong = rules::name_error(&name, taken)
            .or_else(|| (!*eula).then(|| hosting::eula_needed().to_string()));
        if wrong.is_some() {
            return Effect::none();
        }
        let world = world.clone();
        self.open = None;
        let (servers, made) = (pages::servers_of(env), self.made.clone());
        let title = hosting::creating(&sanitize(&name));
        let job = Job::online(title, Changed::Servers, move |progress| async move {
            let done = pages::from_instance(servers()?, instance, world, name, progress);
            let (name, left, unchecked) = done.await?;
            let mut note = Vec::new();
            if !left.is_empty() {
                note.push(words::left_out(named(&left)));
            }
            if !unchecked.is_empty() {
                note.push(words::unchecked_mods(named(&unchecked)));
            }
            let text = hosting::created(&sanitize(&name));
            let mut slot = made.lock().unwrap_or_else(PoisonError::into_inner);
            *slot = Some((name, note.join(" ")));
            Ok(text)
        })
        .whole()
        .holds(self.game_key());
        Do::Start(job).into()
    }

    /// Goes to the server that was made, if one was.
    pub(super) fn show_made(&mut self) -> Effect<Page> {
        let made = self.made.lock().ok().and_then(|mut slot| slot.take());
        let Some((name, note)) = made else {
            return Effect::none();
        };
        let go = Effect::from(Do::Go(Route::Server {
            name,
            tab: ServerTab::Console,
        }));
        match note.is_empty() {
            true => go,
            false => go.and(Do::Toast(Toast::new(Kind::Warning, note))),
        }
    }

    fn import_world(&mut self, env: &Env) -> Effect<Page> {
        let Some(dir) = self.data.as_ref().map(|d| d.instance.dir.clone()) else {
            return Effect::none();
        };
        let Some(Open::Friends(Dialogs::Import { path, wrong })) = &mut self.open else {
            return Effect::none();
        };
        let typed = path.trim().to_string();
        let source = musutils::fs::expand(&typed);
        if !is_full(&typed) || !source.exists() {
            *wrong = Some(hosting::no_such_path());
            return Effect::none();
        }
        self.job(env, words::importing_world(), move |_| {
            let world = Worlds::at(&dir).import(&source, None).map_err(error)?;
            Ok(words::world_imported(clean(&world.name)))
        })
    }

    /// As if a job had made this server.
    #[cfg(test)]
    pub fn pretend_made(&mut self, name: &str, note: &str) {
        *self.made.lock().unwrap() = Some((name.to_string(), note.to_string()));
    }
}

pub(super) fn dialog<'a>(env: &'a Env, open: &'a Dialogs) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let on = Page::Friends;
    let (title, body, button, submit) = match open {
        Dialogs::Friends {
            world,
            name,
            taken: _,
            eula,
            wrong,
        } => {
            let field = input::field(ui, NAME, "", name, false, move |t| on(Message::Name(t)))
                .on_submit(on(Message::Create));
            let accept = check(ui, hosting::eula(), *eula, move |v| on(Message::Eula(v)));
            let link = text_button(ui, hosting::eula_link())
                .icon(Icon::Copy)
                .small()
                .ghost()
                .on_press(on(Message::CopyEula));
            let wrong = wrong
                .as_ref()
                .map(|w| ui.small(w.clone()).color(ui.c.error.text));
            let body = column![
                ui.muted(words::with_friends_text()),
                labelled(ui, words::server_name(), field, None, None),
                column![
                    accept,
                    ui.small(hosting::eula_why()).color(ui.c.text_muted),
                    link
                ]
                .spacing(4),
                wrong,
            ];
            let title = words::with_friends_title(sanitize(world));
            (title, body, words::make_server(), Message::Create)
        }
        Dialogs::Import { path: typed, wrong } => {
            let field = input::field(ui, WORLD, "", typed, wrong.is_some(), move |t| {
                on(Message::Path(t))
            })
            .on_submit(on(Message::Import));
            let field = path::with_browse(ui, field, on(Message::Browse(false)));
            let folder = text_button(ui, hosting::choose_folder())
                .small()
                .ghost()
                .on_press(on(Message::Browse(true)));
            let body = column![
                ui.muted(words::import_world_text()),
                labelled(ui, hosting::import_path(), field, None, *wrong),
                row![folder],
            ];
            let title = words::import_world().to_string();
            (title, body, hosting::import_go(), Message::Import)
        }
    };
    Dialog {
        title,
        body: body.spacing(ui.size.gap).into(),
        buttons: vec![
            text_button(ui, strings::cancel())
                .on_press(Page::Close)
                .into(),
            text_button(ui, button)
                .primary()
                .on_press(on(submit))
                .into(),
        ],
        close: Page::Close,
        drawer: false,
    }
}
