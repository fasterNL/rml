//! The tab of mods or plugins: list, switch, remove, add a file and upgrade.

use rmlib::extra::server::{ServerContent, ServerCore};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{column, container, row};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::{UpgradeEvent, UpgradePlan};
use rmlib::extra::modrinth::{ProjectType, VersionType};
use rmlib::extra::server::Servers;

use super::server::{Message as Page, Open, ServerPage, form};
use super::{Row, servers};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::Env;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Destination, Route};
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, hosting as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{list, section};
use crate::gui::widgets::dialog::{self, Confirm, Dialog};
use crate::gui::widgets::feedback;
use crate::gui::widgets::input::{self, check, switch};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::content::{self, ContentRow};
use crate::shared::curseforge::Site;
use crate::shared::hosting::{content_rows, restart_note, toggle};
use crate::shared::images::Source;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error, file_name};

pub(super) fn read(servers: &Servers, name: &str) -> Vec<ContentRow> {
    let server = servers.get(name);
    server
        .ok()
        .and_then(|server| content_rows(&server).ok())
        .unwrap_or_default()
}

/// Copies the jar `source` into `dir`; a file of that name stays as it is.
pub(super) fn add_jar(source: &Path, dir: &Path) -> Outcome<String> {
    let jar = source.extension().is_some_and(|e| e == "jar");
    if !source.is_absolute() || !jar || !source.is_file() {
        return Err(words::not_jar().into());
    }
    let name = file_name(source);
    let file = source.file_name().ok_or(words::not_jar())?;
    std::fs::create_dir_all(dir).map_err(error)?;
    let taken = |name: &std::ffi::OsStr| dir.join(name).symlink_metadata().is_ok();
    let mut disabled = file.to_os_string();
    disabled.push(".disabled");
    if taken(file) || taken(&disabled) {
        return Err(words::exists(&name));
    }
    let mut copy = tempfile::NamedTempFile::new_in(dir).map_err(error)?;
    let mut original = std::fs::File::open(source).map_err(error)?;
    std::io::copy(&mut original, &mut copy).map_err(error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let readable = std::fs::Permissions::from_mode(0o644);
        copy.as_file().set_permissions(readable).map_err(error)?;
    }
    copy.persist_noclobber(dir.join(file)).map_err(error)?;
    Ok(words::added(&name))
}

/// A line of the list of what a jar can load.
#[derive(Clone, Copy, PartialEq)]
struct LoadsChoice(Option<ServerContent>);

impl std::fmt::Display for LoadsChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            None => words::loads_auto(),
            Some(ServerContent::Mods) => words::loads_mods(),
            Some(ServerContent::Plugins) => words::loads_plugins(),
            Some(ServerContent::Of(core)) => core.title(),
            Some(_) => strings::nothing(),
        })
    }
}

#[derive(Debug)]
pub struct Plan {
    plan: Option<Outcome<Arc<UpgradePlan>>>,
    allow: bool,
    asked: u64,
}

#[derive(Default)]
pub struct State {
    path: String,
    asked: u64,
}

#[derive(Clone, Debug)]
pub enum Message {
    Path(String),
    Browse,
    Picked(crate::gui::pick::Picked),
    Add,
    /// What the jar of a custom server loads; `None` to find it out.
    Loads(Option<ServerContent>),
    Toggle(PathBuf),
    AskRemove(PathBuf),
    Remove(PathBuf),
    Upgrade,
    Planned(u64, Outcome<Arc<UpgradePlan>>),
    Allow(bool),
    Apply,
}

impl ServerPage {
    /// A change of the files of mods or plugins.
    fn content_job(
        &self,
        env: &Env,
        title: String,
        work: impl FnOnce(&Servers, &str) -> Outcome<String> + Send + 'static,
    ) -> Effect<Page> {
        let (servers, name) = (servers(env), self.name.clone());
        let job = Job::files(title, Changed::Servers, move || {
            let servers = servers()?;
            servers.recover_content(&name).map_err(error)?;
            let done = work(&servers, &name)?;
            Ok(format!("{done}{}", restart_note(&servers, &name)))
        });
        Do::Start(job).into()
    }

    pub(super) fn content_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::Path(text) => self.content.path = text,
            Message::Browse => {
                let ask = Ask::file(words::jar_path()).filter((paths::jars(), &["jar"]));
                return pick::ask(env, ask.from(&self.content.path), |picked| {
                    Page::Content(Message::Picked(picked))
                });
            }
            Message::Picked(picked) => {
                return pick::then(picked, |path| {
                    self.content.path = path;
                    self.content_update(Message::Add, env)
                });
            }
            Message::Add => {
                let text = self.content.path.trim();
                if text.is_empty() {
                    return Effect::none();
                }
                let source = musutils::fs::expand(text);
                self.content.path.clear();
                let title = words::adding(&file_name(&source));
                return self.content_job(env, title, move |servers, name| {
                    let server = servers.get(name).map_err(error)?;
                    let content = server.content().map_err(error)?;
                    let dir = content.ok_or(words::vanilla())?.dir();
                    add_jar(&source, &server.dir.join(dir))
                });
            }
            Message::Loads(content) => {
                let (servers, name) = (servers(env), self.name.clone());
                let title = words::saving(&name);
                let job = Job::files(title, Changed::Servers, move || {
                    servers()?.set_content(&name, content).map_err(error)?;
                    Ok(String::new())
                });
                return Do::Start(job).into();
            }
            Message::Toggle(path) => {
                let title = words::saving(&self.name);
                return self.content_job(env, title, move |_, _| {
                    toggle(&path).map(|_| content::shown_name(&path))
                });
            }
            Message::AskRemove(path) => {
                return Do::Confirm(Confirm {
                    title: words::delete_file(&file_name(&path)),
                    text: words::file_text().into(),
                    button: words::delete_file_button(),
                    danger: true,
                    word: None,
                    yes: Page::Content(Message::Remove(path)),
                })
                .into();
            }
            Message::Remove(path) => {
                let title = words::saving(&self.name);
                return self.content_job(env, title, move |_, _| content::remove(&path));
            }
            Message::Upgrade => {
                self.content.asked += 1;
                let asked = self.content.asked;
                self.open = Some(Open::Plan(Plan {
                    plan: None,
                    allow: false,
                    asked,
                }));
                let (servers, name) = (servers(env), self.name.clone());
                return Do::Run(Task::future(async move {
                    let plan = async {
                        let plan = servers()?
                            .plan_content_upgrade(&name, &[], VersionType::Release)
                            .await;
                        plan.map(Arc::new).map_err(error)
                    };
                    Page::Content(Message::Planned(asked, plan.await))
                }))
                .into();
            }
            Message::Planned(asked, found) => {
                if let Some(Open::Plan(plan)) = &mut self.open
                    && plan.asked == asked
                {
                    plan.plan = Some(found);
                }
            }
            Message::Allow(allow) => {
                if let Some(Open::Plan(plan)) = &mut self.open {
                    plan.allow = allow;
                }
            }
            Message::Apply => {
                if let Some(refused) = self.refused() {
                    return refused;
                }
                let Some(Open::Plan(Plan {
                    plan: Some(Ok(plan)),
                    allow,
                    ..
                })) = &self.open
                else {
                    return Effect::none();
                };
                let (plan, allow) = (plan.clone(), *allow);
                if plan.is_empty() || (!plan.problems.is_empty() && !allow) {
                    return Effect::none();
                }
                self.open = None;
                let servers = servers(env);
                let title = words::upgrading(&self.name);
                let job = Job::online(title, Changed::Servers, move |progress| async move {
                    let told = progress.clone();
                    let done = servers()?
                        .apply_content(&plan, allow, move |event| match event {
                            UpgradeEvent::Downloading { file, .. } => told.stage(clean(&file)),
                            UpgradeEvent::Installing(file) => told.stage(clean(&file)),
                            _ => {}
                        })
                        .await
                        .map_err(error)?;
                    Ok(words::upgraded(done.upgraded, done.added))
                })
                .whole();
                return Do::Start(job).into();
            }
        }
        Effect::none()
    }

    pub(super) fn content_view<'a>(
        &'a self,
        env: &'a Env,
        server: &'a Row,
        rows: &'a [ContentRow],
    ) -> Element<'a, Page> {
        let ui = &env.ui;
        let page = Page::Content;
        let custom = server.core == ServerCore::Custom;
        let all = ServerContent::ALL.into_iter().map(Some);
        let Some(content) = server.content else {
            if custom {
                let choices = all.map(LoadsChoice).collect();
                let ask = input::select(ui, choices, None, move |c: LoadsChoice| {
                    page(Message::Loads(c.0))
                });
                let (title, text) = (words::loads_question(), words::loads_text());
                return feedback::empty(ui, block("grass"), title, text, vec![ask]);
            }
            let (title, text) = (words::vanilla(), words::vanilla_text());
            return feedback::empty(ui, block("grass"), title, text, Vec::new());
        };
        let dir = content.dir();
        // Nothing is looked up for a loader that is not known
        let known = !content.loaders().is_empty();
        let loads = custom.then(|| {
            let choices = std::iter::once(None).chain(all).map(LoadsChoice);
            let chosen = Some(LoadsChoice(server.loads));
            let select = input::select(ui, choices.collect(), chosen, move |c: LoadsChoice| {
                page(Message::Loads(c.0))
            });
            row![ui.muted(words::loads()), select]
                .spacing(8)
                .align_y(Center)
        });
        let note = (!known).then(|| ui.muted(words::choose_loader()));
        let title = if dir == "plugins" {
            words::tab_plugins()
        } else {
            words::tab_mods()
        };
        let field = input::field(
            ui,
            "jar",
            words::jar_path(),
            &self.content.path,
            false,
            move |t| page(Message::Path(t)),
        )
        .on_submit(page(Message::Add));
        let field = path::with_browse(ui, field, page(Message::Browse));
        let add = text_button(ui, words::add_file())
            .icon(Icon::Plus)
            .on_press(page(Message::Add));
        let find = text_button(ui, words::find())
            .icon(Icon::Search)
            .ghost()
            .on_press(Page::Go(Route::Find {
                site: Site::Modrinth,
                into: Some(Destination::Server(self.name.clone())),
                kind: if dir == "plugins" {
                    ProjectType::Plugin
                } else {
                    ProjectType::Mod
                },
            }));
        let upgrade = text_button(ui, words::upgrade())
            .icon(Icon::ArrowUp)
            .on_press_maybe((!rows.is_empty()).then_some(page(Message::Upgrade)));
        let folder = path::folder(ui, &server.dir.join(dir), Page::Path);
        let bar = row![
            field,
            add,
            known.then_some(upgrade),
            known.then_some(find),
            folder
        ]
        .spacing(8)
        .align_y(Center)
        .wrap();
        let all: Element<_> = if rows.is_empty() {
            ui.muted(words::no_content()).into()
        } else {
            list(
                ui,
                rows.iter().map(|one| {
                    let own = one.icon.as_ref().and_then(|s: &Source| env.images.get(s));
                    let shape = if dir == "plugins" { "server" } else { "chest" };
                    let lead = slot(ui, 40.0, picture(own.unwrap_or_else(|| block(shape)), 40.0));
                    let name = if one.name.is_empty() {
                        &one.file
                    } else {
                        &one.name
                    };
                    let below = format!("{} {}", one.version, one.file);
                    let text = column![
                        clamp(ui, name.as_str(), 1),
                        clamp(ui, sanitize(below.trim()), 1)
                            .size(ui.sm())
                            .color(ui.c.text_muted)
                    ]
                    .width(Fill);
                    let path = one.path.clone();
                    let toggle = switch(ui, words::on(), one.enabled, move |_| {
                        page(Message::Toggle(path.clone()))
                    });
                    let remove = icon_button(
                        ui,
                        Icon::Trash,
                        words::delete_file_button(),
                        true,
                        page(Message::AskRemove(one.path.clone())),
                    );
                    let place = path::small(ui, Act::Show(one.path.clone()), Page::Path);
                    row![lead, text, toggle, remove, place]
                        .spacing(12)
                        .padding([8, 0])
                        .align_y(Center)
                        .into()
                }),
            )
        };
        section(
            ui,
            title,
            Some(rows.len()),
            None,
            column![loads, note, bar, all].spacing(8),
        )
    }
}

pub(super) fn dialog<'a>(env: &'a Env, plan: &'a Plan) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let mut lines: Vec<Element<'a, Page>> = Vec::new();
    let mut ready = false;
    let mut allow = None;
    match &plan.plan {
        None => lines.push(ui.muted(words::planning()).into()),
        Some(Err(e)) => lines.push(ui.muted(e.as_str()).color(ui.c.error.text).into()),
        Some(Ok(found)) => {
            if found.is_empty() {
                lines.push(ui.muted(words::up_to_date()).into());
            }
            for m in &found.upgrades {
                let text = format!(
                    "{}: {} → {}",
                    clean(&m.file),
                    clean(&m.from_version),
                    clean(&m.to_version)
                );
                lines.push(ui.text(text).into());
            }
            for m in &found.added {
                lines.push(ui.text(format!("+ {}", clean(&m.file))).into());
            }
            for problem in &found.problems {
                let text = clean(&problem.to_string());
                lines.push(ui.text(text).color(ui.c.warning.text).into());
            }
            if !found.unknown.is_empty() {
                let text = words::unknown_files(found.unknown.len());
                lines.push(ui.small(text).color(ui.c.text_quiet).into());
            }
            if !found.problems.is_empty() && !found.is_empty() {
                allow = Some(check(ui, words::anyway(), plan.allow, |on| {
                    Page::Content(Message::Allow(on))
                }));
            }
            ready = !found.is_empty() && (found.problems.is_empty() || plan.allow);
        }
    }
    let body = container(dialog::scroll(ui, column(lines).spacing(6)))
        .max_height(env.ui.window.height - 320.0);
    let body = column![body, allow].spacing(12);
    let apply = text_button(ui, words::apply())
        .primary()
        .on_press_maybe(ready.then_some(Page::Content(Message::Apply)));
    form(env, words::plan_title(), body, vec![apply.into()])
}

#[cfg(test)]
mod tests {
    use super::add_jar;

    #[test]
    fn an_added_jar_replaces_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("one.jar");
        std::fs::write(&source, "new").unwrap();
        let mods = temp.path().join("mods");
        add_jar(&source, &mods).unwrap();
        std::fs::write(mods.join("one.jar"), "old").unwrap();
        assert!(add_jar(&source, &mods).is_err());
        assert_eq!(std::fs::read(mods.join("one.jar")).unwrap(), b"old");
        std::fs::rename(mods.join("one.jar"), mods.join("one.jar.disabled")).unwrap();
        assert!(add_jar(&source, &mods).is_err());
        assert!(!mods.join("one.jar").exists());
    }
}
