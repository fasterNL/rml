//! The tabs Mods, Resource packs and Shaders: one table, and its upgrades.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{column, container, row};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::{UpgradeEvent, UpgradeOptions, UpgradePlan};
use rmlib::extra::modrinth::{ProjectType, VersionType};
use rmlib::extra::resman::{mods as rm, resourcepacks, shaders};

use super::load::{Data, Row, lock_file};
use super::{InstancePage, Message as Page, Open, PART, bar, form, more, unreadable};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::Env;
use crate::gui::pages::curseforge::{self, Browser};
use crate::gui::pick::NoPicker;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Destination, InstanceTab, Route};
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, instance as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{badge, list, properties};
use crate::gui::widgets::dialog::{Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, check, labelled, segments, switch};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::content::{self, ContentKind};
use crate::shared::curseforge::Site;
use crate::shared::images::Source;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

pub(super) const FILTER: &str = "instance-filter";
const PATH: &str = "instance-add-file";

#[derive(Default)]
pub struct State {
    filter: String,
    /// The file names that are ticked.
    picked: HashSet<String>,
    /// Newer versions by file name, as the last check found them.
    newer: HashMap<String, String>,
    /// How many rows are drawn, above [`PART`].
    extra: usize,
}

impl State {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn loaded(&mut self, data: &Data) {
        let all = [&data.mods, &data.packs, &data.shaders];
        let rows = all.into_iter().filter_map(|r| r.as_ref().ok()).flatten();
        let there: HashSet<&str> = rows.map(|row| row.file.as_str()).collect();
        self.picked.retain(|file| there.contains(file.as_str()));
        self.newer.retain(|file, _| there.contains(file.as_str()));
    }

    fn shown<'a>(&self, rows: &'a [Row]) -> Vec<&'a Row> {
        let filter = self.filter.to_lowercase();
        let fits = |row: &&Row| {
            let text = format!("{} {} {}", row.name, row.file, row.version);
            text.to_lowercase().contains(&filter)
        };
        rows.iter().filter(fits).collect()
    }

    pub(super) fn pictures(&self, data: &Data, kind: ContentKind) -> Vec<Source> {
        let Ok(rows) = data.content(kind) else {
            return Vec::new();
        };
        let shown = self.shown(rows).into_iter().take(PART + self.extra);
        shown.filter_map(|row| row.icon.clone()).collect()
    }
}

#[derive(Debug)]
pub(super) enum Dialogs {
    Info {
        row: Row,
        /// What Modrinth says about it, once it was asked.
        online: Option<Outcome<Vec<(&'static str, String)>>>,
        busy: bool,
    },
    Add {
        kind: ContentKind,
        path: String,
        wrong: Option<&'static str>,
    },
    Upgrade(Upgrade),
}

#[derive(Debug)]
pub(super) struct Upgrade {
    kind: ContentKind,
    /// The files asked for; empty means all.
    files: Vec<String>,
    channel: VersionType,
    allow: bool,
    /// The downloads were searched too.
    looked: bool,
    /// Absent while it is made.
    plan: Option<Outcome<Arc<UpgradePlan>>>,
    /// Which of the questions this answers.
    asked: u64,
}

#[derive(Clone, Debug)]
pub enum Message {
    Filter(String),
    Pick(String, bool),
    PickAll(ContentKind, bool),
    More,
    Toggle(ContentKind, Row),
    /// Enables or disables what is ticked.
    SetPicked(ContentKind, bool),
    AskRemove(ContentKind, Vec<String>),
    Remove(ContentKind, Vec<PathBuf>),
    Info(Row),
    LookUp(Row),
    LookedUp(PathBuf, Outcome<Vec<(&'static str, String)>>),
    AskAdd(ContentKind),
    Picked(ContentKind, crate::gui::pick::Picked),
    Path(String),
    Add,
    /// Makes the plan of an upgrade of these files, or of all.
    Check(ContentKind, Vec<String>),
    Channel(VersionType),
    Allow(bool),
    Look,
    Browser(Browser),
    Planned(u64, Outcome<Arc<UpgradePlan>>),
    Apply,
    Lock,
    Verify,
    Verified(Outcome<String>),
}

fn folder(game: &std::path::Path, kind: ContentKind) -> PathBuf {
    match kind {
        ContentKind::Packs => resourcepacks::resourcepacks_dir(game),
        ContentKind::Shaders => shaders::shaders_dir(game),
        _ => rm::mods_dir(game),
    }
}

/// Takes the file out. A mod stays beside it as `<file>.removed`.
fn remove(kind: ContentKind, path: &std::path::Path) -> Outcome<String> {
    if kind == ContentKind::Mods {
        if path.is_symlink() || !path.is_file() {
            return Err(crate::gui::strings::instance::only_regular().into());
        }
        crate::cli::commands::resman::manage::backup(path).map_err(error)?;
    }
    content::remove(path)
}

async fn look_up(path: PathBuf) -> Outcome<Vec<(&'static str, String)>> {
    let priority = rm::Priority::parse("modrinth,local").map_err(error)?;
    let found = rm::info_priority(&path, &priority, &rm::FallbackPolicy::Placeholder).await;
    let Some(found) = found.map_err(error)? else {
        return Ok(Vec::new());
    };
    let fields = [
        (words::name(), found.name),
        (words::version(), found.version),
        (words::description(), found.description),
        (
            crate::gui::strings::shared::label("Authors"),
            found.authors.map(|a| a.join(", ")),
        ),
        (crate::gui::strings::shared::label("License"), found.license),
    ];
    Ok(fields
        .into_iter()
        .filter_map(|(label, value)| Some((label, clean(&value?))))
        .collect())
}

#[cfg(test)]
impl Upgrade {
    pub fn made(&self) -> Option<Arc<UpgradePlan>> {
        self.plan.as_ref()?.as_ref().ok().cloned()
    }
}

impl InstancePage {
    pub(super) fn content_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::Filter(filter) => {
                self.content.filter = filter;
                return self.pictures();
            }
            Message::Pick(file, true) => {
                self.content.picked.insert(file);
            }
            Message::Pick(file, false) => {
                self.content.picked.remove(&file);
            }
            Message::PickAll(kind, on) => {
                self.content.picked.clear();
                if on && let Some(Ok(rows)) = self.data.as_ref().map(|d| d.content(kind)) {
                    let shown = self.content.shown(rows);
                    self.content.picked = shown.iter().map(|row| row.file.clone()).collect();
                }
            }
            Message::More => {
                self.content.extra += PART;
                return self.pictures();
            }
            Message::Toggle(kind, row) => {
                let name = sanitize(&row.file);
                let title = if row.enabled {
                    format!("{} {name}", words::disable())
                } else {
                    format!("{} {name}", words::enable())
                };
                return self.job(env, title, move |_| content::toggle(kind, &row.path));
            }
            Message::SetPicked(kind, on) => {
                let paths: Vec<PathBuf> = self
                    .picked_rows(kind)
                    .into_iter()
                    .filter(|row| row.enabled != on)
                    .map(|row| row.path.clone())
                    .collect();
                if paths.is_empty() {
                    return Effect::none();
                }
                let title = if on {
                    words::enable()
                } else {
                    words::disable()
                };
                return self.job(env, title, move |_| {
                    for path in &paths {
                        content::toggle(kind, path)?;
                    }
                    Ok(String::new())
                });
            }
            Message::AskRemove(kind, files) => {
                if let Some(refused) = self.refused(env) {
                    return refused;
                }
                let rows = self.rows(kind);
                let chosen: Vec<&Row> = rows.iter().filter(|r| files.contains(&r.file)).collect();
                let title = match chosen[..] {
                    [] => return Effect::none(),
                    [one] => words::remove_what(&sanitize(&one.file)),
                    _ => words::remove_many(chosen.len()),
                };
                let text = if kind == ContentKind::Mods {
                    words::remove_mod_text()
                } else {
                    words::remove_file_text()
                };
                let paths = chosen.iter().map(|row| row.path.clone()).collect();
                return Do::Confirm(Confirm {
                    title,
                    text: text.into(),
                    button: words::remove(),
                    danger: true,
                    word: None,
                    yes: Page::Content(Message::Remove(kind, paths)),
                })
                .into();
            }
            Message::Remove(kind, paths) => {
                return self.job(env, words::remove(), move |_| {
                    let mut done = String::new();
                    for path in &paths {
                        done = remove(kind, path)?;
                    }
                    if paths.len() > 1 {
                        done = words::removed_files(paths.len());
                    }
                    Ok(done)
                });
            }
            Message::Info(row) => {
                self.open = Some(Open::Content(Dialogs::Info {
                    row,
                    online: None,
                    busy: false,
                }));
            }
            Message::LookUp(row) => {
                if let Some(Open::Content(Dialogs::Info { busy, .. })) = &mut self.open {
                    *busy = true;
                }
                let path = row.path.clone();
                return Do::Run(Task::perform(look_up(path.clone()), move |found| {
                    Page::Content(Message::LookedUp(path.clone(), found))
                }))
                .into();
            }
            Message::LookedUp(path, found) => {
                if let Some(Open::Content(Dialogs::Info { row, online, busy })) = &mut self.open
                    && row.path == path
                {
                    (*online, *busy) = (Some(found), false);
                }
            }
            Message::AskAdd(kind) => {
                self.open = Some(Open::Content(Dialogs::Add {
                    kind,
                    path: String::new(),
                    wrong: None,
                }));
                let ask = match kind {
                    ContentKind::Mods => {
                        Ask::file(words::add_file_title()).filter((paths::jars(), &["jar"]))
                    }
                    _ => Ask::file(words::add_file_title()).filter((paths::zips(), &["zip"])),
                };
                self.open = None;
                return pick::ask(env, ask, move |picked| {
                    Page::Content(Message::Picked(kind, picked))
                });
            }
            Message::Picked(kind, picked) => {
                let mut typed = |path| {
                    self.open = Some(Open::Content(Dialogs::Add {
                        kind,
                        path,
                        wrong: None,
                    }));
                };
                match picked {
                    Ok(Some(path)) => {
                        typed(path.display().to_string());
                        return self.add_file(env);
                    }
                    Ok(None) => {}
                    Err(NoPicker) => {
                        typed(String::new());
                        return Self::focus(PATH)
                            .and_all(Effect::toast(Kind::Warning, paths::no_picker()));
                    }
                }
            }
            Message::Path(text) => {
                if let Some(Open::Content(Dialogs::Add { path, wrong, .. })) = &mut self.open {
                    (*path, *wrong) = (text, None);
                }
            }
            Message::Add => return self.add_file(env),
            Message::Check(kind, files) => {
                self.open = Some(Open::Content(Dialogs::Upgrade(Upgrade {
                    kind,
                    files,
                    channel: VersionType::Release,
                    allow: false,
                    looked: false,
                    plan: None,
                    asked: 0,
                })));
                return self.plan(env);
            }
            Message::Channel(channel) => {
                if let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &mut self.open {
                    upgrade.channel = channel;
                }
                return self.plan(env);
            }
            Message::Look => {
                if let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &mut self.open {
                    upgrade.looked = true;
                }
                return self.plan(env);
            }
            Message::Browser(act) => return act.effect(),
            Message::Allow(on) => {
                if let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &mut self.open {
                    upgrade.allow = on;
                }
            }
            Message::Planned(asked, plan) => {
                if let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &mut self.open
                    && upgrade.asked == asked
                {
                    if let Ok(plan) = &plan {
                        for m in &plan.upgrades {
                            let file = m.file.strip_suffix(".disabled").unwrap_or(&m.file);
                            let version = clean(&m.to_version);
                            self.content.newer.insert(file.to_string(), version);
                        }
                    }
                    upgrade.plan = Some(plan);
                }
            }
            Message::Apply => return self.apply(env),
            Message::Lock => {
                return self.job(env, words::lock_file(), {
                    let name = self.name.clone();
                    move |instances| {
                        let dir = rm::mods_dir(&instances.get(&name).map_err(error)?.dir);
                        let lock = rm::create_lock(&dir).map_err(error)?;
                        rm::save_lock(&lock_file(&dir), &lock).map_err(error)?;
                        Ok(words::lock_written().into())
                    }
                });
            }
            Message::Verify => {
                let Some(data) = &self.data else {
                    return Effect::none();
                };
                let dir = rm::mods_dir(&data.instance.dir);
                return Do::Run(Task::future(async move {
                    let read = move || {
                        let lock = rm::load_lock(&lock_file(&dir)).map_err(error)?;
                        let found = rm::verify_lock(&dir, &lock).map_err(error)?;
                        Ok(if found.is_clean() {
                            words::lock_clean().into()
                        } else {
                            words::lock_report(
                                found.missing.len(),
                                found.changed.len(),
                                found.extra.len(),
                            )
                        })
                    };
                    let found = tokio::task::spawn_blocking(read)
                        .await
                        .unwrap_or_else(|_| Err(strings::internal_error().into()));
                    Page::Content(Message::Verified(found))
                }))
                .into();
            }
            Message::Verified(Ok(text)) => return Effect::toast(Kind::Info, text),
            Message::Verified(Err(e)) => return Effect::toast(Kind::Error, e),
        }
        Effect::none()
    }

    fn rows(&self, kind: ContentKind) -> &[Row] {
        match self.data.as_ref().map(|data| data.content(kind)) {
            Some(Ok(rows)) => rows,
            _ => &[],
        }
    }

    fn picked_rows(&self, kind: ContentKind) -> Vec<&Row> {
        let picked = &self.content.picked;
        let rows = self.rows(kind).iter();
        rows.filter(|row| picked.contains(&row.file)).collect()
    }

    fn add_file(&mut self, env: &Env) -> Effect<Page> {
        let Some(Open::Content(Dialogs::Add { kind, path, wrong })) = &mut self.open else {
            return Effect::none();
        };
        let kind = *kind;
        let text = path.trim();
        let source = musutils::fs::expand(text);
        *wrong = if text.is_empty() {
            Some(words::path_none())
        } else if !super::super::is_full(text) {
            Some(words::path_relative())
        } else {
            None
        };
        if wrong.is_some() {
            return Effect::none();
        }
        let name = self.name.clone();
        let title = format!(
            "{} {}",
            words::add_file(),
            clean(&crate::shared::file_name(&source))
        );
        self.job(env, title, move |instances| {
            let game = instances.get(&name).map_err(error)?.dir;
            let dir = folder(&game, kind);
            let added = match kind {
                ContentKind::Packs => resourcepacks::add(&source, &dir).map_err(error),
                ContentKind::Shaders => shaders::add(&source, &dir).map_err(error),
                _ => rm::add(&source, &dir).map_err(error),
            }?;
            Ok(words::added(&crate::shared::file_name(&added)))
        })
    }

    /// Asks the sites what an upgrade would do. Nothing is changed.
    fn plan(&mut self, env: &Env) -> Effect<Page> {
        self.asked_plan += 1;
        let asked = self.asked_plan;
        let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &mut self.open else {
            return Effect::none();
        };
        let Some(kind) = upgrade.kind.upgrade_kind() else {
            return Effect::none();
        };
        (upgrade.plan, upgrade.asked) = (None, asked);
        let mut options = UpgradeOptions::default();
        options.kind = kind;
        options.channel = upgrade.channel;
        options.files.clone_from(&upgrade.files);
        options.downloads = env.searched(upgrade.looked);
        let (name, instances) = (self.name.clone(), env.instances());
        Do::Run(Task::future(async move {
            let plan = async {
                let plan = crate::shared::curseforge::plan_upgrade(instances()?, &name, options);
                plan.await.map(Arc::new)
            };
            Page::Content(Message::Planned(asked, plan.await))
        }))
        .into()
    }

    fn apply(&mut self, env: &Env) -> Effect<Page> {
        if let Some(refused) = self.refused(env) {
            return refused;
        }
        let Some(Open::Content(Dialogs::Upgrade(upgrade))) = &self.open else {
            return Effect::none();
        };
        let Some(Ok(plan)) = &upgrade.plan else {
            return Effect::none();
        };
        let (plan, allow) = (plan.clone(), upgrade.allow);
        if plan.is_empty() || (!plan.problems.is_empty() && !allow) {
            return Effect::none();
        }
        let instances = env.instances();
        let title = format!("{} {}", words::upgrade(), sanitize(&self.name));
        self.open = None;
        let job = Job::online(title, Changed::Library, move |progress| async move {
            let told = progress.clone();
            let apply = async {
                instances()?
                    .apply_upgrade(&plan, allow, move |event| match event {
                        UpgradeEvent::Downloading { file, .. } => told.stage(clean(&file)),
                        UpgradeEvent::Installing(file) => {
                            // Files change from here on
                            told.whole(true);
                            told.stage(clean(&file));
                        }
                        _ => {}
                    })
                    .await
                    .map_err(error)
            };
            let done = progress.bytes.track(apply).await?;
            Ok(words::upgraded(done.upgraded, done.added))
        })
        .holds(self.game_key());
        Do::Start(job).into()
    }

    // Drawing

    pub(super) fn content_view<'a>(
        &'a self,
        env: &'a Env,
        data: &'a Data,
        kind: ContentKind,
    ) -> Element<'a, Page> {
        let ui = &env.ui;
        let dir = folder(&data.instance.dir, kind);
        let rows = match data.content(kind) {
            Ok(rows) => rows,
            Err(e) => return unreadable(env, e, dir),
        };
        let project = kind.project_type().unwrap_or("mod");
        let find = Page::Go(Route::Find {
            site: Site::Modrinth,
            into: Some(Destination::Instance(self.name.clone())),
            kind: match kind {
                ContentKind::Packs => ProjectType::Resourcepack,
                ContentKind::Shaders => ProjectType::Shader,
                _ => ProjectType::Mod,
            },
        });
        let add = Page::Content(Message::AskAdd(kind));
        if rows.is_empty() {
            if kind == ContentKind::Mods && data.instance.loader().is_none() {
                let choose = text_button(ui, words::choose_loader())
                    .primary()
                    .on_press(Page::Tab(InstanceTab::Settings));
                return feedback::empty(
                    ui,
                    block("grass"),
                    words::vanilla(),
                    words::vanilla_text(),
                    vec![choose.into()],
                );
            }
            let title = match project {
                "resourcepack" => words::no_packs(),
                "shader" => words::no_shaders(),
                _ => words::no_mods(),
            };
            let buttons = vec![
                text_button(ui, words::find())
                    .icon(Icon::Search)
                    .primary()
                    .on_press(find)
                    .into(),
                text_button(ui, words::add_file())
                    .icon(Icon::Plus)
                    .on_press(add)
                    .into(),
                path::folder(ui, &dir, Page::Path),
            ];
            return feedback::empty(ui, block("chest"), title, words::empty_content(), buttons);
        }
        let shown = self.content.shown(rows);
        let search = input::search(
            ui,
            FILTER,
            words::filter(),
            &self.content.filter,
            256.0,
            |t| Page::Content(Message::Filter(t)),
        );
        let buttons = vec![
            text_button(ui, words::add_file())
                .icon(Icon::Plus)
                .ghost()
                .on_press(add)
                .into(),
            text_button(ui, words::find())
                .icon(Icon::Search)
                .on_press(find)
                .into(),
            text_button(ui, words::check())
                .icon(Icon::Refresh)
                .on_press(Page::Content(Message::Check(kind, Vec::new())))
                .into(),
            path::folder(ui, &dir, Page::Path),
        ];
        let picked: Vec<String> = self
            .picked_rows(kind)
            .iter()
            .map(|row| row.file.clone())
            .collect();
        let bulk = (!picked.is_empty()).then(|| {
            let small = |word: &'static str, message| {
                let button = text_button(ui, word).small();
                Element::from(button.on_press(Page::Content(message)))
            };
            row![
                ui.muted(words::selected(picked.len())),
                iced::widget::space().width(Fill),
                small(words::enable(), Message::SetPicked(kind, true)),
                small(words::disable(), Message::SetPicked(kind, false)),
                small(words::upgrade(), Message::Check(kind, picked.clone())),
                small(words::remove(), Message::AskRemove(kind, picked.clone())),
            ]
            .spacing(8)
            .align_y(Center)
        });
        let table: Element<'a, Page> = if shown.is_empty() {
            ui.muted(words::nothing_matches()).into()
        } else {
            let all = picked.len() == shown.len();
            let head = |word| {
                ui.sized(word, ui.sm())
                    .font(ui.fonts.medium)
                    .color(ui.c.text_quiet)
            };
            let head = line(
                env,
                check(ui, "", all, move |on| {
                    Page::Content(Message::PickAll(kind, on))
                }),
                head(words::name()).into(),
                head(words::version()).into(),
                head(words::size()).into(),
                head(words::enabled()).into(),
                iced::widget::space().into(),
            );
            let count = PART + self.content.extra;
            let lines = shown.iter().take(count);
            let lines = lines.map(|row| self.file(env, kind, row));
            column![
                list(ui, std::iter::once(head).chain(lines)),
                more(
                    env,
                    shown.len().saturating_sub(count),
                    Page::Content(Message::More)
                )
            ]
            .into()
        };
        let lock = (kind == ContentKind::Mods).then(|| self.lock(env, data));
        column![bar(env, search, buttons), bulk, table, lock]
            .spacing(12)
            .into()
    }

    fn file<'a>(&'a self, env: &'a Env, kind: ContentKind, row: &'a Row) -> Element<'a, Page> {
        let ui = &env.ui;
        let file = row.file.clone();
        let ticked = self.content.picked.contains(&row.file);
        let tick = check(ui, "", ticked, move |on| {
            Page::Content(Message::Pick(file.clone(), on))
        });
        let name = if row.name.is_empty() {
            &row.file
        } else {
            &row.name
        };
        let own = row.icon.as_ref().and_then(|source| env.images.get(source));
        let mark = own.unwrap_or_else(|| block("unknown"));
        let ink = if row.enabled {
            ui.c.text
        } else {
            ui.c.text_quiet
        };
        let name = row![
            slot(ui, 36.0, picture(mark, 36.0)),
            column![
                clamp(ui, sanitize(name), 1)
                    .font(ui.fonts.medium)
                    .color(ink),
                clamp(ui, sanitize(&row.file), 1)
                    .size(ui.sm())
                    .color(ui.c.text_muted),
                self.content
                    .newer
                    .get(&row.file)
                    .map(|v| ui.small(words::newer(v)).color(ui.c.info.text))
            ]
            .width(Fill)
        ]
        .spacing(12)
        .align_y(Center);
        let small = |text: String| clamp(ui, text, 1).color(ink);
        let version = match (&row.version, row.badges.first()) {
            (version, _) if !version.is_empty() => version.clone(),
            (_, Some(badge)) if kind == ContentKind::Packs => badge.clone(),
            _ => strings::nothing().into(),
        };
        let size = row.details.iter().find(|(label, _)| *label == "Size");
        let size = size.map_or_else(String::new, |(_, size)| {
            crate::gui::strings::size_text(size)
        });
        let label = if row.enabled {
            words::on()
        } else {
            words::off()
        };
        let toggle = switch(ui, label, row.enabled, move |_| {
            Page::Content(Message::Toggle(kind, row.clone()))
        });
        let buttons = row![
            icon_button(
                ui,
                Icon::Info,
                words::details(),
                true,
                Page::Content(Message::Info(row.clone()))
            ),
            icon_button(
                ui,
                Icon::Trash,
                words::remove(),
                true,
                Page::Content(Message::AskRemove(kind, vec![row.file.clone()]))
            ),
        ]
        .spacing(4);
        let content = line(
            env,
            tick,
            name.into(),
            small(version).into(),
            small(size).into(),
            toggle,
            buttons.into(),
        );
        container(content).padding([ui.size.row_y, 0.0]).into()
    }

    fn lock<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let text = if data.locked {
            words::locked_text()
        } else {
            words::lock_text()
        };
        let button = |word, message| {
            let button = text_button(ui, word).small();
            Element::from(button.on_press(Page::Content(message)))
        };
        let verify = data
            .locked
            .then(|| button(words::verify(), Message::Verify));
        let write = if data.locked {
            words::lock_again()
        } else {
            words::lock()
        };
        let words = column![
            ui.text(words::lock_file()).font(ui.fonts.medium),
            ui.muted(text)
        ]
        .width(Fill);
        let content = row![words, verify, button(write, Message::Lock)]
            .spacing(8)
            .align_y(Center);
        column![crate::gui::widgets::rule(ui), content]
            .spacing(12)
            .padding(iced::Padding::ZERO.top(12))
            .into()
    }
}

/// The columns of the table.
fn line<'a>(
    env: &'a Env,
    tick: Element<'a, Page>,
    name: Element<'a, Page>,
    version: Element<'a, Page>,
    size: Element<'a, Page>,
    toggle: Element<'a, Page>,
    buttons: Element<'a, Page>,
) -> Element<'a, Page> {
    let ui = &env.ui;
    let wide = ui.page_width() > 720.0;
    row![
        container(tick).width(20),
        container(name).width(iced::Length::FillPortion(5)),
        container(version).width(iced::Length::FillPortion(2)),
        wide.then(|| container(size).width(80)),
        container(toggle).width(if wide { 88 } else { 76 }),
        container(buttons)
            .width(ui.size.control_small * 2.0 + 4.0)
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(12)
    .align_y(Center)
    .into()
}

pub(super) fn dialog<'a>(env: &'a Env, open: &'a Dialogs) -> Dialog<'a, Page> {
    let ui = &env.ui;
    match open {
        Dialogs::Info { row, online, busy } => {
            let state = if row.enabled {
                words::enabled()
            } else {
                words::disabled()
            };
            let mut rows: Vec<(&str, Cow<str>)> = row
                .details
                .iter()
                .map(|(label, value)| {
                    let value = crate::gui::strings::shared::value(label, value);
                    (crate::gui::strings::shared::label(label), value)
                })
                .collect();
            rows.push((words::state(), state.into()));
            if !row.version.is_empty() {
                rows.push((words::version(), row.version.as_str().into()));
            }
            if !row.about.is_empty() {
                rows.push((
                    words::about_row(),
                    crate::gui::strings::shared::about(&row.about),
                ));
            }
            let found = online.as_ref().map(|found| match found {
                Ok(found) => properties(ui, found.iter().map(|(label, v)| (*label, v.as_str()))),
                Err(e) => ui.text(e.as_str()).color(ui.c.error.text).into(),
            });
            let mods =
                row.details.iter().any(|(label, _)| *label == "Id") || row.file.ends_with(".jar");
            let look = (mods && online.is_none()).then(|| {
                text_button(
                    ui,
                    if *busy {
                        words::checking()
                    } else {
                        words::look_up()
                    },
                )
                .small()
                .on_press_maybe((!busy).then(|| Page::Content(Message::LookUp(row.clone()))))
            });
            let title = if row.name.is_empty() {
                &row.file
            } else {
                &row.name
            };
            let place = path::small(ui, Act::Show(row.path.clone()), Page::Path);
            let body = column![properties(ui, rows), place, look, found].spacing(12);
            form(env, sanitize(title), body, None)
        }
        Dialogs::Add { path, wrong, .. } => {
            let field = input::field(ui, PATH, "~/Downloads/", path, wrong.is_some(), |t| {
                Page::Content(Message::Path(t))
            })
            .font(ui.fonts.mono)
            .on_submit(Page::Content(Message::Add));
            let body = labelled(
                ui,
                words::path(),
                field,
                Some(words::add_file_help()),
                *wrong,
            );
            let add = (words::add_file(), false, Page::Content(Message::Add));
            form(env, words::add_file_title(), body, Some(add))
        }
        Dialogs::Upgrade(upgrade) => upgrade_dialog(env, upgrade),
    }
}

fn upgrade_dialog<'a>(env: &'a Env, upgrade: &'a Upgrade) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let channels = [
        (VersionType::Release, words::channel_release()),
        (VersionType::Beta, words::channel_beta()),
        (VersionType::Alpha, words::channel_alpha()),
    ];
    let channel = channels.iter().position(|(c, _)| *c == upgrade.channel);
    let choices = channels
        .iter()
        .enumerate()
        .map(|(n, (_, word))| (n, input::Segment::Word(word)));
    let channel = segments(ui, choices, channel.unwrap_or(0), move |n| {
        Page::Content(Message::Channel(channels[n].0))
    });
    let allow = (upgrade.kind == ContentKind::Mods).then(|| {
        check(ui, words::allow(), upgrade.allow, |on| {
            Page::Content(Message::Allow(on))
        })
    });
    let plan: Element<'a, Page> = match &upgrade.plan {
        None => ui.muted(words::checking()).into(),
        Some(Err(e)) => ui.text(e.as_str()).color(ui.c.error.text).into(),
        Some(Ok(plan)) => plan_view(env, plan, upgrade.looked),
    };
    let title = match &upgrade.plan {
        Some(Ok(plan)) if plan.is_empty() && !plan.blocked.is_empty() => words::check().into(),
        Some(Ok(plan)) if plan.is_empty() => words::up_to_date().into(),
        Some(Ok(plan)) => words::upgrade_count(plan.upgrades.len() + plan.added.len()),
        _ => words::check().into(),
    };
    let ready = matches!(&upgrade.plan, Some(Ok(plan))
        if !plan.is_empty() && (plan.problems.is_empty() || upgrade.allow));
    let action = ready.then_some((words::upgrade(), false, Page::Content(Message::Apply)));
    let note = ready.then(|| ui.muted(words::upgrade_note()));
    let body = column![channel, plan, allow, note].spacing(12);
    form(env, title, body, action)
}

/// What an upgrade would do, one line for each file.
fn plan_view<'a>(env: &'a Env, plan: &'a UpgradePlan, looked: bool) -> Element<'a, Page> {
    let ui = &env.ui;
    let line = |tone, mark: &'static str, text: String| {
        row![
            badge(ui, tone, None, mark),
            ui.text(clean(&text)).width(Fill)
        ]
        .spacing(8)
        .align_y(Center)
        .into()
    };
    let mut lines: Vec<Element<'a, Page>> = Vec::new();
    lines.push(ui.muted(clean(&plan.target())).into());
    for m in &plan.upgrades {
        let text = format!("{}: {} → {}", m.file, m.from_version, m.to_version);
        let text = curseforge::with_site(plan, m.source, text);
        lines.push(line(
            Some(ui.c.info),
            crate::gui::strings::shared::mark("upgrade"),
            text,
        ));
    }
    for m in &plan.added {
        let mut text = format!("{} ({})", m.file, m.version);
        if !m.needed_by.is_empty() {
            text = words::required_by(&text, &m.needed_by);
        }
        let text = curseforge::with_site(plan, m.source, text);
        lines.push(line(
            Some(ui.c.success),
            crate::gui::strings::shared::mark("add"),
            text,
        ));
    }
    for problem in &plan.problems {
        lines.push(line(
            Some(ui.c.error),
            crate::gui::strings::shared::mark("problem"),
            problem.to_string(),
        ));
    }
    for m in &plan.skipped {
        lines.push(line(
            None,
            crate::gui::strings::shared::mark("kept"),
            format!("{}: {}", m.file, m.reason),
        ));
    }
    for m in &plan.other_loaders {
        lines.push(line(
            None,
            crate::gui::strings::shared::mark("left out"),
            m.to_string(),
        ));
    }
    for file in &plan.unknown {
        lines.push(line(
            None,
            crate::gui::strings::shared::mark("unknown"),
            words::left_alone(file),
        ));
    }
    if !plan.up_to_date.is_empty() {
        let count = plan.up_to_date.len();
        lines.push(ui.muted(words::up_to_date_count(count)).into());
    }
    if !plan.problems.is_empty() {
        lines.push(ui.muted(words::blocked()).into());
    }
    if let Some(e) = &plan.curseforge_error {
        let text = crate::gui::strings::curseforge::no_site(&clean(e));
        lines.push(ui.text(text).color(ui.c.warning.text).into());
    }
    lines.extend(curseforge::blocked(
        ui,
        &plan.blocked,
        &env.downloads(),
        looked,
        |act| Page::Content(Message::Browser(act)),
        Page::Content(Message::Look),
    ));
    column(lines).spacing(6).into()
}
