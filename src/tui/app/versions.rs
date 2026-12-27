//! Minecraft versions, mod loaders and Java runtimes.

use std::collections::HashMap;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::form::Invocation;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VersionTab {
    #[default]
    Game,
    #[cfg(feature = "fabric")]
    Fabric,
    #[cfg(feature = "quilt")]
    Quilt,
    #[cfg(feature = "neoforge")]
    Neoforge,
    #[cfg(feature = "forge")]
    Forge,
    Java,
}

impl VersionTab {
    pub const ALL: &[VersionTab] = &[
        Self::Game,
        #[cfg(feature = "fabric")]
        Self::Fabric,
        #[cfg(feature = "quilt")]
        Self::Quilt,
        #[cfg(feature = "neoforge")]
        Self::Neoforge,
        #[cfg(feature = "forge")]
        Self::Forge,
        Self::Java,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Game => "Minecraft",
            #[cfg(feature = "fabric")]
            Self::Fabric => "Fabric",
            #[cfg(feature = "quilt")]
            Self::Quilt => "Quilt",
            #[cfg(feature = "neoforge")]
            Self::Neoforge => "NeoForge",
            #[cfg(feature = "forge")]
            Self::Forge => "Forge",
            Self::Java => "Java",
        }
    }

    /// The mod loader of the tab.
    pub fn loader(self) -> Option<&'static str> {
        match self {
            Self::Game | Self::Java => None,
            #[cfg(feature = "fabric")]
            Self::Fabric => Some("fabric"),
            #[cfg(feature = "quilt")]
            Self::Quilt => Some("quilt"),
            #[cfg(feature = "neoforge")]
            Self::Neoforge => Some("neoforge"),
            #[cfg(feature = "forge")]
            Self::Forge => Some("forge"),
        }
    }
}

/// Which Minecraft versions are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shown {
    #[default]
    Releases,
    Snapshots,
    All,
    Installed,
}

impl Shown {
    pub fn title(self) -> &'static str {
        match self {
            Self::Releases => "releases",
            Self::Snapshots => "snapshots",
            Self::All => "all, also old ones",
            Self::Installed => "installed",
        }
    }

    fn takes(self, row: &VersionRow) -> bool {
        match self {
            Self::Releases => row.kind == "release" || row.kind.is_empty() || row.installed,
            Self::Snapshots => row.kind == "snapshot",
            Self::All => true,
            Self::Installed => row.installed,
        }
    }
}

#[derive(Debug, Default)]
pub struct Versions {
    pub tab: VersionTab,
    pub shown: Shown,
    every: Vec<VersionRow>,
    pub game: List<VersionRow>,
    pub loaders: List<LoaderRow>,
    /// The Minecraft version and loader the list is for.
    pub loaders_of: Option<(&'static str, String)>,
    pub java: List<JavaRow>,
    /// The Java of the versions it was asked for; nothing while it is read.
    pub needed: HashMap<String, Option<Outcome<u32>>>,
    /// Why only the installed versions are listed.
    pub note: Option<String>,
}

impl Versions {
    pub fn loading(&self) -> bool {
        match self.tab {
            VersionTab::Game => self.game.loading,
            VersionTab::Java => self.java.loading,
            #[allow(unreachable_patterns)]
            _ => self.loaders.loading,
        }
    }

    pub fn editing(&self) -> bool {
        match self.tab {
            VersionTab::Game => self.game.editing,
            VersionTab::Java => self.java.editing,
            #[allow(unreachable_patterns)]
            _ => self.loaders.editing,
        }
    }

    pub fn paste(&mut self, text: &str) {
        match self.tab {
            VersionTab::Game => self.game.paste(text),
            VersionTab::Java => self.java.paste(text),
            #[allow(unreachable_patterns)]
            _ => self.loaders.paste(text),
        }
    }

    pub fn take(&mut self, rows: Vec<VersionRow>, note: Option<String>) {
        self.every = rows;
        self.note = note;
        self.show();
    }

    fn show(&mut self) {
        let rows = self.every.iter().filter(|v| self.shown.takes(v));
        self.game.set(rows.cloned().collect());
    }
}

impl App {
    pub(super) fn open_versions(&mut self) -> Vec<Effect> {
        let empty = match self.versions.tab {
            VersionTab::Game => self.versions.every.is_empty(),
            VersionTab::Java => self.versions.java.total() == 0,
            #[allow(unreachable_patterns)]
            _ => true,
        };
        if empty {
            self.reload_versions()
        } else {
            Vec::new()
        }
    }

    /// The Minecraft version the loaders are listed for.
    pub fn game_version(&self) -> Option<String> {
        let chosen = self.versions.game.current().map(|v| v.id.clone());
        chosen.or_else(|| self.target().and_then(|t| t.version.clone()))
    }

    pub(super) fn reload_versions(&mut self) -> Vec<Effect> {
        match self.versions.tab {
            VersionTab::Game => {
                self.requests.versions = self.next();
                self.versions.game.loading = true;
                vec![Effect::LoadVersions(self.requests.versions, self.offline)]
            }
            VersionTab::Java => {
                self.requests.java = self.next();
                self.versions.java.loading = true;
                vec![Effect::LoadJava(self.requests.java)]
            }
            #[allow(unreachable_patterns)]
            tab => {
                let of = tab.loader().zip(self.game_version());
                if self.versions.loaders_of != of {
                    self.versions.loaders = List::default();
                    self.versions.loaders_of.clone_from(&of);
                }
                let Some((loader, version)) = of else {
                    return Vec::new();
                };
                self.requests.loaders = self.next();
                self.versions.loaders.loading = true;
                vec![Effect::LoadLoaders(
                    self.requests.loaders,
                    loader,
                    version,
                    self.offline,
                )]
            }
        }
    }

    fn turn_version_tab(&mut self, back: bool) -> Vec<Effect> {
        let all = VersionTab::ALL;
        let at = all
            .iter()
            .position(|t| *t == self.versions.tab)
            .unwrap_or(0);
        let step = if back { all.len() - 1 } else { 1 };
        self.versions.tab = all[(at + step) % all.len()];
        self.open_versions()
    }

    /// Runs something that downloads.
    fn online(&mut self, args: &[&str]) -> Vec<Effect> {
        if self.offline {
            self.error("offline mode is on (--offline or Settings)");
            return Vec::new();
        }
        self.exec(Invocation::new(args.iter().copied()))
    }

    pub(super) fn versions_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.page();
        let moved = match self.versions.tab {
            VersionTab::Game => self.versions.game.key(key, page),
            VersionTab::Java => self.versions.java.key(key, page),
            #[allow(unreachable_patterns)]
            _ => self.versions.loaders.key(key, page),
        };
        if moved {
            return Vec::new();
        }
        match key.code {
            KeyCode::Left | KeyCode::Char('h' | '[') => return self.turn_version_tab(true),
            KeyCode::Right | KeyCode::Char('l' | ']') => return self.turn_version_tab(false),
            KeyCode::Char('R') => return self.reload_versions(),
            KeyCode::Char('m') => {
                let form = |path| Act::Form(path, Vec::new());
                self.open_menu(
                    "Versions",
                    vec![
                        ("Install with options", form("versions install")),
                        ("Verify or repair files", form("verify")),
                        ("Install Java with options", form("java install")),
                        ("Verify or repair Java", form("java verify")),
                        ("Clean unused files", form("clean")),
                        ("Check this computer", form("doctor")),
                    ],
                );
                return Vec::new();
            }
            _ => {}
        }
        match self.versions.tab {
            VersionTab::Game => self.game_key(key.code),
            VersionTab::Java => self.java_key(key.code),
            #[allow(unreachable_patterns)]
            tab => match (key.code, tab.loader(), self.versions.loaders.current()) {
                (KeyCode::Char('i') | KeyCode::Enter, Some(loader), Some(row)) => {
                    let release = row.version.clone();
                    let version = self.versions.loaders_of.clone().map(|of| of.1);
                    let version = version.unwrap_or_default();
                    self.online(&["modloaders", loader, "install", &version, &release])
                }
                (code, ..) => self.other_key(code),
            },
        }
    }

    fn game_key(&mut self, code: KeyCode) -> Vec<Effect> {
        if code == KeyCode::Char('s') {
            self.versions.shown = match self.versions.shown {
                Shown::Releases => Shown::Snapshots,
                Shown::Snapshots => Shown::All,
                Shown::All => Shown::Installed,
                Shown::Installed => Shown::Releases,
            };
            self.versions.show();
            return Vec::new();
        }
        let Some(row) = self.versions.game.current().cloned() else {
            return self.other_key(code);
        };
        match code {
            KeyCode::Char('i') | KeyCode::Enter => self.online(&["versions", "install", &row.id]),
            KeyCode::Char('n') => self.open_form("instance create", &[("version_id", &row.id)]),
            KeyCode::Char('v' | 'V' | 'd') if !row.installed => {
                self.info(format!("{} is not installed; i installs it", row.id));
                Vec::new()
            }
            KeyCode::Char('v') => self.exec(Invocation::new(["verify", &row.id])),
            KeyCode::Char('V') => self.online(&["verify", "--repair", &row.id]),
            KeyCode::Char('d') => {
                self.confirm_version_removal(&row.id);
                Vec::new()
            }
            KeyCode::Char('J') => {
                if self.offline && !row.installed {
                    self.error("offline mode is on (--offline or Settings)");
                    return Vec::new();
                }
                self.versions.needed.insert(row.id.clone(), None);
                vec![Effect::LoadJavaNeeded(row.id)]
            }
            code => self.other_key(code),
        }
    }

    fn java_key(&mut self, code: KeyCode) -> Vec<Effect> {
        if matches!(code, KeyCode::Char('i' | 'n')) {
            return self.open_form("java install", &[]);
        }
        let Some(row) = self.versions.java.current().cloned() else {
            return self.other_key(code);
        };
        match code {
            KeyCode::Char('v') => self.exec(Invocation::new(["java", "verify", &row.name])),
            KeyCode::Char('d') if !row.managed => {
                self.info("this Java belongs to the system; rml only removes its own");
                Vec::new()
            }
            KeyCode::Char('d') => {
                let lines = vec![format!("Remove Java {} ({})?", row.name, row.version)];
                let command = Invocation::new(["java", "remove", &row.name]);
                self.confirm("Remove Java", lines, Effect::Exec(command));
                Vec::new()
            }
            code => self.other_key(code),
        }
    }
}
