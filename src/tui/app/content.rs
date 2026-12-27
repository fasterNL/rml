//! Mods, resource packs, shaders, worlds, servers and screenshots of the target.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rmlib::core::run::ServerAddress;
use rmlib::extra::instances::UpgradeKind;

use super::*;

impl App {
    pub(super) fn load_content(&mut self) -> Vec<Effect> {
        let of = self.target().map(|t| (t.clone(), self.kind));
        if self.content_of != of {
            let same_kind = self.content_of.as_ref().is_some_and(|c| c.1 == self.kind);
            let query = std::mem::take(&mut self.content.query);
            self.content = List::default();
            if same_kind {
                self.content.query = query;
            }
            self.content_of.clone_from(&of);
        }
        let Some((target, kind)) = of else {
            return Vec::new();
        };
        self.requests.content = self.next();
        self.content.loading = true;
        vec![Effect::LoadContent(self.requests.content, target, kind)]
    }

    fn turn_kind(&mut self, back: bool) -> Vec<Effect> {
        let all = ContentKind::ALL;
        let at = all.iter().position(|k| *k == self.kind).unwrap_or(0);
        let step = if back { all.len() - 1 } else { 1 };
        self.kind = all[(at + step) % all.len()];
        self.load_content()
    }

    fn content_menu(&mut self) {
        let form = |path| Act::Form(path, Vec::new());
        let items = match self.kind {
            ContentKind::Mods => vec![
                ("Upgrade with options", form("resman mods upgrade")),
                ("Update this file", form("resman mods update")),
                ("Add files from disk", form("resman mods add")),
                ("All facts of this mod", form("resman mods info")),
                ("List with other fields", form("resman mods list")),
                ("Write a lock file", form("resman mods lock create")),
                (
                    "Compare with the lock file",
                    form("resman mods lock verify"),
                ),
                (
                    "Install by file hash",
                    Act::Form("modrinth install-hash", Vec::new()),
                ),
            ],
            #[cfg(feature = "resman-resourcepacks")]
            ContentKind::Packs => vec![
                ("Upgrade with options", form("resman resourcepacks upgrade")),
                ("Update this file", form("resman resourcepacks update")),
                ("Add files from disk", form("resman resourcepacks add")),
                ("All facts of this pack", form("resman resourcepacks info")),
                ("List with other fields", form("resman resourcepacks list")),
            ],
            #[cfg(feature = "resman-shaders")]
            ContentKind::Shaders => vec![
                ("Upgrade with options", form("resman shaders upgrade")),
                ("All facts of this shader", form("resman shaders info")),
                ("Add files from disk", form("resman shaders add")),
                ("Remove a shader file", form("resman shaders remove")),
                ("List with other sources", form("resman shaders list")),
            ],
            #[cfg(feature = "resman-worlds")]
            ContentKind::Worlds => vec![
                ("Back up with options", form("resman worlds backup")),
                ("Restore with options", form("resman worlds restore")),
                ("List all backups", form("resman worlds backups")),
                ("Import a folder or zip", form("resman worlds import")),
                ("Install a datapack", form("modrinth install-datapack")),
            ],
            #[cfg(feature = "resman-servers")]
            ContentKind::Servers => vec![
                ("Add a server", form("resman servers add")),
                ("Remove by name", form("resman servers remove")),
                ("List them", form("resman servers list")),
            ],
            #[cfg(feature = "resman-screenshots")]
            ContentKind::Screenshots => vec![
                ("Open by name", form("resman screenshots open")),
                ("Delete several", form("resman screenshots remove")),
                ("List them", form("resman screenshots list")),
            ],
        };
        #[cfg(all(feature = "server", feature = "resman-worlds"))]
        let items = {
            let mut items = items;
            let world = self.content.current().map(|row| row.file.clone());
            if self.kind.is_worlds()
                && let (Some(instance), Some(world)) = (self.instance(), world)
            {
                let values = vec![("from_instance", instance), ("world", world)];
                let form = Act::Form("server create", values);
                items.insert(0, ("Play with friends (make a server)", form));
            }
            items
        };
        self.open_menu(self.kind.title(), items);
    }

    pub(super) fn content_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.rows();
        if self.content.key(key, page) {
            return Vec::new();
        }
        match key.code {
            KeyCode::Left | KeyCode::Char('h' | '[') => return self.turn_kind(true),
            KeyCode::Right | KeyCode::Char('l' | ']') => return self.turn_kind(false),
            KeyCode::Char('R') => return self.load_content(),
            KeyCode::Char('m') => {
                self.content_menu();
                return Vec::new();
            }
            // Also with an empty list
            KeyCode::Char('a') if self.kind.upgrade_kind().is_some() => {
                return self.open_form(&format!("resman {} add", self.kind.group()), &[]);
            }
            KeyCode::Char('i') => {
                let Some(kind) = self.kind.project_type() else {
                    self.info(format!("{} are not on Modrinth", self.kind.group()));
                    return Vec::new();
                };
                self.search.set_kind(kind);
                return self.show(Screen::Modrinth);
            }
            KeyCode::Char(' ') if self.kind.is_screenshots() => {
                self.info("a screenshot cannot be disabled");
                return Vec::new();
            }
            KeyCode::Char('u') if self.kind.is_screenshots() => {
                self.info("screenshots have no upgrades");
                return Vec::new();
            }
            KeyCode::Char(' ') if self.kind.is_servers() => {
                self.info("a server cannot be disabled");
                return Vec::new();
            }
            KeyCode::Char('u') if self.kind.is_servers() => {
                self.info("servers have no upgrades");
                return Vec::new();
            }
            // Also with an empty list
            KeyCode::Char('n') if self.kind.is_servers() => {
                return self.open_form("resman servers add", &[]);
            }
            KeyCode::Char(c @ ('p' | 'P')) if !self.kind.is_worlds() && !self.kind.is_servers() => {
                return self.play(c == 'P', None);
            }
            KeyCode::Char('u') if !self.kind.is_worlds() => return self.upgrades(),
            KeyCode::Esc => return self.other_key(key.code),
            _ => {}
        }
        let Some(row) = self.content.current().cloned() else {
            return Vec::new();
        };
        if self.kind.is_worlds() {
            return self.world_key(key.code, row);
        }
        if self.kind.is_servers() {
            return self.server_key(key.code, row);
        }
        if self.kind.is_screenshots() {
            return self.screenshot_key(key.code, row);
        }
        match key.code {
            KeyCode::Char(' ') | KeyCode::Enter => {
                let verb = if row.enabled { "disabling" } else { "enabling" };
                let what = format!("{verb} {}", row.file);
                self.start_job(what, Effect::Toggle(self.kind, row.path))
            }
            KeyCode::Char('d') => {
                let lines = vec![format!("Delete {} for good?", row.file)];
                self.confirm("Remove file", lines, Effect::Remove(row.path));
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Plans the upgrades of an instance; elsewhere only single files are updated.
    fn upgrades(&mut self) -> Vec<Effect> {
        let Some(kind) = self.kind.upgrade_kind() else {
            return Vec::new();
        };
        if let Some(name) = self.instance() {
            return self.fetch("checking for upgrades", |n| {
                Effect::PlanUpgrade(n, name, kind)
            });
        }
        if kind == UpgradeKind::Shaders {
            self.info("only the shaders of an instance have upgrades");
            return Vec::new();
        }
        self.open_form(&format!("resman {} update", self.kind.group()), &[])
    }

    fn server_key(&mut self, code: KeyCode, row: ContentRow) -> Vec<Effect> {
        let Some(server) = row.server else {
            return Vec::new();
        };
        match code {
            KeyCode::Enter | KeyCode::Char('p') => {
                if server.address.parse::<ServerAddress>().is_err() {
                    self.error("the address of this server is not one the game can join");
                    return Vec::new();
                }
                self.play(false, Some(("server", &server.address)))
            }
            KeyCode::Char('P') => {
                self.info("offline play is not for servers: p joins this one");
                Vec::new()
            }
            KeyCode::Char('d') => {
                let Some(dir) = self.target().map(|t| t.dir.clone()) else {
                    return Vec::new();
                };
                // The clean texts of the row
                let lines = vec![format!("Remove {} ({})?", row.name, row.about)];
                let action = Effect::RemoveServer(dir, server);
                self.confirm("Remove server", lines, action);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn screenshot_key(&mut self, code: KeyCode, row: ContentRow) -> Vec<Effect> {
        match code {
            // Not a job: looking at a picture need not wait for one
            KeyCode::Enter => {
                self.info(format!("opening {}", row.name));
                vec![Effect::OpenPicture(row.path)]
            }
            KeyCode::Char('d') => {
                let Some(dir) = self.target().map(|t| t.dir.clone()) else {
                    return Vec::new();
                };
                let lines = vec![format!("Delete {} for good?", row.name)];
                let action = Effect::DeleteScreenshot(dir, row.file);
                self.confirm("Delete screenshot", lines, action);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn world_key(&mut self, code: KeyCode, row: ContentRow) -> Vec<Effect> {
        let Some(dir) = self.target().map(|t| t.dir.clone()) else {
            return Vec::new();
        };
        let world = row.file;
        match code {
            KeyCode::Char(c @ ('p' | 'P')) => self.play(c == 'P', Some(("world", &world))),
            KeyCode::Char('b') => self.start_job(
                format!("backing up {world}"),
                Effect::BackupWorld(dir, world),
            ),
            KeyCode::Char('r') | KeyCode::Enter => {
                self.fetch("reading backups", |n| Effect::LoadBackups(n, dir, world))
            }
            _ => Vec::new(),
        }
    }
}
