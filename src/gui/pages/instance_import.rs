//! A new instance of a modpack file or of a Prism Launcher or MultiMC instance:
//! first what would be made of it, then the import.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::{ImportPreview, Instances, Skipped, is_curseforge_pack};

use super::curseforge::{self, Browser};
use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::rules;
use crate::gui::strings;
use crate::gui::strings::curseforge as cf_words;
use crate::gui::strings::path as paths;
use crate::gui::strings::size;
use crate::gui::tasks::{Changed, Job};
use crate::gui::theme::{LG, XL};
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::data::section;
use crate::gui::widgets::feedback::{self, Kind, Toast};
use crate::gui::widgets::forms;
use crate::gui::widgets::input;
use crate::gui::widgets::{Element, picture, rule, slot};
use crate::shared::curseforge::{Site, key};
#[cfg(feature = "discord")]
use crate::shared::discord::Game;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error, file_name};

const PATH: &str = "import-path";
const NAME: &str = "import-name";

#[derive(Default)]
pub struct InstanceImport {
    path: String,
    asked: u64,
    reading: bool,
    /// The downloads were searched too.
    looked: bool,
    preview: Option<Result<Arc<Preview>, String>>,
    name: String,
    /// Optional files of a modpack to leave out.
    skip: Vec<String>,
    trusted: bool,
    /// The name of the instance that is being made.
    importing: Option<String>,
    /// It is there.
    done: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Mrpack,
    CurseForge,
    Prism,
}

/// What would be made of a file or folder.
#[derive(Clone, Debug)]
pub struct Preview {
    pub source: Source,
    pub path: PathBuf,
    pub made: ImportPreview,
    /// The names of the instances there are.
    pub taken: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Path(String),
    /// Open the picker: for a folder, or else for a file.
    Browse(bool),
    Picked(crate::gui::pick::Picked),
    Read,
    /// Read the shown archive again, with what is among the downloads.
    Look,
    Browser(Browser),
    Loaded(u64, Outcome<Arc<Preview>>),
    Name(String),
    Keep(String, bool),
    Trust(bool),
    Import,
    Checked(Outcome<bool>),
    Copy,
    Go(Route),
    Play(String),
}

fn source_of(path: &Path) -> Source {
    let pack = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mrpack"));
    if pack {
        Source::Mrpack
    } else if is_curseforge_pack(path) {
        Source::CurseForge
    } else {
        Source::Prism
    }
}

/// Reads what would be made, and writes nothing.
async fn read(
    instances: impl FnOnce() -> Outcome<Instances> + Send + 'static,
    path: PathBuf,
    downloads: Option<PathBuf>,
) -> Outcome<Arc<Preview>> {
    let work = move || {
        let instances = instances()?;
        if !path.exists() {
            return Err(clean(&crate::gui::strings::not_there(
                &path.display().to_string(),
            )));
        }
        let source = source_of(&path);
        let made = match source {
            Source::Mrpack => Some(instances.preview_mrpack(&path).map_err(error)?),
            Source::Prism => Some(instances.preview_prism(&path).map_err(error)?),
            Source::CurseForge => None,
        };
        let taken = instances.names().map_err(error)?;
        Ok((instances, path, source, made, taken))
    };
    let done = tokio::task::spawn_blocking(work).await;
    let done = done.unwrap_or_else(|_| Err(strings::internal_error().into()));
    let (instances, path, source, made, taken) = done?;
    let made = match made {
        Some(made) => made,
        None => {
            let (client, downloads) = (key::client()?, downloads.as_deref());
            let made = instances.preview_curseforge(&client, &path, downloads);
            made.await.map_err(error)?
        }
    };
    Ok(Arc::new(Preview {
        source,
        path,
        made,
        taken,
    }))
}

/// A name that is free, made of the one the source gives.
fn free(name: &str, taken: &[String]) -> String {
    let mut free = name.to_string();
    let mut number = 2;
    while taken
        .iter()
        .any(|t| t.to_lowercase() == free.to_lowercase())
    {
        free = format!("{name} {number}");
        number += 1;
    }
    free
}

impl InstanceImport {
    fn wrong(&self, preview: &Preview) -> Option<String> {
        rules::name_error(&self.name, &preview.taken)
    }

    fn ready(&self) -> Option<&Arc<Preview>> {
        self.preview.as_ref()?.as_ref().ok()
    }

    /// `rml instance install` or `import` for the same.
    fn args(&self, preview: &Preview) -> Vec<String> {
        let verb = match preview.source {
            Source::Mrpack | Source::CurseForge => "install",
            Source::Prism => "import",
        };
        let path = preview.path.display().to_string();
        let mut args = vec!["instance".into(), verb.into(), path];
        if self.name != preview.made.name {
            args.push(format!("--name={}", self.name));
        }
        if self.looked {
            args.push("--downloads".into());
        }
        args
    }

    fn import(&mut self, env: &Env) -> Effect<Message> {
        let Some(preview) = self.ready().cloned() else {
            return Effect::none();
        };
        if self.wrong(&preview).is_some() || !self.trusted || self.importing.is_some() {
            return Effect::none();
        }
        let name = self.name.clone();
        self.importing = Some(name.clone());
        self.done = None;
        let (instances, skip) = (env.instances(), self.skip.clone());
        let title = strings::importing(&sanitize(&name));
        let key = Spec::instance_key(&name);
        let path = preview.path.clone();
        #[cfg(feature = "discord")]
        let tested = env.fixed.is_some();
        let downloads = env.searched(self.looked);
        let job = match preview.source {
            Source::CurseForge => {
                Job::online(title, Changed::Library, move |progress| async move {
                    let instances = tokio::task::spawn_blocking(instances)
                        .await
                        .map_err(error)??;
                    progress.stage(strings::stage_pack());
                    let (client, told) = (key::client()?, progress.clone());
                    let made = instances.import_curseforge(
                        &client,
                        &path,
                        Some(&name),
                        downloads.as_deref(),
                        move |done, all| told.files(done, all),
                    );
                    let made = progress.bytes.track(made).await.map_err(error)?;
                    let name = sanitize(&made.instance.name);
                    Ok(match made.blocked.len() {
                        0 => strings::imported(&name),
                        waits => cf_words::made_unfinished(waits, &name),
                    })
                })
            }
            Source::Prism => Job::files(title, Changed::Library, move || {
                let done = instances()?.import_prism(&path, Some(&name));
                let done = done.map_err(error)?;
                Ok(strings::imported(&sanitize(&done.instance.name)))
            }),
            Source::Mrpack => Job::online(title, Changed::Library, move |progress| async move {
                let instances = tokio::task::spawn_blocking(instances)
                    .await
                    .map_err(error)??;
                progress.stage(strings::stage_pack());
                let told = progress.clone();
                #[cfg(feature = "discord")]
                let discord = if tested {
                    None
                } else {
                    Game::of_pack(&instances, &path, Some(&name), None)
                };
                let made =
                    instances.import_mrpack_without(&path, Some(&name), &skip, |done, all| {
                        #[cfg(feature = "discord")]
                        if let Some(discord) = &discord {
                            discord.progress(done, all);
                        }
                        told.files(done, all)
                    });
                let made = progress.bytes.track(made).await;
                #[cfg(feature = "discord")]
                if let Some(discord) = discord {
                    discord.close_later(std::time::Duration::ZERO);
                }
                let made = made.map_err(error)?;
                Ok(strings::imported(&sanitize(&made.instance.name)))
            }),
        };
        Do::Start(job.holds(key)).into()
    }
}

impl Page for InstanceImport {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        // An import that runs stays on the page; anything else starts afresh
        match self.importing {
            Some(_) => self.changed(Changed::Library, env),
            None => {
                *self = Self {
                    asked: self.asked,
                    ..Self::default()
                };
                let Route::ImportFile(path) = route else {
                    return Effect::none();
                };
                self.path.clone_from(path);
                self.update(Message::Read, env)
            }
        }
    }

    fn changed(&mut self, _: Changed, env: &Env) -> Effect<Message> {
        let Some(name) = self.importing.clone() else {
            return Effect::none();
        };
        let instances = env.instances();
        Do::Run(Task::future(async move {
            let there = tokio::task::spawn_blocking(move || {
                Ok::<_, String>(instances()?.get(&name).is_ok())
            });
            let there = there.await;
            Message::Checked(there.unwrap_or_else(|_| Err(strings::internal_error().into())))
        }))
        .into()
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Path(path) => self.path = path,
            Message::Browse(folder) => {
                let ask = if folder {
                    Ask::folder(paths::folder())
                } else {
                    Ask::file(paths::file()).filter((paths::archives(), &["mrpack", "zip"]))
                };
                return pick::ask(env, ask.from(&self.path), Message::Picked);
            }
            Message::Picked(picked) => {
                return pick::then(picked, |path| {
                    self.path = path;
                    self.update(Message::Read, env)
                });
            }
            Message::Browser(act) => return act.effect(),
            Message::Read | Message::Look => {
                self.looked = matches!(message, Message::Look);
                let shown = self.ready().filter(|_| self.looked);
                let shown = shown.map(|preview| preview.path.clone());
                let text = self.path.trim();
                if text.is_empty() && shown.is_none() {
                    return Effect::toast(Kind::Error, strings::import_no_path());
                }
                let path = shown.unwrap_or_else(|| musutils::fs::expand(text));
                self.asked += 1;
                self.reading = true;
                (self.preview, self.importing, self.done) = (None, None, None);
                let (asked, instances) = (self.asked, env.instances());
                let downloads = env.searched(self.looked);
                return Do::Run(Task::future(async move {
                    let done = read(instances, path, downloads).await;
                    Message::Loaded(asked, done.map_err(|e| clean(&e)))
                }))
                .into();
            }
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, preview) => {
                self.reading = false;
                self.skip.clear();
                // The same file again: what was typed for it stays
                self.trusted &= self.looked;
                if let Ok(preview) = &preview
                    && !self.looked
                {
                    self.name = free(&preview.made.name, &preview.taken);
                }
                self.preview = Some(preview);
            }
            Message::Name(name) => self.name = name,
            Message::Keep(path, keep) => {
                self.skip.retain(|p| *p != path);
                if !keep {
                    self.skip.push(path);
                }
            }
            Message::Trust(on) => self.trusted = on,
            Message::Import => return self.import(env),
            Message::Checked(there) => {
                let Some(name) = self.importing.clone() else {
                    return Effect::none();
                };
                if env.tasks.holds(&Spec::instance_key(&name)) {
                    return Effect::none();
                }
                self.importing = None;
                if there == Ok(true) {
                    self.done = Some(name);
                }
            }
            Message::Copy => {
                let Some(preview) = self.ready() else {
                    return Effect::none();
                };
                let line = rules::command_line(&self.args(preview));
                return Effect::from(Do::Run(iced::clipboard::write(line)))
                    .and(Do::Toast(Toast::new(Kind::Success, strings::copied())));
            }
            Message::Go(route) => return Do::Go(route).into(),
            Message::Play(name) => {
                return Do::Play(Spec::instance(&name, String::new(), false)).into();
            }
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let library = (
            Section::Library.title().to_string(),
            Route::Section(Section::Library),
        );
        Header {
            crumbs: vec![library],
            subtitle: strings::import_from().into(),
            actions: vec![
                text_button(ui, strings::find_packs())
                    .icon(Icon::Compass)
                    .ghost()
                    .on_press(Message::Go(Route::Find {
                        site: Site::Modrinth,
                        into: None,
                        kind: rmlib::extra::modrinth::ProjectType::Modpack,
                    }))
                    .into(),
            ],
            ..Header::new(strings::import())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let field = input::field(
            ui,
            PATH,
            strings::import_example(),
            &self.path,
            false,
            Message::Path,
        )
        .on_submit(Message::Read)
        .font(ui.fonts.mono);
        let read = text_button(ui, strings::import_read()).on_press(Message::Read);
        let pick = column![
            ui.sized(strings::import_path(), ui.sm())
                .font(ui.fonts.medium),
            row![field, read].spacing(8),
            row![
                text_button(ui, paths::file())
                    .icon(Icon::Import)
                    .on_press(Message::Browse(false)),
                text_button(ui, paths::folder())
                    .icon(Icon::Folder)
                    .on_press(Message::Browse(true))
            ]
            .spacing(8),
            ui.small(strings::import_help()).color(ui.c.text_quiet)
        ]
        .spacing(6);
        let result: Option<Element<'a, Message>> = if self.reading {
            Some(ui.muted(strings::reading()).into())
        } else {
            self.preview.as_ref().map(|preview| match preview {
                Ok(preview) => self.result(env, preview),
                Err(e) if curseforge::no_key(e) => curseforge::needs_key(ui, Message::Browser),
                Err(e) => feedback::banner(ui, Kind::Error, strings::import_refused(), e, None),
            })
        };
        container(column![pick, result].spacing(24))
            .max_width(896)
            .into()
    }
}

/// What the import leaves out, as a name and a value.
fn left_out(skipped: &Skipped) -> (&'static str, String) {
    let (name, value) = match skipped {
        Skipped::Command { key, value } => (strings::skip_command(), format!("{key}: {value}")),
        Skipped::JvmArgument(value) => (strings::skip_argument(), value.clone()),
        Skipped::JavaPath(value) => (strings::skip_java(), value.clone()),
        Skipped::Environment(value) => (strings::skip_variables(), value.clone()),
        Skipped::Link(path) => (strings::skip_link(), path.display().to_string()),
        Skipped::AbsolutePath(name) => (strings::skip_absolute(), name.clone()),
        Skipped::ServerOnly(path) => (strings::skip_server(), path.clone()),
        other => (strings::skip_settings(), other.to_string()),
    };
    (name, clean(&value))
}

/// Rows of a name and what belongs to it.
fn pairs<'a>(env: &Env, rows: Vec<(&'static str, String)>) -> Element<'a, Message> {
    let ui = &env.ui;
    let rows = rows.into_iter().map(|(name, value)| {
        let name = container(ui.text(name).font(ui.fonts.medium)).width(150);
        let value = ui
            .muted(value)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .width(Fill);
        container(row![name, value].spacing(12))
            .padding([ui.size.row_y, 0.0])
            .into()
    });
    crate::gui::widgets::data::list(ui, rows)
}

impl InstanceImport {
    fn result<'a>(&'a self, env: &'a Env, preview: &'a Preview) -> Element<'a, Message> {
        let ui = &env.ui;
        let made = &preview.made;
        let loader = made.loader.as_ref().map_or_else(
            || strings::loader_name(None).to_string(),
            |(l, build)| format!("{} {build}", strings::loader_name(Some(l.id()))),
        );
        let bytes: u64 = made.files.iter().filter_map(|f| f.size).sum();
        let mods = made
            .files
            .iter()
            .filter(|f| f.path.starts_with("mods/") && f.path.ends_with(".jar"))
            .count();
        let downloads = made.files.iter().filter(|f| f.download).count();
        let downloads = downloads.saturating_sub(made.blocked.len());
        let kind = match preview.source {
            Source::Mrpack => strings::kind_pack(),
            Source::CurseForge => cf_words::kind_pack(),
            Source::Prism => strings::kind_prism(),
        };
        let about = format!(
            "{kind} · {} · {loader} · {}",
            sanitize(&made.minecraft),
            size(bytes)
        );
        let head = row![
            slot(ui, 72.0, picture(block("chest"), 72.0)),
            column![
                ui.heading(sanitize(&made.name), XL),
                ui.muted(about),
                ui.small(file_name(&preview.path)).color(ui.c.text_quiet)
            ]
            .spacing(4)
        ]
        .spacing(16)
        .align_y(Center);
        let mut taken = vec![
            (
                strings::step_version(),
                format!(
                    "{} · {loader}",
                    strings::minecraft(&sanitize(&made.minecraft))
                ),
            ),
            (strings::mods_word(), strings::jar_files(mods)),
            (strings::files_word(), strings::file_count(made.files.len())),
        ];
        if downloads > 0 {
            taken.push((strings::downloaded(), strings::checked_files(downloads)));
        }
        let taken = section(ui, strings::taken(), None, None, pairs(env, taken));
        let skipped: Vec<_> = made.skipped.iter().take(50).map(left_out).collect();
        let skipped: Element<'a, Message> = if skipped.is_empty() {
            ui.muted(strings::nothing_left_out()).into()
        } else {
            pairs(env, skipped)
        };
        let skipped = section(ui, strings::not_taken(), None, None, skipped);
        let columns: Element<'a, Message> = if ui.page_width() > 640.0 {
            row![container(taken).width(Fill), container(skipped).width(Fill)]
                .spacing(24)
                .into()
        } else {
            column![taken, skipped].spacing(24).into()
        };
        // Those of CurseForge are installed, but turned off
        let chosen = preview.source == Source::Mrpack;
        let optional: Vec<Element<'a, Message>> = made
            .files
            .iter()
            .filter(|f| f.optional && chosen)
            .map(|file| {
                let keep = !self.skip.contains(&file.path);
                let path = file.path.clone();
                let label = match file.size {
                    Some(bytes) => format!("{} · {}", sanitize(&file.path), size(bytes)),
                    None => sanitize(&file.path),
                };
                forms::check(ui, label, keep, move |on| Message::Keep(path.clone(), on))
            })
            .collect();
        let optional = (!optional.is_empty()).then(|| {
            column![
                ui.heading(strings::optional(), LG).color(ui.c.title),
                column(optional).spacing(8)
            ]
            .spacing(8)
        });
        let wrong = self
            .wrong(preview)
            .filter(|_| self.importing.is_none() && self.done.is_none());
        let field = input::field(
            ui,
            NAME,
            strings::name(),
            &self.name,
            wrong.is_some(),
            Message::Name,
        );
        let name = column![
            ui.sized(strings::name(), ui.sm()).font(ui.fonts.medium),
            field,
            wrong.clone().map(|w| ui.small(w).color(ui.c.error.text))
        ]
        .spacing(6);
        let trust = column![
            feedback::banner(
                ui,
                Kind::Warning,
                strings::mods_are_programs(),
                strings::mods_trust(),
                None
            ),
            forms::check(ui, strings::trust(), self.trusted, Message::Trust)
        ]
        .spacing(8);
        let line = rules::command_line(&self.args(preview));
        let end: Element<'a, Message> = if let Some(done) = &self.done {
            let open =
                text_button(ui, strings::open_instance()).on_press(Message::Go(Route::Instance {
                    name: done.clone(),
                    tab: InstanceTab::Overview,
                }));
            let play = text_button(ui, strings::play())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::Play(done.clone()));
            let words = strings::imported(&sanitize(done));
            row![
                feedback::state(ui, ui.c.success.mark, strings::task_done()),
                ui.text(words),
                space().width(Fill),
                open,
                play
            ]
            .spacing(12)
            .align_y(Center)
            .into()
        } else if self.importing.is_some() {
            ui.muted(strings::import_runs()).into()
        } else {
            let ready = wrong.is_none() && self.trusted;
            row![
                text_button(ui, strings::import())
                    .icon(Icon::Import)
                    .primary()
                    .on_press_maybe(ready.then_some(Message::Import))
            ]
            .into()
        };
        let running = self.importing.is_some() || self.done.is_some();
        let blocked = curseforge::blocked(
            ui,
            &made.blocked,
            &env.downloads(),
            self.looked,
            Message::Browser,
            Message::Look,
        );
        let blocked = blocked.filter(|_| !running);
        column![
            rule(ui),
            head,
            columns,
            blocked,
            optional,
            name,
            trust,
            forms::command(ui, line, Message::Copy),
            end
        ]
        .spacing(16)
        .into()
    }
}

#[cfg(test)]
impl InstanceImport {
    pub fn waits(&self) -> Vec<String> {
        let Some(Ok(preview)) = &self.preview else {
            return vec![format!("{:?}", self.preview)];
        };
        let blocked = preview.made.blocked.iter();
        blocked.map(|file| file.file_name.clone()).collect()
    }

    pub fn state(&self) -> (String, Option<String>) {
        (self.name.clone(), self.done.clone())
    }
}
