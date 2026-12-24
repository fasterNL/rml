//! Two logins that have nothing to do with each other: accounts the game is
//! played with, and the login of the Ely.by site, which manages the skins.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::form::Invocation;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AccountTab {
    #[default]
    /// Accounts the game is played with.
    Profiles,
    /// The login of the Ely.by site.
    #[cfg(feature = "ely")]
    Site,
    #[cfg(feature = "ely")]
    Skins,
}

impl AccountTab {
    pub const ALL: &[AccountTab] = &[
        Self::Profiles,
        #[cfg(feature = "ely")]
        Self::Site,
        #[cfg(feature = "ely")]
        Self::Skins,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Profiles => "Game accounts",
            #[cfg(feature = "ely")]
            Self::Site => "Skin site login",
            #[cfg(feature = "ely")]
            Self::Skins => "Skins",
        }
    }
}

#[derive(Debug, Default)]
pub struct Accounts {
    pub tab: AccountTab,
    pub profiles: List<AccountRow>,
    /// One row, or none without a login.
    pub site: List<SiteRow>,
    pub skins: List<SkinRow>,
    pub source: SkinSource,
    pub page: u32,
    pub pages: u32,
}

impl Accounts {
    pub fn loading(&self) -> bool {
        match self.tab {
            AccountTab::Profiles => self.profiles.loading,
            #[cfg(feature = "ely")]
            AccountTab::Site => self.site.loading,
            #[cfg(feature = "ely")]
            AccountTab::Skins => self.skins.loading,
        }
    }

    pub fn editing(&self) -> bool {
        match self.tab {
            AccountTab::Profiles => self.profiles.editing,
            #[cfg(feature = "ely")]
            AccountTab::Site => false,
            #[cfg(feature = "ely")]
            AccountTab::Skins => self.skins.editing,
        }
    }

    pub fn paste(&mut self, text: &str) {
        match self.tab {
            AccountTab::Profiles => self.profiles.paste(text),
            #[cfg(feature = "ely")]
            AccountTab::Site => {}
            #[cfg(feature = "ely")]
            AccountTab::Skins => self.skins.paste(text),
        }
    }

    /// Id of the selected skin.
    pub fn skin(&self) -> Option<String> {
        self.skins.current().map(|s| s.id.to_string())
    }
}

impl App {
    pub(super) fn open_accounts(&mut self) -> Vec<Effect> {
        #[cfg(feature = "ely")]
        if self.accounts.tab == AccountTab::Skins && self.accounts.skins.total() > 0 {
            return Vec::new();
        }
        self.reload_accounts()
    }

    pub(super) fn reload_accounts(&mut self) -> Vec<Effect> {
        match self.accounts.tab {
            AccountTab::Profiles => {
                self.requests.accounts = self.next();
                self.accounts.profiles.loading = true;
                vec![Effect::LoadAccounts(self.requests.accounts)]
            }
            #[cfg(feature = "ely")]
            AccountTab::Site => {
                self.requests.site = self.next();
                self.accounts.site.loading = true;
                vec![Effect::LoadSite(self.requests.site, self.offline)]
            }
            #[cfg(feature = "ely")]
            AccountTab::Skins => {
                if self.offline {
                    let text = "skins need the network, and this is an offline session";
                    self.accounts.skins.fail(text.into());
                    return Vec::new();
                }
                self.requests.skins = self.next();
                self.accounts.skins.loading = true;
                self.accounts.page = self.accounts.page.max(1);
                vec![Effect::LoadSkins(
                    self.requests.skins,
                    self.accounts.source,
                    self.accounts.page,
                )]
            }
        }
    }

    fn turn_account_tab(&mut self, by: usize) -> Vec<Effect> {
        let all = AccountTab::ALL;
        let at = all
            .iter()
            .position(|t| *t == self.accounts.tab)
            .unwrap_or(0);
        self.accounts.tab = all[(at + by) % all.len()];
        self.open_accounts()
    }

    fn terminal(&mut self, args: &[&str], name: &str) -> Vec<Effect> {
        if !self.free() {
            return Vec::new();
        }
        let invocation = Invocation::new(args.iter().copied()).on_terminal();
        vec![Effect::Terminal(invocation, name.into())]
    }

    pub(super) fn accounts_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.rows();
        let moved = match self.accounts.tab {
            AccountTab::Profiles => self.accounts.profiles.key(key, page),
            #[cfg(feature = "ely")]
            AccountTab::Site => false,
            #[cfg(feature = "ely")]
            AccountTab::Skins => self.accounts.skins.key(key, page),
        };
        if moved {
            return Vec::new();
        }
        match key.code {
            KeyCode::Left | KeyCode::Char('h' | '[') => {
                self.turn_account_tab(AccountTab::ALL.len() - 1)
            }
            KeyCode::Right | KeyCode::Char('l' | ']') => self.turn_account_tab(1),
            KeyCode::Char('R') => self.reload_accounts(),
            KeyCode::Char('m') => {
                self.accounts_menu();
                Vec::new()
            }
            code => match self.accounts.tab {
                AccountTab::Profiles => self.profiles_key(code),
                #[cfg(feature = "ely")]
                AccountTab::Site => self.site_key(code),
                #[cfg(feature = "ely")]
                AccountTab::Skins => self.skins_key(code),
            },
        }
    }

    /// Only what belongs to the tab, so that the logins are not mixed up.
    fn accounts_menu(&mut self) {
        let form = |path| Act::Form(path, Vec::new());
        match self.accounts.tab {
            AccountTab::Profiles => self.open_menu(
                "Accounts for the game",
                vec![
                    ("Microsoft: sign in with options", form("login ms login")),
                    ("Microsoft: refresh the session", form("login ms refresh")),
                    ("Microsoft: account data", form("login ms data")),
                    ("Microsoft: sign out", form("login ms logout")),
                    #[cfg(feature = "ely")]
                    ("Ely.by: sign in with options", form("login ely")),
                ],
            ),
            #[cfg(feature = "ely")]
            AccountTab::Site => self.open_menu(
                "Login of the skin site",
                vec![
                    (
                        "Take it from a browser, with options",
                        form("ely session import"),
                    ),
                    ("Enter a key, with options", form("ely session set")),
                    ("Who am I", form("ely whoami")),
                    ("Forget the login", form("ely session logout")),
                ],
            ),
            #[cfg(feature = "ely")]
            AccountTab::Skins => self.open_menu(
                "Skins",
                vec![
                    ("Search with filters", form("ely skins list")),
                    ("Upload", form("ely skins upload")),
                ],
            ),
        }
    }

    #[cfg(feature = "ely")]
    fn site_key(&mut self, code: KeyCode) -> Vec<Effect> {
        match code {
            KeyCode::Char('b') => self.terminal(&["ely", "session", "import"], "Skin site login"),
            KeyCode::Char('k') => {
                let args = ["ely", "session", "set", "--stdin"];
                self.terminal(&args, "Skin site login")
            }
            KeyCode::Char('d') if !self.accounts.site.is_empty() => {
                let lines = vec![
                    "Forget the login of the Ely.by site here?".into(),
                    "Accounts for the game are not touched.".into(),
                ];
                let command = Invocation::new(["ely", "session", "logout"]);
                self.confirm("Forget the login", lines, Effect::Exec(command));
                Vec::new()
            }
            code => self.other_key(code),
        }
    }

    fn profiles_key(&mut self, code: KeyCode) -> Vec<Effect> {
        match code {
            KeyCode::Char('n') => {
                return self.terminal(&["login", "ms", "login", "--save"], "Microsoft login");
            }
            #[cfg(feature = "ely")]
            KeyCode::Char('e') => {
                return self.terminal(&["login", "ely", "--ask", "--save"], "Ely.by login");
            }
            #[cfg(feature = "ely")]
            KeyCode::Char('b') => {
                return self.terminal(&["login", "ely", "--browser", "--save"], "Ely.by login");
            }
            _ => {}
        }
        let Some(row) = self.accounts.profiles.current().cloned() else {
            return self.other_key(code);
        };
        match code {
            KeyCode::Char('d') => {
                let lines = vec![
                    format!("Delete the saved account {}?", row.name),
                    "Signing in again brings it back.".into(),
                ];
                let provider = format!("--provider={}", row.provider);
                let command = Invocation::new(["profiles", "delete", &provider, "--", &row.name]);
                self.confirm("Delete account", lines, Effect::Exec(command));
                Vec::new()
            }
            KeyCode::Char('u') | KeyCode::Enter => {
                let Some(instance) = self.instance() else {
                    self.info("select an instance in the library to use an account for it");
                    return Vec::new();
                };
                let profile = format!("--profile={}", row.name);
                let mut args = vec!["instance", "edit", &profile];
                if row.provider == "ely" {
                    args.push("--ely");
                } else if cfg!(feature = "ely") {
                    args.push("--unset=ely");
                }
                args.extend(["--", &instance]);
                let lines = vec![format!("Play '{instance}' as {}?", row.name)];
                self.confirm("Use account", lines, Effect::Exec(Invocation::new(args)));
                Vec::new()
            }
            code => self.other_key(code),
        }
    }

    #[cfg(feature = "ely")]
    fn skins_key(&mut self, code: KeyCode) -> Vec<Effect> {
        match code {
            KeyCode::Char('s') => {
                self.accounts.source = self.accounts.source.next();
                self.accounts.page = 1;
                self.accounts.skins = List::default();
                return self.reload_accounts();
            }
            KeyCode::Char(c @ ('n' | 'N')) => {
                let by = if c == 'n' { 1 } else { -1 };
                let page = self.accounts.page.saturating_add_signed(by);
                if page == 0 || page > self.accounts.pages {
                    return Vec::new();
                }
                self.accounts.page = page;
                return self.reload_accounts();
            }
            KeyCode::Char('U') => return self.open_form("ely skins upload", &[]),
            KeyCode::Char('t') => {
                let lines = vec!["Take off the skin of your Ely.by account?".into()];
                let command = Invocation::new(["ely", "skins", "takeoff", "--yes"]);
                self.confirm("Take off the skin", lines, Effect::Exec(command));
                return Vec::new();
            }
            _ => {}
        }
        let Some(id) = self.accounts.skin() else {
            return self.other_key(code);
        };
        match code {
            KeyCode::Char('a') | KeyCode::Enter => {
                let lines = vec![format!("Wear skin {id} on your Ely.by account?")];
                let command = Invocation::new(["ely", "skins", "apply", &id, "--yes"]);
                self.confirm("Wear skin", lines, Effect::Exec(command));
                Vec::new()
            }
            KeyCode::Char('i') => self.exec(Invocation::new(["ely", "skins", "info", &id])),
            KeyCode::Char('D') => self.open_form("ely skins download", &[]),
            KeyCode::Char('e') => self.open_form("ely skins edit", &[]),
            KeyCode::Char('d') => {
                let lines = vec![format!("Delete skin {id} from Ely.by for good?")];
                let command = Invocation::new(["ely", "skins", "delete", &id, "--yes"]);
                self.confirm("Delete skin", lines, Effect::Exec(command));
                Vec::new()
            }
            code => self.other_key(code),
        }
    }
}
