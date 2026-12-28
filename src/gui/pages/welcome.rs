//! The first run. What is chosen here is written when the user finishes, and not
//! before.

use std::path::{Path, PathBuf};

use iced::widget::{column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::Instances;
use rmlib::extra::profiles::{
    DefaultAccount, InstanceConfig, add_offline_player_at, set_default_account_at,
};

use super::{Env, Header, Page, blocking};
use crate::gui::effect::{Do, Effect};
use crate::gui::pick::{self, Ask};
use crate::gui::prefs::{Change, Mode};
use crate::gui::route::{Route, Section};
use crate::gui::strings::{self, welcome as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::theme::files::Themes;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::forms::{card, check, command};
use crate::gui::widgets::input::{Segment, field, labelled, segments, select};
use crate::gui::widgets::path;
use crate::shared::{Outcome, error};

/// Whether nothing is set up yet.
pub fn first_run() -> bool {
    !musutils::fs::config::config_path("rml", "paths.json").exists()
}

const ROOT: &str = "~/rml";
/// The keys of `paths.json` and their folders in the main one.
const FOLDERS: [(&str, &str); 7] = [
    ("versions_path", "versions"),
    ("assets_path", "assets"),
    ("libs_path", "libs"),
    ("auth_path", "auth"),
    ("runtime_path", "runtime"),
    ("instances_path", "instances"),
    ("servers_path", "servers"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Folders,
    Account,
    Look,
    Instance,
}

impl Step {
    const ALL: [Self; 4] = [Self::Folders, Self::Account, Self::Look, Self::Instance];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loader {
    #[default]
    Vanilla,
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl std::fmt::Display for Loader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Vanilla => words::vanilla(),
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::NeoForge => "NeoForge",
            Self::Forge => "Forge",
        })
    }
}

/// What finishing makes.
#[derive(Clone, Debug, Default)]
struct Plan {
    root: String,
    offline: String,
    /// Name, version and loader of the first instance.
    instance: Option<(String, String, Loader)>,
}

pub struct Welcome {
    step: Step,
    root: String,
    /// What the check of this computer said.
    checked: Vec<String>,
    microsoft: bool,
    offline: String,
    theme: Option<String>,
    mode: Option<Mode>,
    /// How it looked before anything was tried.
    was: Option<(String, Mode)>,
    name: String,
    version: Option<String>,
    loader: Loader,
    /// `None` while the list is fetched.
    versions: Option<Outcome<Vec<String>>>,
}

impl Default for Welcome {
    fn default() -> Self {
        Self {
            step: Step::Folders,
            root: ROOT.into(),
            checked: Vec::new(),
            microsoft: false,
            offline: String::new(),
            theme: None,
            mode: None,
            was: None,
            name: crate::gui::strings::my_world().into(),
            version: None,
            loader: Loader::Vanilla,
            versions: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Root(String),
    BrowseRoot,
    PickedRoot(crate::gui::pick::Picked),
    Check,
    Checked(Outcome<Vec<String>>),
    Microsoft(bool),
    Offline(String),
    Theme(String),
    Mode(Mode),
    Name(String),
    Version(String),
    Loader(Loader),
    Versions(Outcome<Vec<String>>),
    Fetch,
    Back,
    Next,
    CopyCompletions,
    Skip,
    SkipAll,
}

/// What to do with the line for completions, and the line.
fn completions() -> (&'static str, &'static str) {
    if cfg!(windows) {
        (
            words::completions_powershell_about(),
            words::completions_powershell(),
        )
    } else {
        (words::completions_about(), words::completions())
    }
}

fn full(root: &str) -> Option<PathBuf> {
    let path = musutils::fs::expand(root.trim());
    super::is_full(root).then_some(path)
}

/// Looks without writing anything.
fn check_computer(root: &Path) -> Outcome<Vec<String>> {
    let found = root.ancestors().find(|dir| dir.exists());
    let writable = found
        .and_then(|dir| std::fs::metadata(dir).ok())
        .is_some_and(|m| m.is_dir() && !m.permissions().readonly());
    let java = std::process::Command::new("java")
        .arg("-version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stderr);
            crate::shared::text::clean(text.lines().next().unwrap_or_default())
        });
    Ok(vec![
        if writable {
            words::writable()
        } else {
            words::not_writable()
        }
        .to_string(),
        java.map_or_else(|| words::no_java().to_string(), |java| words::java(&java)),
    ])
}

/// Writes the settings file and what goes with it.
fn configure(root: &str) -> Outcome<()> {
    rmlib::core::config::init(false).map_err(error)?;
    let root = root.trim().trim_end_matches('/');
    if root != ROOT {
        for (key, folder) in FOLDERS {
            let value = format!("{root}/{folder}");
            rmlib::core::config::set_path(key, Some(&value)).map_err(error)?;
        }
    }
    crate::themes::install(false).map_err(error)?;
    crate::icons::install(false).map_err(error)
}

/// The account and the instance of the plan.
fn create(plan: &Plan, auth: &Path, instances: &Instances) -> Outcome<()> {
    let offline = plan.offline.trim();
    if !offline.is_empty() {
        add_offline_player_at(Some(auth), offline).map_err(error)?;
        let account = DefaultAccount::Offline {
            username: offline.to_string(),
        };
        set_default_account_at(Some(auth), &account).map_err(error)?;
    }
    if let Some((name, version, loader)) = &plan.instance {
        let latest = |one| (*loader == one).then(|| "latest".to_string());
        let config = InstanceConfig {
            version_id: Some(version.clone()),
            fabric: latest(Loader::Fabric),
            quilt: latest(Loader::Quilt),
            neoforge: latest(Loader::NeoForge),
            forge: latest(Loader::Forge),
            username: (!offline.is_empty()).then(|| offline.to_string()),
            ..InstanceConfig::default()
        };
        instances.create(name.trim(), &config).map_err(error)?;
    }
    Ok(())
}

impl Welcome {
    fn fetch(&mut self, env: &Env) -> Effect<Message> {
        self.versions = None;
        // No network in tests
        if env.sandbox().is_some() {
            return Effect::none();
        }
        Do::Run(Task::future(async {
            let list = rmlib::core::version::fetch_list().await.map_err(error);
            Message::Versions(list.map(|list| {
                list.iter()
                    .filter(|v| v["type"] == "release")
                    .filter_map(|v| v["id"].as_str().map(crate::shared::text::sanitize))
                    .collect()
            }))
        }))
        .into()
    }

    /// Everything is chosen: the only place that writes.
    fn finish(&mut self, env: &Env, instance: bool) -> Effect<Message> {
        let plan = Plan {
            root: self.root.clone(),
            offline: self.offline.clone(),
            instance: self
                .version
                .clone()
                .filter(|_| instance && !self.name.trim().is_empty())
                .map(|version| (self.name.clone(), version, self.loader)),
        };
        let sandbox = env.sandbox();
        let instances = env.instances();
        let work = move || {
            let (auth, instances) = match &sandbox {
                Some(dir) => (dir.join("auth"), instances()?),
                None => {
                    configure(&plan.root)?;
                    let paths = rmlib::core::config::Paths::load().map_err(error)?;
                    (paths.auth_pathbuf(), Instances::load().map_err(error)?)
                }
            };
            create(&plan, &auth, &instances)?;
            Ok(String::new())
        };
        let job = Job::files(words::setting_up(), Changed::Library, work);
        let next = if self.microsoft {
            Route::AddAccount
        } else {
            Route::Section(Section::Home)
        };
        let mut effect = Effect::from(Do::Start(job));
        // What was only shown until now
        if let Some(theme) = self.theme.clone() {
            effect = effect.and(Do::Set(Change::Theme(theme)));
        }
        if let Some(mode) = self.mode {
            effect = effect.and(Do::Set(Change::Mode(mode)));
        }
        effect.and(Do::Go(next))
    }

    fn remember(&mut self, env: &Env) {
        let now = || (env.prefs.theme.clone(), env.prefs.mode);
        self.was.get_or_insert_with(now);
    }

    /// Shows again what there was before a theme was tried.
    fn forget_look(&mut self) -> Effect<Message> {
        (self.theme, self.mode) = (None, None);
        match self.was.take() {
            Some((theme, mode)) => Effect::from(Do::PreviewPref(Change::Theme(theme)))
                .and(Do::PreviewPref(Change::Mode(mode))),
            None => Effect::none(),
        }
    }

    fn advance(&mut self, env: &Env, keep: bool) -> Effect<Message> {
        match self.step {
            Step::Folders => {
                if full(&self.root).is_none() {
                    return Effect::none();
                }
                self.step = Step::Account;
            }
            Step::Account => self.step = Step::Look,
            Step::Look => {
                self.step = Step::Instance;
                if !matches!(self.versions, Some(Ok(_))) {
                    return self.fetch(env);
                }
            }
            Step::Instance => return self.finish(env, keep),
        }
        Effect::none()
    }
}

impl Page for Welcome {
    type Message = Message;

    fn open(&mut self, _: &Route, _: &Env) -> Effect<Message> {
        *self = Self::default();
        Effect::none()
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::BrowseRoot => {
                let ask = Ask::folder(words::root()).from(&self.root);
                return pick::ask(env, ask, Message::PickedRoot);
            }
            Message::PickedRoot(picked) => {
                return pick::then(picked, |path| self.update(Message::Root(path), env));
            }
            Message::Root(root) => {
                (self.root, self.checked) = (root, Vec::new());
            }
            Message::Check => {
                if let Some(root) = full(&self.root) {
                    return blocking(move || check_computer(&root), Message::Checked);
                }
            }
            Message::Checked(result) => {
                self.checked = result.unwrap_or_else(|e| vec![e]);
            }
            Message::Microsoft(on) => self.microsoft = on,
            Message::Offline(name) => self.offline = name.chars().take(16).collect(),
            Message::Theme(theme) => {
                self.remember(env);
                self.theme = Some(theme.clone());
                return Do::PreviewPref(Change::Theme(theme)).into();
            }
            Message::Mode(mode) => {
                self.remember(env);
                self.mode = Some(mode);
                return Do::PreviewPref(Change::Mode(mode)).into();
            }
            Message::Name(name) => self.name = name,
            Message::Version(version) => self.version = Some(version),
            Message::Loader(loader) => self.loader = loader,
            Message::Versions(list) => {
                if let Ok(list) = &list {
                    self.version = list.first().cloned();
                }
                self.versions = Some(list);
            }
            Message::Fetch => return self.fetch(env),
            Message::Back => {
                let at = Step::ALL.iter().position(|s| *s == self.step).unwrap_or(0);
                self.step = Step::ALL[at.saturating_sub(1)];
            }
            Message::CopyCompletions => {
                let (_, line) = completions();
                return Do::Run(iced::clipboard::write(line.to_string())).into();
            }
            Message::Next => return self.advance(env, true),
            Message::Skip => {
                match self.step {
                    Step::Folders => self.root = ROOT.into(),
                    Step::Account => {
                        (self.microsoft, self.offline) = (false, String::new());
                    }
                    Step::Look => {
                        let back = self.forget_look();
                        return back.and_all(self.advance(env, false));
                    }
                    Step::Instance => {}
                }
                return self.advance(env, false);
            }
            Message::SkipAll => {
                let go = Do::Go(Route::Section(Section::Home));
                return self.forget_look().and(go);
            }
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let skip = text_button(&env.ui, words::skip_all())
            .ghost()
            .on_press(Message::SkipAll);
        Header {
            subtitle: words::about().into(),
            actions: vec![skip.into()],
            ..Header::new(words::title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let steps = Step::ALL.iter().zip(words::steps()).enumerate();
        let steps = steps.map(|(n, (step, name))| {
            let text = ui.text(format!("{}  {name}", n + 1));
            if *step == self.step {
                text.font(ui.fonts.bold).color(ui.c.accent_text).into()
            } else {
                text.color(ui.c.text_quiet).into()
            }
        });
        let last = self.step == Step::Instance;
        let ready = match self.step {
            Step::Folders => full(&self.root).is_some(),
            Step::Instance => self.version.is_some() && !self.name.trim().is_empty(),
            _ => true,
        };
        let back = (self.step != Step::Folders).then(|| {
            text_button(ui, words::back())
                .ghost()
                .on_press(Message::Back)
        });
        let skip = text_button(
            ui,
            if last {
                words::skip_finish()
            } else {
                words::skip()
            },
        )
        .ghost()
        .on_press(Message::Skip);
        let next = text_button(ui, if last { words::finish() } else { words::next() })
            .primary()
            .on_press_maybe(ready.then_some(Message::Next));
        let foot = row![back, space().width(Fill), skip, next]
            .spacing(8)
            .align_y(Center);
        let content = column![
            row(steps).spacing(24).wrap(),
            card(ui, self.step_view(env)),
            foot
        ]
        .spacing(20);
        container(container(content).max_width(640))
            .center_x(Fill)
            .into()
    }
}

impl Welcome {
    fn step_view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let head = |title: &'a str, about: &'a str| {
            column![ui.heading(title, crate::gui::theme::XL), ui.muted(about)].spacing(6)
        };
        match self.step {
            Step::Folders => {
                let wrong = full(&self.root).is_none().then_some(words::root_wrong());
                let input = field(
                    ui,
                    "welcome-root",
                    ROOT,
                    &self.root,
                    wrong.is_some(),
                    Message::Root,
                );
                let root = self.root.trim().trim_end_matches('/');
                let folders = FOLDERS.map(|(_, folder)| {
                    ui.small(format!("{root}/{folder}"))
                        .font(ui.fonts.mono)
                        .into()
                });
                let checked = self.checked.iter().map(|l| ui.small(l.as_str()).into());
                let (about, line) = completions();
                column![
                    head(words::folders(), words::folders_about()),
                    labelled(
                        ui,
                        words::root(),
                        path::with_browse(ui, input, Message::BrowseRoot),
                        Some(words::root_help()),
                        wrong
                    ),
                    column(folders),
                    text_button(ui, words::check())
                        .small()
                        .on_press(Message::Check),
                    column(checked),
                    ui.small(about),
                    command(ui, line.into(), Message::CopyCompletions)
                ]
            }
            Step::Account => {
                let input = field(
                    ui,
                    "welcome-name",
                    "MusPlayer",
                    &self.offline,
                    false,
                    Message::Offline,
                );
                column![
                    head(words::account(), words::account_about()),
                    check(ui, words::microsoft(), self.microsoft, Message::Microsoft),
                    labelled(ui, words::name(), input, Some(words::name_help()), None)
                ]
            }
            Step::Look => {
                let themes = Themes::bundled().names().into_iter().map(|name| {
                    let on = env.prefs.theme.eq_ignore_ascii_case(&name);
                    let button = text_button(ui, name.clone()).on_press(Message::Theme(name));
                    if on {
                        button.primary().into()
                    } else {
                        button.into()
                    }
                });
                let modes = [
                    (Mode::Dark, Segment::Word(words::dark())),
                    (Mode::Light, Segment::Word(words::light())),
                    (Mode::System, Segment::Word(words::system())),
                ];
                column![
                    head(words::look(), words::look_about()),
                    row(themes).spacing(8).wrap(),
                    segments(ui, modes, env.prefs.mode, Message::Mode)
                ]
            }
            Step::Instance => {
                let content = column![head(words::instance(), words::instance_about())];
                match &self.versions {
                    None => content.push(ui.muted(words::loading())),
                    Some(Err(e)) => content
                        .push(ui.text(words::no_versions()))
                        .push(ui.small(e.as_str()).color(ui.c.error.text))
                        .push(
                            text_button(ui, strings::try_again())
                                .small()
                                .on_press(Message::Fetch),
                        ),
                    Some(Ok(list)) => {
                        let name =
                            field(ui, "welcome-instance", "", &self.name, false, Message::Name);
                        let versions =
                            select(ui, list.clone(), self.version.clone(), Message::Version);
                        let loaders = vec![
                            Loader::Vanilla,
                            Loader::Fabric,
                            Loader::Quilt,
                            Loader::NeoForge,
                            Loader::Forge,
                        ];
                        let loaders = select(ui, loaders, Some(self.loader), Message::Loader);
                        content
                            .push(labelled(ui, words::instance_name(), name, None, None))
                            .push(
                                row![
                                    labelled(ui, words::version(), versions, None, None),
                                    labelled(ui, words::loader(), loaders, None, None)
                                ]
                                .spacing(12),
                            )
                    }
                }
            }
        }
        .spacing(14)
        .into()
    }
}
