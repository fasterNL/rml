//! The tab Settings: every field of `rml instance edit`. What is empty is unset.

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::widget::{column, container, row, space, text_editor};
use iced::{Center, Fill};
use rmlib::core::run::Resolution;
use rmlib::extra::instances::{Instances, LaunchSettings};
use rmlib::extra::profiles::InstanceConfig;

use super::load::Data;
use super::{InstancePage, Message as Page, actions};
use crate::gui::effect::Effect;
use crate::gui::icons::Icon;
use crate::gui::pages::Env;
use crate::gui::pages::instance_new::Account;
use crate::gui::pick::{self, Ask};
use crate::gui::rules;
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, instance as words};
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::data::{list, section};
use crate::gui::widgets::dialog;
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::icon_grid::{ensure, icon_grid};
use crate::gui::widgets::input::{self, Segment, segments, select, switch};
use crate::gui::widgets::path;
use crate::gui::widgets::{Element, border};
use crate::shared::command::Invocation;
use crate::shared::text::sanitize;
use crate::shared::{Outcome, error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Icon,
    Version,
    Loader,
    LoaderVersion,
    Ram,
    Profile,
    Username,
    Ely,
    Window,
    Backup,
    Java,
    Jvm,
    Game,
    Wrapper,
    Env,
    Betafix,
    Spawn,
    Versions,
    Assets,
    Libs,
    Auth,
}

/// What each field holds as text; a switch holds `true` or nothing.
type Values = BTreeMap<Key, String>;

#[derive(Default)]
pub struct State {
    saved: Values,
    draft: Values,
    env: text_editor::Content,
    advanced: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Set(Key, String),
    /// A saved account, which also decides about Ely.by.
    Account(Account),
    Browse(Key),
    Picked(Key, crate::gui::pick::Picked),
    Env(text_editor::Action),
    Advanced,
    Discard,
    Save,
}

impl Key {
    fn id(self) -> &'static str {
        match self {
            Self::Icon => "set-icon",
            Self::Version => "set-version",
            Self::Loader => "set-loader",
            Self::LoaderVersion => "set-loader-version",
            Self::Ram => "set-ram",
            Self::Profile => "set-profile",
            Self::Username => "set-username",
            Self::Ely => "set-ely",
            Self::Window => "set-window",
            Self::Backup => "set-backup",
            Self::Java => "set-java",
            Self::Jvm => "set-jvm",
            Self::Game => "set-game",
            Self::Wrapper => "set-wrapper",
            Self::Env => "set-env",
            Self::Betafix => "set-betafix",
            Self::Spawn => "set-spawn",
            Self::Versions => "set-versions",
            Self::Assets => "set-assets",
            Self::Libs => "set-libs",
            Self::Auth => "set-auth",
        }
    }

    /// The label, what it is for and what applies without it.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Icon => (
                words::set_icon(),
                words::set_icon_help(),
                words::set_icon_usual(),
            ),
            Self::Version => (words::set_version(), words::set_version_help(), ""),
            Self::Loader => (
                words::set_loader(),
                words::set_loader_help(),
                words::set_loader_usual(),
            ),
            Self::LoaderVersion => (
                words::set_loader_version(),
                words::set_loader_version_help(),
                words::set_loader_version_usual(),
            ),
            Self::Ram => (words::set_ram(), words::set_ram_help(), "4G"),
            Self::Profile => (
                words::set_profile(),
                words::set_profile_help(),
                words::set_profile_usual(),
            ),
            Self::Username => (
                words::set_username(),
                words::set_username_help(),
                "MusPlayer",
            ),
            Self::Ely => ("Ely.by", words::set_ely_help(), words::set_ely_usual()),
            Self::Window => (
                words::set_window(),
                words::set_window_help(),
                words::set_window_usual(),
            ),
            Self::Backup => (
                words::set_backup(),
                words::set_backup_help(),
                words::set_backup_usual(),
            ),
            Self::Java => ("Java", words::set_java_help(), words::set_java_usual()),
            Self::Jvm => (
                words::set_jvm(),
                words::set_jvm_help(),
                words::set_jvm_usual(),
            ),
            Self::Game => (
                words::set_game(),
                words::set_game_help(),
                words::set_game_usual(),
            ),
            Self::Wrapper => (
                words::set_wrapper(),
                words::set_wrapper_help(),
                words::set_wrapper_usual(),
            ),
            Self::Env => (
                words::set_env(),
                words::set_env_help(),
                words::set_env_usual(),
            ),
            Self::Betafix => (
                words::set_betafix(),
                words::set_betafix_help(),
                words::set_betafix_usual(),
            ),
            Self::Spawn => (
                words::set_spawn(),
                words::set_spawn_help(),
                words::set_spawn_usual(),
            ),
            Self::Versions => (
                words::set_versions(),
                words::set_versions_help(),
                words::set_versions_usual(),
            ),
            Self::Assets => (
                words::set_assets(),
                words::set_assets_help(),
                words::set_assets_usual(),
            ),
            Self::Libs => (
                words::set_libs(),
                words::set_libs_help(),
                words::set_libs_usual(),
            ),
            Self::Auth => (
                words::set_auth(),
                words::set_auth_help(),
                words::set_auth_usual(),
            ),
        }
    }

    /// The option of `rml instance edit`, and the word of `--unset`.
    fn flag(self) -> &'static str {
        match self {
            Self::Icon => "icon",
            Self::Version => "version",
            Self::Loader | Self::LoaderVersion => "loader",
            Self::Ram => "ram",
            Self::Profile => "profile",
            Self::Username => "username",
            Self::Ely => "ely",
            Self::Window => "window",
            Self::Backup => "backup-worlds",
            Self::Java => "java",
            Self::Jvm => "jvm-args",
            Self::Game => "game-args",
            Self::Wrapper => "wrapper",
            Self::Env => "env",
            Self::Betafix => "betafix",
            Self::Spawn => "spawn-path",
            Self::Versions => "versions",
            Self::Assets => "assets",
            Self::Libs => "libs",
            Self::Auth => "auth-path",
        }
    }
}

fn values(data: &Data) -> Values {
    let config = &data.instance.config;
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let path = |value: &Option<PathBuf>| {
        value
            .as_ref()
            .map_or_else(String::new, |p| p.display().to_string())
    };
    let on = |value: Option<bool>| if value == Some(true) { "true" } else { "" }.to_string();
    let stored = data.settings.as_ref().cloned().unwrap_or_default();
    let loader = data.instance.loader();
    let release = loader.map_or("", |(_, r)| r);
    let profile = config.profile == Some(true);
    let user = text(&config.username);
    let env = stored.env.iter().map(|(k, v)| format!("{k}={v}"));
    BTreeMap::from([
        (Key::Icon, data.icon.clone().unwrap_or_default()),
        (Key::Version, text(&config.version_id)),
        (Key::Loader, loader.map_or("", |(l, _)| l.id()).to_string()),
        (
            Key::LoaderVersion,
            if release == "latest" { "" } else { release }.to_string(),
        ),
        (Key::Ram, text(&config.ram)),
        (
            Key::Profile,
            if profile { user.clone() } else { String::new() },
        ),
        (Key::Username, if profile { String::new() } else { user }),
        (Key::Ely, on(config.ely)),
        (
            Key::Window,
            stored
                .window
                .map_or_else(String::new, |w| format!("{}x{}", w.width, w.height)),
        ),
        (
            Key::Backup,
            data.keep.map_or_else(String::new, |k| k.to_string()),
        ),
        (Key::Java, path(&config.java)),
        (Key::Jvm, text(&config.jvm_args)),
        (Key::Game, text(&config.game_args)),
        (Key::Wrapper, text(&stored.wrapper)),
        (Key::Env, env.collect::<Vec<_>>().join("\n")),
        (Key::Betafix, on(config.betafix)),
        (Key::Spawn, path(&config.spawn_path)),
        (Key::Versions, path(&config.versions)),
        (Key::Assets, path(&config.assets)),
        (Key::Libs, path(&config.libs)),
        (Key::Auth, path(&config.auth_path)),
    ])
}

fn value(values: &Values, key: Key) -> &str {
    values.get(&key).map_or("", String::as_str)
}

fn window(text: &str) -> Option<Resolution> {
    let (width, height) = text.split_once('x')?;
    let side = |s: &str| s.parse::<u32>().ok().filter(|n| *n > 0);
    Some(Resolution {
        width: side(width)?,
        height: side(height)?,
    })
}

fn variables(text: &str) -> Outcome<BTreeMap<String, String>> {
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    lines
        .map(|line| crate::cli::commands::launch_args::parse_env(line).map_err(error))
        .collect()
}

/// What is wrong with what was typed.
fn check(draft: &Values) -> Result<(), String> {
    let at = |key| value(draft, key);
    let ram = at(Key::Ram);
    if !ram.is_empty() && rules::memory(ram).is_none() {
        return Err(strings::memory_wrong().into());
    }
    if !at(Key::Window).is_empty() && window(at(Key::Window)).is_none() {
        return Err(words::bad_window().into());
    }
    if at(Key::Version).is_empty() {
        return Err(words::bad_version().into());
    }
    let keep = at(Key::Backup);
    if !keep.is_empty() && !keep.parse::<u32>().is_ok_and(|n| n > 0) {
        return Err(words::bad_backup().into());
    }
    variables(at(Key::Env))?;
    Ok(())
}

/// Stores what differs between `saved` and `draft`; the rest stays as it is now.
fn store(instances: &Instances, name: &str, saved: &Values, draft: &Values) -> Outcome<String> {
    let changed = |key| value(saved, key) != value(draft, key);
    let new = |key| value(draft, key);
    let text = |key| Some(new(key).to_string()).filter(|v| !v.is_empty());
    let path = |key| text(key).map(musutils::fs::expand);
    let on = |key| (new(key) == "true").then_some(true);
    let mut instance = instances.get(name).map_err(error)?;
    let before = instance.config.clone();
    let config: &mut InstanceConfig = &mut instance.config;
    if changed(Key::Version) {
        // NeoForge releases belong to one game version
        if config.neoforge.is_some() && !changed(Key::LoaderVersion) {
            config.neoforge = Some("latest".into());
        }
        if config.forge.is_some() && !changed(Key::LoaderVersion) {
            config.forge = Some("latest".into());
        }
        config.version_id = text(Key::Version);
    }
    if changed(Key::Loader) || changed(Key::LoaderVersion) {
        config.clear_loader();
        let release = Some(text(Key::LoaderVersion).unwrap_or_else(|| "latest".into()));
        match new(Key::Loader) {
            "fabric" => config.fabric = release,
            "quilt" => config.quilt = release,
            "neoforge" => config.neoforge = release,
            "forge" => config.forge = release,
            _ => {}
        }
    }
    if changed(Key::Ram) {
        config.ram = text(Key::Ram).and_then(|ram| rules::memory(&ram));
    }
    if changed(Key::Profile) || changed(Key::Username) {
        (config.username, config.profile) = match text(Key::Profile) {
            Some(profile) => (Some(profile), Some(true)),
            None => (text(Key::Username), None),
        };
    }
    if changed(Key::Ely) {
        config.ely = on(Key::Ely);
    }
    if changed(Key::Betafix) {
        config.betafix = on(Key::Betafix);
    }
    if changed(Key::Java) {
        config.java =
            text(Key::Java).map(|j| crate::cli::commands::instance::java_setting(j.into()));
    }
    if changed(Key::Jvm) {
        config.jvm_args = text(Key::Jvm);
    }
    if changed(Key::Game) {
        config.game_args = text(Key::Game);
    }
    if changed(Key::Spawn) {
        config.spawn_path = path(Key::Spawn);
    }
    if changed(Key::Versions) {
        config.versions = path(Key::Versions);
    }
    if changed(Key::Assets) {
        config.assets = path(Key::Assets);
    }
    if changed(Key::Libs) {
        config.libs = path(Key::Libs);
    }
    if changed(Key::Auth) {
        config.auth_path = path(Key::Auth);
    }
    let launch = [Key::Wrapper, Key::Env, Key::Window]
        .into_iter()
        .any(changed);
    let settings = if launch {
        // Broken stored settings can still be replaced
        let mut settings: LaunchSettings = instances.launch_settings(name).unwrap_or_default();
        if changed(Key::Wrapper) {
            settings.wrapper = text(Key::Wrapper).filter(|w| !w.trim().is_empty());
        }
        if changed(Key::Env) {
            settings.env = variables(new(Key::Env))?;
        }
        if changed(Key::Window) {
            settings.window = window(new(Key::Window));
        }
        // Refused before anything is written
        settings.apply(&mut Default::default()).map_err(error)?;
        Some(settings)
    } else {
        None
    };
    if *config != before {
        instances.save(&instance).map_err(error)?;
    }
    if let Some(settings) = settings {
        instances
            .set_launch_settings(name, &settings)
            .map_err(error)?;
    }
    if changed(Key::Backup) {
        let keep = new(Key::Backup).parse().ok();
        instances.set_world_backup_keep(name, keep).map_err(error)?;
    }
    let mut done = words::saved().to_string();
    if changed(Key::Icon) {
        let icon = text(Key::Icon);
        if let Some(icon) = &icon {
            // A failure shows below, as that of the icon itself
            let _ = ensure(icon);
        }
        let changed = instances.set_icon(name, icon.as_deref()).map_err(error)?;
        if let Some(e) = changed.shortcut_error {
            done = words::icon_kept(&done, &error(e));
        }
    }
    Ok(done)
}

impl State {
    /// Takes what was read; what the user changed and did not save yet stays.
    pub(super) fn loaded(&mut self, data: &Data, _: &Env) {
        let new = values(data);
        let draft = new
            .iter()
            .map(|(key, value)| {
                let typed = self.draft.get(key);
                let kept = typed.filter(|typed| self.saved.get(key) != Some(*typed));
                (*key, kept.unwrap_or(value).clone())
            })
            .collect();
        self.saved = new;
        self.set_draft(draft);
    }

    fn set_draft(&mut self, draft: Values) {
        let env = value(&draft, Key::Env);
        if self.env.text().trim_end() != env {
            self.env = text_editor::Content::with_text(env);
        }
        self.draft = draft;
    }

    fn dirty(&self) -> bool {
        self.draft != self.saved
    }

    /// The command that would do the same.
    fn command(&self, name: &str) -> String {
        let mut args = vec!["instance".to_string(), "edit".into(), name.to_string()];
        let mut unset: Vec<&str> = Vec::new();
        let changed = |key: &Key| value(&self.saved, *key) != value(&self.draft, *key);
        for (key, new) in self.draft.iter().filter(|(key, _)| changed(key)) {
            match key {
                Key::Loader if new.is_empty() => unset.push("loader"),
                Key::Loader => {}
                _ if new.is_empty() && *key != Key::LoaderVersion => unset.push(key.flag()),
                Key::LoaderVersion => {}
                Key::Ely | Key::Betafix => args.push(format!("--{}", key.flag())),
                Key::Env => {
                    for line in new.lines().filter(|l| !l.trim().is_empty()) {
                        args.extend(["--env".into(), line.to_string()]);
                    }
                }
                _ => args.extend([format!("--{}", key.flag()), new.clone()]),
            }
        }
        let loader = value(&self.draft, Key::Loader);
        if !loader.is_empty() && (changed(&Key::Loader) || changed(&Key::LoaderVersion)) {
            args.push(format!("--{loader}"));
            let release = value(&self.draft, Key::LoaderVersion);
            args.extend((!release.is_empty()).then(|| release.to_string()));
        }
        if !unset.is_empty() {
            args.extend(["--unset".into(), unset.join(",")]);
        }
        Invocation::new(args).shown
    }
}

impl InstancePage {
    pub(super) fn settings_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        match message {
            Message::Browse(key) => {
                let ask = match key {
                    Key::Java => Ask::file(paths::file()),
                    _ => Ask::folder(paths::folder()),
                };
                return pick::ask(env, ask, move |picked| {
                    Page::Settings(Message::Picked(key, picked))
                });
            }
            Message::Picked(key, picked) => {
                return pick::then(picked, |path| {
                    self.settings_update(Message::Set(key, path), env)
                });
            }
            Message::Set(key, value) => {
                if key == Key::Loader {
                    // A release belongs to one loader
                    let saved = &self.settings.saved;
                    let same = self::value(saved, key) == value;
                    let release = self::value(saved, Key::LoaderVersion);
                    let release = if same { release } else { "" }.to_string();
                    self.settings.draft.insert(Key::LoaderVersion, release);
                }
                self.settings.draft.insert(key, value);
            }
            Message::Account(account) => {
                if !account.name.is_empty() {
                    let ely = if account.ely { "true" } else { "" };
                    self.settings.draft.insert(Key::Ely, ely.into());
                }
                self.settings.draft.insert(Key::Profile, account.name);
            }
            Message::Env(action) => {
                let state = &mut self.settings;
                state.env.perform(action);
                let text = state.env.text().trim_end().to_string();
                state.draft.insert(Key::Env, text);
            }
            Message::Advanced => self.settings.advanced = !self.settings.advanced,
            Message::Discard => {
                let saved = self.settings.saved.clone();
                self.settings.set_draft(saved);
            }
            Message::Save => {
                for text in self.settings.draft.values_mut() {
                    let trimmed = text.trim();
                    if trimmed.len() != text.len() {
                        *text = trimmed.to_string();
                    }
                }
                if let Err(e) = check(&self.settings.draft) {
                    return Effect::toast(Kind::Warning, e);
                }
                let (saved, draft) = (self.settings.saved.clone(), self.settings.draft.clone());
                let name = self.name.clone();
                let title = format!("{} {}", words::save(), sanitize(&name));
                return self.job_while_open(env, title, move |instances| {
                    store(&instances, &name, &saved, &draft)
                });
            }
        }
        Effect::none()
    }

    pub(super) fn settings_view<'a>(&'a self, env: &'a Env, data: &'a Data) -> Element<'a, Page> {
        let ui = &env.ui;
        let group = |title: &'a str, end, keys: &[Key]| {
            let rows = keys.iter().map(|key| self.setting(env, data, *key));
            section(ui, title, None, end, list(ui, rows))
        };
        let show = text_button(ui, words::show_text())
            .small()
            .ghost()
            .icon(Icon::File)
            .on_press(Page::Actions(actions::Message::Show));
        let broken = data
            .settings
            .as_ref()
            .err()
            .map(|e| feedback::banner(ui, Kind::Error, words::unreadable_settings(), e, None));
        let open = self.settings.advanced;
        let advanced = text_button(ui, words::advanced())
            .ghost()
            .icon(if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            })
            .on_press(Page::Settings(Message::Advanced));
        let rows = open.then(|| {
            let keys = [
                Key::Java,
                Key::Jvm,
                Key::Game,
                Key::Wrapper,
                Key::Env,
                Key::Betafix,
                Key::Spawn,
                Key::Versions,
                Key::Assets,
                Key::Libs,
                Key::Auth,
            ];
            list(ui, keys.iter().map(|key| self.setting(env, data, *key)))
        });
        let content = column![
            broken,
            group(
                words::general(),
                Some(show.into()),
                &[Key::Icon, Key::Version, Key::Loader, Key::LoaderVersion]
            ),
            group(
                words::game(),
                None,
                &[
                    Key::Ram,
                    Key::Profile,
                    Key::Username,
                    Key::Ely,
                    Key::Window,
                    Key::Backup
                ]
            ),
            column![advanced, rows].spacing(8),
        ]
        .spacing(32)
        .padding(iced::Padding::ZERO.right(16).bottom(16));
        let save = self.settings.dirty().then(|| {
            let command = self.settings.command(&self.name);
            let copy = text_button(ui, words::copy_command())
                .small()
                .ghost()
                .icon(Icon::Copy)
                .on_press(Page::Copy(command.clone()));
            let discard =
                text_button(ui, words::discard()).on_press(Page::Settings(Message::Discard));
            let save = text_button(ui, words::save())
                .icon(Icon::Check)
                .primary()
                .on_press(Page::Settings(Message::Save));
            column![
                crate::gui::widgets::rule(ui),
                row![
                    container(
                        crate::gui::widgets::clamp::clamp(ui, command, 1).font(ui.fonts.mono)
                    )
                    .width(Fill),
                    copy
                ]
                .spacing(8)
                .align_y(Center),
                row![
                    ui.muted(words::only_changed()),
                    space().width(Fill),
                    discard,
                    save
                ]
                .spacing(8)
                .align_y(Center)
            ]
            .spacing(8)
        });
        column![dialog::scroll(ui, content).height(Fill), save]
            .height(Fill)
            .into()
    }

    fn setting<'a>(&'a self, env: &'a Env, data: &'a Data, key: Key) -> Element<'a, Page> {
        let ui = &env.ui;
        let (label, help, default) = key.words();
        let account_ely = value(&self.settings.draft, Key::Ely) == "true";
        let value = value(&self.settings.draft, key);
        let set = move |v: String| Page::Settings(Message::Set(key, v));
        let choose = |choices: &[(&'static str, &'static str)]| {
            let chosen = choices.iter().position(|(v, _)| *v == value);
            let chosen = chosen.unwrap_or(choices.len());
            let owned: Vec<&'static str> = choices.iter().map(|(v, _)| *v).collect();
            let segments_of = choices
                .iter()
                .enumerate()
                .map(|(n, (_, word))| (n, Segment::Word(word)));
            segments(
                ui,
                segments_of.collect::<Vec<_>>(),
                chosen,
                move |n: usize| set(owned[n].to_string()),
            )
        };
        let control: Element<'a, Page> = match key {
            Key::Icon => icon_grid(
                ui,
                &env.images,
                &data.icons,
                Some(value).filter(|name| !name.is_empty()),
                move |name: Option<String>| set(name.unwrap_or_default()),
            ),
            Key::Loader => choose(&[
                ("", words::no_loader()),
                ("fabric", "Fabric"),
                ("quilt", "Quilt"),
                ("neoforge", "NeoForge"),
                ("forge", "Forge"),
            ]),
            Key::Ely | Key::Betafix => {
                let on = value == "true";
                let word = if on { words::on() } else { words::off() };
                switch(ui, word, on, move |on| {
                    set(if on { "true".into() } else { String::new() })
                })
            }
            Key::Profile if !data.profiles.is_empty() => {
                let none = Account {
                    name: String::new(),
                    ely: false,
                };
                let chosen = match value {
                    "" => none.clone(),
                    name => Account {
                        name: name.to_string(),
                        ely: account_ely,
                    },
                };
                let accounts = std::iter::once(none).chain(data.profiles.iter().cloned());
                select(ui, accounts.collect(), Some(chosen), |account| {
                    Page::Settings(Message::Account(account))
                })
            }
            Key::Env => {
                let (background, line, radius) = (ui.c.sunken, ui.c.line, ui.size.radius);
                let (ink, quiet, picked) = (ui.c.text, ui.c.text_quiet, ui.c.hover);
                text_editor(&self.settings.env)
                    .id(key.id())
                    .placeholder(strings::nothing())
                    .font(ui.fonts.mono)
                    .size(ui.sm())
                    .height(72)
                    .on_action(|action| Page::Settings(Message::Env(action)))
                    .style(move |_, _| text_editor::Style {
                        background: background.into(),
                        border: border(line, radius),
                        placeholder: quiet,
                        value: ink,
                        selection: picked,
                    })
                    .into()
            }
            _ => {
                let field = input::field(ui, key.id(), default, value, false, set)
                    .on_submit(Page::Settings(Message::Save));
                match key {
                    Key::Java
                    | Key::Spawn
                    | Key::Versions
                    | Key::Assets
                    | Key::Libs
                    | Key::Auth => {
                        path::with_browse(ui, field, Page::Settings(Message::Browse(key)))
                    }
                    _ => field.into(),
                }
            }
        };
        // No room for it beside five loaders, and Vanilla is the default
        let resets = !matches!(key, Key::Version | Key::Loader);
        let reset = (!value.is_empty() && resets).then(|| {
            text_button(ui, words::default())
                .small()
                .ghost()
                .icon(Icon::Undo)
                .on_press(set(String::new()))
        });
        let about = column![
            ui.text(label).font(ui.fonts.medium),
            ui.small(help),
            (!default.is_empty()).then(|| ui.small(words::default_is(default))),
        ]
        .spacing(2);
        let control = row![container(control).width(Fill), reset]
            .spacing(8)
            .align_y(Center);
        let narrow = ui.page_width() < 640.0;
        let content: Element<'a, Page> = if narrow {
            column![about, control].spacing(8).into()
        } else {
            row![
                about.width(iced::Length::FillPortion(5)),
                control.width(iced::Length::FillPortion(6))
            ]
            .spacing(16)
            .align_y(Center)
            .into()
        };
        container(content).padding([ui.size.row_y, 0.0]).into()
    }
}
