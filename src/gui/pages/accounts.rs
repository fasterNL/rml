//! Accounts to play with, and the login of the Ely.by site.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use iced::task::Handle;
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::core::auth::{self, DeviceCode};
use rmlib::extra::ely;
use rmlib::extra::ely::skins::{
    ElySession, ElySkins, SiteAccounts, add_site_at, forget_site_at, is_unnamed_site, link_site_at,
    name_current_site_at, select_site_at, site_accounts_at,
};
use rmlib::extra::instances::Instances;
use rmlib::extra::profiles::{self, DefaultAccount, Profile, ProfileKind};

use super::{Env, Header, Page, SiteChoice, blocking};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::secret::{Secret, safe};
use crate::gui::strings::{self, accounts as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{link, text_button};
use crate::gui::widgets::data::{badge, properties, section};
use crate::gui::widgets::dialog::{Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::forms::{card, choice_row, mark_slot};
use crate::gui::widgets::input::{field, labelled, select};
use crate::gui::widgets::menu::{Item, menu};
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::accounts::{self, AccountRow, SiteRow};
use crate::shared::text::sanitize;
use crate::shared::{Outcome, error};

const SITE: &str = "https://ely.by/";
const FIRST: &str = "account-first";

/// A saved account and what uses it.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub row: AccountRow,
    pub used_by: Vec<String>,
    /// A saved profile that can renew its session.
    pub renews: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Loaded {
    pub entries: Vec<Arc<Entry>>,
    pub instances: Vec<String>,
    /// The Microsoft session of the login commands is there.
    pub machine: bool,
    /// The saved accounts of the skin site.
    pub sites: SiteAccounts,
}

/// Reads everything; to be called in the background.
fn load(dir: Option<&Path>, instances: Outcome<Instances>) -> Outcome<Loaded> {
    let rows = accounts::accounts(dir)?;
    let instances = instances?;
    let mut configs = Vec::new();
    for name in instances.names().map_err(error)? {
        if let Ok(instance) = instances.get(&name) {
            configs.push((name, instance.config));
        }
    }
    let entries = rows.into_iter().map(|row| {
        let used_by = configs.iter().filter(|(_, c)| {
            let ely = c.ely == Some(true);
            c.username.as_deref() == Some(row.name.as_str())
                && match row.provider {
                    "offline" => c.profile != Some(true),
                    provider => c.profile == Some(true) && ely == (provider == "ely"),
                }
        });
        let used_by = used_by.map(|(name, _)| name.clone()).collect();
        let renews = row.provider != "offline"
            && profiles::load_profile_at(dir, kind(row.provider), &row.name)
                .ok()
                .flatten()
                .is_some_and(|p| {
                    // Ely.by can renew with the client token too
                    p.refresh_token.is_some() || (row.provider == "ely" && p.client_token.is_some())
                });
        Arc::new(Entry {
            row,
            used_by,
            renews,
        })
    });
    Ok(Loaded {
        entries: entries.collect(),
        instances: configs.into_iter().map(|(name, _)| name).collect(),
        machine: auth::load_tokens_at(dir).ok().flatten().is_some(),
        // One that cannot be read must not hide the game accounts
        sites: site_accounts_at(dir).unwrap_or_default(),
    })
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}

/// Saves the profile of a Microsoft account that signed in.
async fn save_microsoft(dir: Option<PathBuf>, tokens: auth::MsTokens) -> Outcome<String> {
    let data = auth::get_profile(&tokens.access_token).await;
    let data = data.map_err(|e| safe(e, &[]))?;
    if !data.has_license {
        return Err(words::no_license().into());
    }
    let name = data.username.clone();
    let profile = Profile {
        username: data.username,
        uuid: Some(data.uuid),
        access_token: data.access_token,
        client_token: None,
        xuid: Some(data.xuid),
        has_license: Some(true),
        refresh_token: Some(tokens.refresh_token),
        expires_at: data.expires_in.map(|secs| now() + secs),
    };
    let save = move || profiles::save_profile_at(dir.as_deref(), ProfileKind::Ms, &profile);
    let saved = tokio::task::spawn_blocking(save).await;
    saved
        .map_err(|_| strings::internal_error().to_string())?
        .map_err(|e| safe(e, &[]))?;
    Ok(words::signed_in(&sanitize(&name)))
}

/// Saves the profile of an Ely.by account and gives its name.
async fn save_ely(dir: Option<PathBuf>, result: ely::AuthResult) -> Outcome<String> {
    let profile = Profile::from_ely(result);
    let name = profile.username.clone();
    let save = move || profiles::save_profile_at(dir.as_deref(), ProfileKind::Ely, &profile);
    let saved = tokio::task::spawn_blocking(save).await;
    saved
        .map_err(|_| strings::internal_error().to_string())?
        .map_err(|e| safe(e, &[]))?;
    Ok(name)
}

/// A code to enter at an address.
#[derive(Clone)]
pub struct Code {
    pub code: Secret,
    pub address: String,
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code(..)")
    }
}

/// The dialog that is open.
enum Window {
    /// A code of Microsoft or of Ely.by, once it is there.
    Code {
        title: &'static str,
        /// What happens after the code.
        hint: Option<&'static str>,
        code: Option<Code>,
    },
    Ely {
        login: String,
        password: Secret,
        /// The code of two-factor sign-in, once it is asked for.
        factor: Option<Secret>,
    },
    Offline(String),
    Key(Secret),
    Use(Arc<Entry>, Option<String>),
}

#[derive(Default)]
pub struct Accounts {
    data: Loaded,
    error: Option<String>,
    loaded: bool,
    asked: u64,
    /// Provider and name of the account shown.
    chosen: Option<(&'static str, String)>,
    adding: bool,
    advanced: bool,
    window: Option<Window>,
    /// Of the dialog: answers to an earlier one are dropped.
    opened: u64,
    busy: bool,
    wrong: Option<String>,
    /// The sign-in under way; it stops when this goes.
    running: Option<Handle>,
    /// `None` while the site is asked.
    site: Option<Outcome<Option<SiteRow>>>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Loaded>),
    Site(u64, Outcome<Option<SiteRow>>),
    Reload,
    Choose(Arc<Entry>),
    Menu(bool),
    Advanced,
    Go(Route),
    Close,
    Microsoft,
    MicrosoftCode(u64, Outcome<DeviceCode>),
    ElyForm,
    ElyBrowser,
    ElyCode(u64, Code),
    Login(String),
    Password(Secret),
    Factor(Secret),
    Submit,
    NeedsFactor(u64),
    /// A sign-in ended; the text is for a toast.
    Signed(u64, Outcome<String>),
    /// The browser sign-in of Ely.by ended with the name of the account.
    ElySigned(u64, Outcome<String>),
    SiteConnected(Outcome<()>),
    CopyText(Secret),
    Browse(String),
    Offline,
    Name(String),
    AskKey,
    Key(Secret),
    AskImport,
    /// The import from a browser ended.
    Imported(Outcome<String>),
    OpenSite,
    Import,
    SelectSite(String),
    AskForgetSite(String),
    ForgetSite(String),
    /// The game profile of Ely.by and the site account that is to be its.
    LinkSite(String, Option<String>),
    UseFor(Arc<Entry>),
    UseInstance(String),
    Default(Arc<Entry>),
    ClearDefault,
    Renew(Arc<Entry>),
    AskDelete(Arc<Entry>),
    Delete(Arc<Entry>),
    MachineRefresh,
    MachineData,
    AskLogout,
    Logout,
    Patch,
    /// Work that is not a job ended.
    Done(Outcome<String>),
}

fn copy<M: Send + 'static>(text: String) -> Effect<M> {
    Do::Run(iced::clipboard::write(text)).into()
}

impl Accounts {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        let (asked, dir, instances) = (self.asked, env.auth(), env.instances());
        let effect = blocking(
            move || load(dir.as_deref(), instances()),
            move |result| Message::Loaded(asked, result),
        );
        // Nothing of the user or the network in tests
        if env.sandbox().is_some() {
            return effect;
        }
        let site = Task::future(accounts::site(false));
        effect.and(Do::Run(site.map(move |r| Message::Site(asked, r))))
    }

    /// Opens a dialog, ending what the one before it did.
    fn show_window(&mut self, window: Window) {
        self.opened += 1;
        self.window = Some(window);
        (self.busy, self.wrong, self.running) = (false, None, None);
        self.adding = false;
    }

    fn close(&mut self) {
        self.opened += 1;
        (self.window, self.busy, self.wrong, self.running) = (None, false, None, None);
    }

    /// Runs a sign-in that the dialog can end.
    fn sign_in(&mut self, task: Task<Message>) -> Effect<Message> {
        let (task, handle) = task.abortable();
        self.running = Some(handle.abort_on_drop());
        self.busy = true;
        self.wrong = None;
        Do::Run(task).into()
    }

    fn microsoft(&mut self) -> Effect<Message> {
        self.show_window(Window::Code {
            title: words::sign_ms(),
            hint: None,
            code: None,
        });
        let opened = self.opened;
        let ask = async move {
            let device = auth::request_device_code().await;
            Message::MicrosoftCode(opened, device.map_err(|e| safe(e, &[])))
        };
        self.sign_in(Task::future(ask))
    }

    fn submit(&mut self, env: &Env) -> Effect<Message> {
        if self.busy {
            return Effect::none();
        }
        let dir = env.auth();
        let opened = self.opened;
        match &self.window {
            Some(Window::Ely {
                login,
                password,
                factor,
            }) => {
                if login.trim().is_empty() || password.0.is_empty() {
                    self.wrong = Some(words::needs_both().into());
                    return Effect::none();
                }
                let login = login.trim().to_string();
                let (password, factor) = (password.clone(), factor.clone());
                let work = async move {
                    let code = factor.as_ref().map(|c| c.0.trim());
                    let typed = [password.0.as_str(), code.unwrap_or_default()];
                    match ely::login_with_totp(login, password.0.clone(), code).await {
                        Ok(result) => {
                            let done = save_ely(dir, result).await;
                            let done = done.map(|name| words::signed_in(&sanitize(&name)));
                            Message::Signed(opened, done)
                        }
                        Err(e) => {
                            let two = matches!(
                                e.downcast_ref::<ely::ElyAuthError>(),
                                Some(ely::ElyAuthError::TwoFactorRequired)
                            );
                            if two {
                                Message::NeedsFactor(opened)
                            } else {
                                Message::Signed(opened, Err(safe(e, &typed)))
                            }
                        }
                    }
                };
                self.sign_in(Task::future(work))
            }
            Some(Window::Offline(name)) => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Effect::none();
                }
                let title = sanitize(&name);
                self.close();
                let work = move || {
                    profiles::add_offline_player_at(dir.as_deref(), &name).map_err(error)?;
                    Ok(String::new())
                };
                Do::Start(Job::files(title, Changed::Library, work)).into()
            }
            Some(Window::Key(key)) => {
                let key = key.clone();
                if let Err(e) = ElySession::parse(&key.0) {
                    self.wrong = Some(safe(e, &[&key.0]));
                    return Effect::none();
                }
                let work = async move {
                    let save = async {
                        let session = ElySession::parse(&key.0).map_err(error)?;
                        verify_and_save(dir, session).await
                    };
                    let done = save.await.map_err(|e| safe(e, &[&key.0]));
                    Message::Signed(opened, done)
                };
                self.sign_in(Task::future(work))
            }
            Some(Window::Use(entry, Some(instance))) => {
                let (entry, instance) = (Arc::clone(entry), instance.clone());
                let instances = env.instances();
                self.close();
                let title = sanitize(&instance);
                let work = move || use_for(&instances()?, &instance, &entry.row);
                Do::Start(Job::files(title, Changed::Library, work)).into()
            }
            _ => Effect::none(),
        }
    }

    /// A session saved by an older version gets its user name, once both are known.
    fn name_current(&self, env: &Env) -> Effect<Message> {
        let current = self.data.sites.current.as_deref();
        let Some(Ok(Some(site))) = &self.site else {
            return Effect::none();
        };
        if !current.is_some_and(is_unnamed_site) || site.variable || site.nickname.is_empty() {
            return Effect::none();
        }
        let (dir, name) = (env.auth(), site.nickname.clone());
        blocking(
            move || {
                name_current_site_at(dir.as_deref(), &name).map_err(error)?;
                Ok(String::new())
            },
            Message::Done,
        )
    }

    fn entry(&self) -> Option<&Arc<Entry>> {
        let chosen = self.chosen.as_ref();
        let found = self.data.entries.iter().find(|e| {
            chosen
                .is_some_and(|(provider, name)| e.row.provider == *provider && e.row.name == *name)
        });
        found.or_else(|| self.data.entries.first())
    }
}

/// Makes the account the one the instance plays with.
fn use_for(instances: &Instances, name: &str, row: &AccountRow) -> Outcome<String> {
    let mut instance = instances.get(name).map_err(error)?;
    instance.config.username = Some(row.name.clone());
    instance.config.profile = (row.provider != "offline").then_some(true);
    instance.config.ely = (row.provider == "ely").then_some(true);
    instances.save(&instance).map_err(error)?;
    Ok(words::now_used(&sanitize(name), &row.name))
}

async fn verify_and_save(dir: Option<PathBuf>, session: ElySession) -> Outcome<String> {
    let site = ElySkins::new(session.clone());
    let account = site.whoami().await.map_err(error)?;
    add_site_at(dir.as_deref(), &account.nickname, &session).map_err(error)?;
    Ok(words::site_saved().into())
}

fn kind(provider: &str) -> ProfileKind {
    if provider == "ely" {
        ProfileKind::Ely
    } else {
        ProfileKind::Ms
    }
}

fn provider_word(provider: &str) -> &'static str {
    match provider {
        "ms" => words::microsoft(),
        "ely" => words::ely(),
        _ => words::offline(),
    }
}

/// Deletes exactly this account.
fn delete(dir: Option<&Path>, row: &AccountRow) -> Outcome<String> {
    if row.provider == "offline" {
        profiles::remove_offline_player_at(dir, &row.name).map_err(error)?;
        let default = profiles::default_account_at(dir).map_err(error)?;
        let gone = DefaultAccount::Offline {
            username: row.name.clone(),
        };
        if default == Some(gone) {
            profiles::clear_default_account_at(dir).map_err(error)?;
        }
    } else {
        profiles::delete_profile_at(dir, kind(row.provider), &row.name).map_err(error)?;
    }
    Ok(words::deleted(&sanitize(&row.name)))
}

impl Page for Accounts {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        self.close();
        self.adding = false;
        self.site = None;
        let effect = self.load(env);
        if *route == Route::AddAccount && env.sandbox().is_none() {
            return effect.and_all(self.microsoft());
        }
        effect
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.load(env),
            Changed::Servers => Effect::none(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) | Message::Site(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(data)) => {
                (self.data, self.loaded, self.error) = (data, true, None);
                let icons = self.data.entries.iter();
                let icons = icons.filter_map(|e| e.row.icon.clone());
                let icons = Effect(icons.map(Do::Image).collect());
                return self.name_current(env).and_all(icons);
            }
            Message::Loaded(_, Err(e)) => (self.loaded, self.error) = (true, Some(e)),
            Message::Site(_, site) => {
                let icon = site.as_ref().ok().and_then(|s| s.as_ref()?.icon.clone());
                self.site = Some(site);
                let icon = Effect(icon.map(Do::Image).into_iter().collect());
                return self.name_current(env).and_all(icon);
            }
            Message::Reload => return self.load(env),
            Message::Choose(entry) => {
                self.chosen = Some((entry.row.provider, entry.row.name.clone()));
            }
            Message::Menu(open) => self.adding = open,
            Message::Advanced => self.advanced = !self.advanced,
            Message::Go(route) => return Do::Go(route).into(),
            Message::Close => self.close(),
            Message::Microsoft => return self.microsoft(),
            Message::MicrosoftCode(opened, _)
            | Message::ElyCode(opened, _)
            | Message::NeedsFactor(opened)
            | Message::Signed(opened, _)
            | Message::ElySigned(opened, _)
                if opened != self.opened => {}
            Message::MicrosoftCode(opened, Ok(device)) => {
                let shown = Code {
                    code: Secret(sanitize(&device.user_code)),
                    address: sanitize(&device.verification_uri),
                };
                if let Some(Window::Code { code, .. }) = &mut self.window {
                    *code = Some(shown);
                }
                let dir = env.auth();
                let wait = async move {
                    let tokens = auth::poll_device_code(dir.as_deref(), &device).await;
                    let done = match tokens {
                        Ok(tokens) => save_microsoft(dir, tokens).await,
                        Err(e) => Err(safe(e, &[])),
                    };
                    Message::Signed(opened, done)
                };
                return self.sign_in(Task::future(wait));
            }
            Message::MicrosoftCode(_, Err(e)) => (self.busy, self.wrong) = (false, Some(e)),
            Message::ElyForm => {
                self.show_window(Window::Ely {
                    login: String::new(),
                    password: Secret::default(),
                    factor: None,
                });
                return Do::Run(iced::widget::operation::focus(Id::new(FIRST))).into();
            }
            Message::ElyBrowser => {
                self.show_window(Window::Code {
                    title: words::ely_browser(),
                    hint: Some(words::site_hint()),
                    code: None,
                });
                let (opened, dir) = (self.opened, env.auth());
                let stream = iced::stream::channel(4, async move |mut out| {
                    use iced::futures::SinkExt;
                    let mut early = out.clone();
                    let result = ely::login_with_browser(move |device| {
                        let code = Code {
                            code: Secret(sanitize(&device.user_code)),
                            address: sanitize(&device.verification_uri),
                        };
                        let _ = early.try_send(Message::ElyCode(opened, code));
                    })
                    .await
                    .map_err(|e| safe(e, &[]));
                    let done = match result {
                        Ok(result) => save_ely(dir, result).await,
                        Err(e) => Err(e),
                    };
                    let _ = out.send(Message::ElySigned(opened, done)).await;
                });
                return self.sign_in(Task::stream(stream));
            }
            Message::ElyCode(_, shown) => {
                if let Some(Window::Code { code, .. }) = &mut self.window {
                    *code = Some(shown);
                }
            }
            Message::Login(text) => {
                if let Some(Window::Ely { login, .. }) = &mut self.window {
                    *login = text;
                }
            }
            Message::Password(text) => {
                if let Some(Window::Ely { password, .. }) = &mut self.window {
                    *password = text;
                }
            }
            Message::Factor(text) => {
                if let Some(Window::Ely {
                    factor: Some(factor),
                    ..
                }) = &mut self.window
                {
                    *factor = text;
                }
            }
            Message::Submit => return self.submit(env),
            Message::NeedsFactor(_) => {
                self.busy = false;
                self.wrong = None;
                if let Some(Window::Ely { factor, .. }) = &mut self.window {
                    *factor = Some(Secret::default());
                }
            }
            Message::ElySigned(opened, Ok(name)) => {
                let text = words::signed_in(&sanitize(&name));
                let signed = self.update(Message::Signed(opened, Ok(text)), env);
                // Nothing of the user or the network in tests
                if env.sandbox().is_some() {
                    return signed;
                }
                let dir = env.auth();
                return signed.and(Do::Run(Task::future(async move {
                    let open = |url: &str| {
                        let mut command = crate::cli::opener::command(url);
                        // The toast of a failure says what to do then
                        let _ = command.stdout(std::process::Stdio::null()).spawn();
                    };
                    let done = ely::skins::connect_site_at(dir.as_deref(), &name, open).await;
                    Message::SiteConnected(done.map(|_| ()).map_err(error))
                })));
            }
            Message::ElySigned(opened, Err(e)) => {
                return self.update(Message::Signed(opened, Err(e)), env);
            }
            Message::SiteConnected(Ok(())) => {
                return self.update(Message::Done(Ok(words::site_connected().into())), env);
            }
            Message::SiteConnected(Err(_)) => {
                return Effect::toast(Kind::Info, words::site_not_connected());
            }
            Message::Signed(_, Ok(text)) => {
                self.close();
                self.site = None;
                let effect = self.load(env);
                return effect.and(Do::Toast(feedback::Toast::new(Kind::Success, text)));
            }
            Message::Signed(_, Err(e)) => {
                (self.busy, self.running, self.wrong) = (false, None, Some(e));
                // What was typed goes after its use
                match &mut self.window {
                    Some(Window::Ely {
                        password, factor, ..
                    }) => (*password, *factor) = (Secret::default(), None),
                    Some(Window::Key(key)) => *key = Secret::default(),
                    _ => {}
                }
            }
            Message::CopyText(text) => return copy(text.0),
            Message::Browse(address) => {
                if !address.starts_with("https://") {
                    return Effect::toast(Kind::Error, words::bad_address());
                }
                return Do::Open(address.into()).into();
            }
            Message::Offline => {
                self.show_window(Window::Offline(String::new()));
                return Do::Run(iced::widget::operation::focus(Id::new(FIRST))).into();
            }
            Message::Name(text) => {
                self.wrong = None;
                if let Some(Window::Offline(name)) = &mut self.window {
                    *name = text;
                }
            }
            Message::AskKey => {
                self.show_window(Window::Key(Secret::default()));
                return Do::Run(iced::widget::operation::focus(Id::new(FIRST))).into();
            }
            Message::Key(text) => {
                self.wrong = None;
                if let Some(Window::Key(key)) = &mut self.window {
                    *key = text;
                }
            }
            Message::AskImport => {
                return Do::Confirm(Confirm {
                    title: words::browser_title().into(),
                    text: words::browser_text().into(),
                    button: words::browser_button(),
                    danger: false,
                    word: None,
                    yes: Message::Import,
                })
                .into();
            }
            Message::Import => {
                let dir = env.auth();
                return Do::Run(Task::future(async move {
                    use ely::skins::browser::{Browser, import_session};
                    let done = async {
                        let found = import_session(Browser::Auto, None).await.map_err(error)?;
                        verify_and_save(dir, found.session).await
                    };
                    Message::Imported(done.await.map_err(|e| safe(e, &[])))
                }))
                .into();
            }
            // Some browsers let no other program read it: then it is done by hand
            Message::Imported(Err(e)) => {
                self.show_window(Window::Key(Secret::default()));
                self.wrong = Some(words::browser_failed(e));
            }
            Message::Imported(done) => return self.update(Message::Done(done), env),
            Message::OpenSite => return Do::Open(SITE.into()).into(),
            Message::SelectSite(name) => {
                let dir = env.auth();
                return blocking(
                    move || {
                        select_site_at(dir.as_deref(), &name).map_err(error)?;
                        Ok(String::new())
                    },
                    Message::Done,
                );
            }
            Message::AskForgetSite(name) => {
                return Do::Confirm(Confirm {
                    title: words::forget_title().into(),
                    text: words::forget_site(&strings::site_name(&name)),
                    button: words::forget(),
                    danger: true,
                    word: None,
                    yes: Message::ForgetSite(name),
                })
                .into();
            }
            Message::ForgetSite(name) => {
                let dir = env.auth();
                return blocking(
                    move || {
                        forget_site_at(dir.as_deref(), &name).map_err(error)?;
                        Ok(words::site_forgotten().to_string())
                    },
                    Message::Done,
                );
            }
            Message::LinkSite(profile, site) => {
                let dir = env.auth();
                return blocking(
                    move || {
                        link_site_at(dir.as_deref(), &profile, site.as_deref()).map_err(error)?;
                        Ok(String::new())
                    },
                    Message::Done,
                );
            }
            Message::UseFor(entry) => {
                if self.data.instances.is_empty() {
                    return Effect::toast(Kind::Info, words::no_instances());
                }
                self.show_window(Window::Use(entry, None));
            }
            Message::UseInstance(name) => {
                if let Some(Window::Use(_, instance)) = &mut self.window {
                    *instance = Some(name);
                }
            }
            Message::Default(entry) => {
                let dir = env.auth();
                let title = sanitize(&entry.row.name);
                let work = move || {
                    let username = entry.row.name.clone();
                    let account = match entry.row.provider {
                        "offline" => {
                            profiles::add_offline_player_at(dir.as_deref(), &username)
                                .map_err(error)?;
                            DefaultAccount::Offline { username }
                        }
                        provider => DefaultAccount::Profile {
                            kind: kind(provider),
                            username,
                        },
                    };
                    profiles::set_default_account_at(dir.as_deref(), &account).map_err(error)?;
                    Ok(words::now_default(&sanitize(&entry.row.name)))
                };
                return Do::Start(Job::files(title, Changed::Library, work)).into();
            }
            Message::ClearDefault => {
                let dir = env.auth();
                let work = move || {
                    profiles::clear_default_account_at(dir.as_deref()).map_err(error)?;
                    Ok(String::new())
                };
                let job = Job::files(words::clear_default(), Changed::Library, work);
                return Do::Start(job).into();
            }
            Message::Renew(entry) => {
                let (dir, name) = (env.auth(), entry.row.name.clone());
                let kind = kind(entry.row.provider);
                let title = words::renewed(&sanitize(&name));
                let job = Job::online(
                    title.clone(),
                    Changed::Library,
                    move |progress| async move {
                        // A new token must be saved once the old one is spent
                        progress.whole(true);
                        let done = profiles::refresh_profile_at(dir.as_deref(), kind, &name).await;
                        done.map_err(|e| safe(e, &[]))?;
                        Ok(title)
                    },
                );
                return Do::Start(job).into();
            }
            Message::AskDelete(entry) => {
                let row = &entry.row;
                let provider = provider_word(row.provider);
                let (shown, used) = (sanitize(&row.name), sanitize(&entry.used_by.join(", ")));
                let provider_id = if row.provider == "offline" {
                    "offline"
                } else {
                    provider
                };
                return Do::Confirm(Confirm {
                    title: words::delete_title(provider_id, &shown),
                    text: words::delete_text(provider_id, &used),
                    button: words::delete_button(),
                    danger: true,
                    word: None,
                    yes: Message::Delete(entry),
                })
                .into();
            }
            Message::Delete(entry) => {
                let dir = env.auth();
                let title = words::deleting(&sanitize(&entry.row.name));
                let work = move || delete(dir.as_deref(), &entry.row);
                return Do::Start(Job::files(title, Changed::Library, work)).into();
            }
            Message::MachineRefresh | Message::MachineData => {
                let save = matches!(message, Message::MachineData);
                let dir = env.auth();
                return Do::Run(Task::future(async move {
                    let done = async {
                        let tokens = auth::load_tokens_at(dir.as_deref()).map_err(error)?;
                        let tokens = tokens.ok_or(words::machine_none())?;
                        let tokens = auth::refresh_at(dir.as_deref(), &tokens.refresh_token)
                            .await
                            .map_err(error)?;
                        if save {
                            save_microsoft(dir, tokens).await
                        } else {
                            Ok(words::refreshed().to_string())
                        }
                    };
                    Message::Done(done.await.map_err(|e| safe(e, &[])))
                }))
                .into();
            }
            Message::AskLogout => {
                return Do::Confirm(Confirm {
                    title: words::logout_title().into(),
                    text: words::logout_text().into(),
                    button: words::logout_button(),
                    danger: true,
                    word: None,
                    yes: Message::Logout,
                })
                .into();
            }
            Message::Logout => {
                let dir = env.auth();
                return blocking(
                    move || {
                        auth::clear_tokens_at(dir.as_deref()).map_err(error)?;
                        Ok(words::logged_out().to_string())
                    },
                    Message::Done,
                );
            }
            Message::Patch => {
                let job = Job::online(words::patching(), Changed::Library, |_| async {
                    ely::install_patch(None, true).await.map_err(error)?;
                    Ok(words::patched().to_string())
                });
                return Do::Start(job).into();
            }
            Message::Done(Ok(text)) => {
                self.site = None;
                let effect = self.load(env);
                if text.is_empty() {
                    return effect;
                }
                return effect.and(Do::Toast(feedback::Toast::new(Kind::Success, text)));
            }
            Message::Done(Err(e)) => return Effect::toast(Kind::Error, e),
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let add = text_button(ui, words::add())
            .icon(Icon::Plus)
            .primary()
            .on_press(Message::Menu(!self.adding));
        let items = self.adding.then(|| {
            menu(
                ui,
                [
                    Item::Do(Icon::User, words::microsoft(), Message::Microsoft),
                    Item::Do(Icon::Link, words::ely(), Message::ElyForm),
                    Item::Do(Icon::External, words::ely_browser(), Message::ElyBrowser),
                    Item::Do(Icon::User, words::offline(), Message::Offline),
                ],
            )
        });
        Header {
            subtitle: words::subtitle().into(),
            actions: vec![popup(add, items, Place::End, Message::Menu(false)).into()],
            ..Header::new(Section::Accounts.title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if let Some(error) = &self.error {
            let again = text_button(ui, strings::try_again())
                .icon(Icon::Refresh)
                .on_press(Message::Reload);
            return feedback::failed(ui, words::failed(), error, vec![again.into()]);
        }
        if !self.loaded {
            return feedback::loading_tiles(ui, 1, 4);
        }
        let accounts: Element<'a, Message> = if self.data.entries.is_empty() {
            let sign = text_button(ui, words::sign_ms())
                .primary()
                .on_press(Message::Microsoft);
            let offline = text_button(ui, words::use_offline()).on_press(Message::Offline);
            feedback::empty(
                ui,
                block("grass"),
                words::none(),
                words::none_text(),
                vec![sign.into(), offline.into()],
            )
        } else {
            section(ui, words::game(), None, None, self.accounts(env))
        };
        column![
            accounts,
            section(ui, words::site(), None, None, self.site(env)),
            self.machine(env)
        ]
        .spacing(24)
        .into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let window = self.window.as_ref()?;
        let wrong = self
            .wrong
            .as_ref()
            .map(|e| ui.small(e.as_str()).color(ui.c.error.text));
        let cancel = text_button(ui, strings::cancel()).on_press(Message::Close);
        let mut buttons: Vec<Element<'a, Message>> = vec![cancel.into()];
        let go = |word: &'static str, ready: bool| {
            text_button(ui, word)
                .primary()
                .on_press_maybe((ready && !self.busy).then_some(Message::Submit))
                .into()
        };
        let (title, body): (&str, Element<'a, Message>) = match window {
            Window::Code { title, hint, code } => {
                let body: Element<'a, Message> = match code {
                    None => ui.muted(words::asking()).into(),
                    Some(code) => {
                        let shown = ui.sized(code.code.0.as_str(), 28.0).font(ui.fonts.mono);
                        let address = ui.text(code.address.as_str()).font(ui.fonts.mono);
                        let open = text_button(ui, words::open_browser())
                            .icon(Icon::External)
                            .primary()
                            .on_press(Message::Browse(code.address.clone()));
                        let copy_code = text_button(ui, words::copy_code())
                            .icon(Icon::Copy)
                            .on_press(Message::CopyText(code.code.clone()));
                        let copy_address = text_button(ui, words::copy_address())
                            .icon(Icon::Copy)
                            .on_press(Message::CopyText(Secret(code.address.clone())));
                        column![
                            ui.muted(words::enter_code()),
                            address,
                            shown,
                            row![open, copy_code, copy_address].spacing(8).wrap(),
                            self.busy.then(|| ui.small(words::waiting()))
                        ]
                        .spacing(10)
                        .into()
                    }
                };
                let hint = hint.map(|text| ui.small(text).color(ui.c.text_quiet));
                (title, column![body, hint, wrong].spacing(10).into())
            }
            Window::Ely {
                login,
                password,
                factor,
            } => {
                let name =
                    field(ui, FIRST, "", login, false, Message::Login).on_submit(Message::Submit);
                let secret = field(ui, "account-password", "", &password.0, false, |t| {
                    Message::Password(Secret(t))
                })
                .secure(true)
                .on_submit(Message::Submit);
                let factor = factor.as_ref().map(|code| {
                    let input = field(ui, "account-factor", "", &code.0, false, |t| {
                        Message::Factor(Secret(t))
                    })
                    .secure(true)
                    .on_submit(Message::Submit);
                    labelled(
                        ui,
                        words::two_factor(),
                        input,
                        Some(words::needs_code()),
                        None,
                    )
                });
                buttons.push(go(words::sign_in(), true));
                let body = column![
                    labelled(ui, words::login(), name, None, None),
                    labelled(ui, words::password(), secret, None, None),
                    factor,
                    self.busy.then(|| ui.small(words::signing_in())),
                    wrong
                ]
                .spacing(10);
                (words::ely(), body.into())
            }
            Window::Offline(name) => {
                let input = field(ui, FIRST, "MusPlayer", name, false, Message::Name)
                    .on_submit(Message::Submit);
                buttons.push(go(words::add_button(), !name.trim().is_empty()));
                let body = column![
                    labelled(ui, words::name(), input, Some(words::name_help()), None),
                    wrong
                ];
                (words::offline(), body.spacing(8).into())
            }
            Window::Key(key) => {
                let input = field(ui, FIRST, "", &key.0, false, |t| Message::Key(Secret(t)))
                    .secure(true)
                    .on_submit(Message::Submit);
                buttons.push(go(words::save(), !key.0.trim().is_empty()));
                let steps = [
                    words::key_step_open(),
                    words::key_step_tools(),
                    words::key_step_copy(),
                    words::key_step_paste(),
                ];
                let steps = steps.into_iter().zip(1..).map(|(step, number)| {
                    row![ui.muted(format!("{number}.")), ui.text(step).width(Fill)]
                        .spacing(8)
                        .into()
                });
                let open = text_button(ui, words::open_site())
                    .icon(Icon::External)
                    .small()
                    .on_press(Message::OpenSite);
                let body = column![
                    column(steps).spacing(6),
                    open,
                    labelled(ui, words::key(), input, Some(words::key_help()), None),
                    wrong,
                    ui.small(words::key_secret()).color(ui.c.text_quiet)
                ];
                (words::site(), body.spacing(12).into())
            }
            Window::Use(entry, instance) => {
                let names = self.data.instances.clone();
                let choose = select(ui, names, instance.clone(), Message::UseInstance);
                buttons.push(go(words::use_button(), instance.is_some()));
                let body = column![
                    ui.muted(sanitize(&entry.row.name)),
                    labelled(ui, words::instance(), choose, None, None)
                ];
                (words::choose_instance(), body.spacing(8).into())
            }
        };
        Some(Dialog {
            title: title.into(),
            body,
            buttons,
            close: Message::Close,
            drawer: false,
        })
    }
}

impl Accounts {
    fn face<'a>(&self, env: &'a Env, row: &AccountRow, size: f32) -> Element<'a, Message> {
        let ui = &env.ui;
        match row.icon.as_ref().and_then(|s| env.images.get(s)) {
            Some(image) => slot(ui, size, picture(image, size)),
            None => mark_slot(ui, size, Icon::User),
        }
    }

    fn accounts<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let chosen = self.entry();
        let rows = self.data.entries.iter().map(|entry| {
            let row_ = &entry.row;
            let about = format!(
                "{} · {}",
                provider_word(row_.provider),
                words::instances(entry.used_by.len())
            );
            let text = column![ui.strong(sanitize(&row_.name)), ui.small(about)].width(Fill);
            let mark = row_
                .default
                .then(|| badge(ui, Some(ui.c.info), None, words::default()));
            let content = row![self.face(env, row_, 36.0), text, mark]
                .spacing(10)
                .align_y(Center);
            let on = chosen.is_some_and(|c| Arc::ptr_eq(c, entry));
            choice_row(ui, content, on, Message::Choose(Arc::clone(entry)))
        });
        let none = (!self.data.entries.iter().any(|e| e.row.default))
            .then(|| ui.small(words::no_default()));
        let list = column![column(rows).spacing(2), none].spacing(12);
        let detail = chosen.map(|entry| self.detail(env, entry));
        if ui.page_width() > 700.0 {
            row![container(list).width(300), container(detail).width(Fill)]
                .spacing(24)
                .into()
        } else {
            column![list, detail].spacing(16).into()
        }
    }

    fn detail<'a>(&'a self, env: &'a Env, entry: &'a Arc<Entry>) -> Element<'a, Message> {
        let ui = &env.ui;
        let account = &entry.row;
        let head = row![
            self.face(env, account, 48.0),
            column![
                ui.heading(sanitize(&account.name), crate::gui::theme::XL),
                ui.muted(provider_word(account.provider))
            ]
        ]
        .spacing(12)
        .align_y(Center);
        let mut facts: Vec<(&str, &str)> = Vec::new();
        if account.provider == "offline" {
            facts.push((words::session(), words::name_only()));
        } else {
            facts.push((words::uuid(), &account.uuid));
            let license = match account.license {
                Some(true) => words::owns(),
                Some(false) => words::not_owns(),
                None => words::not_checked(),
            };
            facts.push((words::license(), license));
            let session = if entry.renews {
                words::session_renews()
            } else {
                words::session_ends()
            };
            facts.push((words::session(), session));
        }
        let used = entry.used_by.iter().map(|name| {
            let to = Route::Instance {
                name: name.clone(),
                tab: InstanceTab::Settings,
            };
            link(
                ui,
                sanitize(name),
                ui.sm(),
                ui.c.accent_text,
                Message::Go(to),
            )
        });
        let used: Element<'a, Message> = if entry.used_by.is_empty() {
            ui.small(words::no_instance()).into()
        } else {
            row(used).spacing(10).wrap().into()
        };
        let mut actions: Vec<Element<'a, Message>> = vec![
            text_button(ui, words::use_word())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::UseFor(Arc::clone(entry)))
                .into(),
        ];
        let default = if account.default {
            text_button(ui, words::clear_default()).on_press(Message::ClearDefault)
        } else {
            text_button(ui, words::set_default())
                .icon(Icon::Star)
                .on_press(Message::Default(Arc::clone(entry)))
        };
        actions.push(default.into());
        if account.provider != "offline" {
            let renew = entry.renews.then(|| Message::Renew(Arc::clone(entry)));
            actions.push(
                text_button(ui, words::renew())
                    .icon(Icon::Refresh)
                    .on_press_maybe(renew)
                    .into(),
            );
        }
        actions.push(
            text_button(ui, words::delete())
                .icon(Icon::Trash)
                .ghost()
                .on_press(Message::AskDelete(Arc::clone(entry)))
                .into(),
        );
        let used = row![
            container(ui.text(words::used_by()).color(ui.c.text_quiet)).width(144),
            used
        ]
        .spacing(16);
        let site = (account.provider == "ely").then(|| self.linked(env, &account.name));
        card(
            ui,
            column![
                head,
                properties(ui, facts),
                used,
                site,
                row(actions).spacing(8).wrap()
            ]
            .spacing(14),
        )
    }

    /// Which account of the site belongs to the game account `profile`.
    fn linked<'a>(&'a self, env: &'a Env, profile: &str) -> Element<'a, Message> {
        let ui = &env.ui;
        let sites = &self.data.sites;
        let linked = sites.links.get(profile);
        let names = sites.names.iter().cloned().map(Some);
        let options: Vec<SiteChoice> = std::iter::once(None).chain(names).map(SiteChoice).collect();
        let profile = profile.to_string();
        let chosen = SiteChoice(linked.cloned());
        let choose: Element<'a, Message> = if sites.names.is_empty() {
            ui.small(words::no_sites()).into()
        } else {
            select(ui, options, Some(chosen), move |c| {
                Message::LinkSite(profile.clone(), c.0)
            })
        };
        let skins = linked.map(|name| {
            text_button(ui, words::open_skins())
                .icon(Icon::Shirt)
                .on_press(Message::Go(Route::SkinsOf(name.clone())))
        });
        row![
            container(ui.text(words::site_account()).color(ui.c.text_quiet)).width(144),
            row![choose, skins].spacing(8).align_y(Center).wrap()
        ]
        .spacing(16)
        .align_y(Center)
        .into()
    }

    /// What the site says about the current account.
    fn site_state<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        match &self.site {
            None => ui.muted(words::site_loading()).into(),
            Some(Err(e)) => ui.text(e.as_str()).color(ui.c.error.text).into(),
            Some(Ok(None)) => ui.muted(words::site_none()).into(),
            Some(Ok(Some(site))) => {
                let face = match site.icon.as_ref().and_then(|s| env.images.get(s)) {
                    Some(image) => slot(ui, 36.0, picture(image, 36.0)),
                    None => mark_slot(ui, 36.0, Icon::Shirt),
                };
                let lines = column![
                    ui.strong(site.nickname.as_str()),
                    site.skin.as_ref().map(|s| ui.small(words::worn(s.id))),
                    site.variable.then(|| ui.small(words::site_variable())),
                    site.problem
                        .as_ref()
                        .map(|p| ui.small(p.as_str()).color(ui.c.warning.text))
                ];
                row![face, lines].spacing(10).align_y(Center).into()
            }
        }
    }

    fn site<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let sites = &self.data.sites;
        let rows = sites.names.iter().map(|name| {
            let current = sites.current.as_deref() == Some(name.as_str());
            let mark = current.then(|| badge(ui, Some(ui.c.info), None, words::current()));
            let choose = (!current).then(|| {
                text_button(ui, words::make_current())
                    .small()
                    .on_press(Message::SelectSite(name.clone()))
            });
            let forget = text_button(ui, words::forget())
                .small()
                .ghost()
                .on_press(Message::AskForgetSite(name.clone()));
            row![
                ui.strong(strings::site_name(name)),
                mark,
                space().width(Fill),
                choose,
                forget
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        });
        let buttons = row![
            text_button(ui, words::from_browser())
                .icon(Icon::Import)
                .small()
                .on_press(Message::AskImport),
            text_button(ui, words::by_key())
                .icon(Icon::Key)
                .small()
                .on_press(Message::AskKey),
        ]
        .spacing(8);
        card(
            ui,
            column![
                ui.muted(words::site_about()),
                (!sites.names.is_empty()).then(|| column(rows).spacing(6)),
                self.site_state(env),
                buttons
            ]
            .spacing(12),
        )
    }

    fn machine<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let shape = if self.advanced {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        let head = text_button(ui, words::advanced())
            .icon(shape)
            .ghost()
            .on_press(Message::Advanced);
        let body = self.advanced.then(|| {
            let saved = self.data.machine;
            let button = |word, message: Message, on: bool| {
                text_button(ui, word)
                    .small()
                    .on_press_maybe(on.then_some(message))
            };
            let buttons = row![
                button(words::machine_refresh(), Message::MachineRefresh, saved),
                button(words::machine_data(), Message::MachineData, saved),
                button(words::machine_logout(), Message::AskLogout, saved),
            ]
            .spacing(8)
            .wrap();
            let state = if saved {
                words::machine_saved()
            } else {
                words::machine_none()
            };
            let patch = button(words::patch(), Message::Patch, true);
            card(
                ui,
                column![
                    ui.strong(words::machine()),
                    ui.muted(words::machine_about()),
                    ui.small(state),
                    buttons,
                    ui.muted(words::patch_about()),
                    patch
                ]
                .spacing(8),
            )
        });
        column![head, body].spacing(8).into()
    }
}

#[cfg(test)]
impl Accounts {
    pub fn show(&mut self, data: Loaded, site: Outcome<Option<SiteRow>>) {
        (self.data, self.loaded, self.error) = (data, true, None);
        self.site = Some(site);
    }

    pub fn choose(&mut self, provider: &'static str, name: &str) {
        self.chosen = Some((provider, name.into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_secrets_stay_out_of_messages() {
        for message in [
            Message::Password(Secret("hunter2".into())),
            Message::Factor(Secret("424242".into())),
            Message::Key(Secret("hunter2".into())),
            Message::ElyCode(
                1,
                Code {
                    code: Secret("424242".into()),
                    address: String::new(),
                },
            ),
        ] {
            let shown = format!("{message:?}");
            assert!(!shown.contains("hunter2") && !shown.contains("424242"));
        }
    }

    #[test]
    fn unreadable_site_accounts_do_not_hide_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let auth = Some(dir.path());
        let foreign = r#"{"encrypted":"elsewhere","data":"AAAA"}"#;
        std::fs::write(dir.path().join("ely-sites.json"), foreign).unwrap();
        profiles::add_offline_player_at(auth, "Alex").unwrap();
        let instances = Instances::at(dir.path().join("instances"));
        let data = load(auth, Ok(instances)).unwrap();
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.sites, SiteAccounts::default());
    }

    #[test]
    fn ely_renews_with_either_token() {
        crate::shared::accounts::hide_password_store();
        let dir = tempfile::tempdir().unwrap();
        let auth = Some(dir.path());
        for (name, client, refresh) in [
            ("Client", Some("c"), None),
            ("Refresh", None, Some("r")),
            ("Neither", None, None),
        ] {
            let profile = Profile {
                username: name.into(),
                uuid: None,
                access_token: "t".into(),
                client_token: client.map(Into::into),
                xuid: None,
                has_license: None,
                refresh_token: refresh.map(Into::into),
                expires_at: None,
            };
            profiles::save_profile_at(auth, ProfileKind::Ely, &profile).unwrap();
        }
        let instances = Instances::at(dir.path().join("instances"));
        let data = load(auth, Ok(instances)).unwrap();
        for entry in &data.entries {
            assert_eq!(entry.renews, entry.row.name != "Neither");
        }
        assert_eq!(data.entries.len(), 3);
    }

    #[test]
    fn delete_takes_only_the_chosen_account() {
        crate::shared::accounts::hide_password_store();
        let dir = tempfile::tempdir().unwrap();
        let auth = Some(dir.path());
        let profile = |name: &str| Profile {
            username: name.into(),
            uuid: None,
            access_token: "t".into(),
            client_token: None,
            xuid: None,
            has_license: None,
            refresh_token: None,
            expires_at: None,
        };
        for kind in [ProfileKind::Ms, ProfileKind::Ely] {
            profiles::save_profile_at(auth, kind, &profile("Alex")).unwrap();
        }
        profiles::add_offline_player_at(auth, "Alex").unwrap();
        let row = AccountRow {
            provider: "ely",
            name: "Alex".into(),
            ..AccountRow::default()
        };
        delete(auth, &row).unwrap();
        assert!(
            profiles::list_profiles_at(auth, ProfileKind::Ely)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            profiles::list_profiles_at(auth, ProfileKind::Ms).unwrap(),
            ["Alex"]
        );
        assert_eq!(profiles::offline_players_at(auth).unwrap(), ["Alex"]);
    }
}
