//! Instances, installed versions and game directories. The selected one is the
//! target of the other screens.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::form::{Form, Invocation};
use super::super::input::Input;
use super::*;

/// Arguments of `rml run` for the target; `None` if it needs to be told more.
fn run_args(target: &Target) -> Option<Vec<String>> {
    let dir = target.dir.to_str()?;
    match target.kind {
        // One word: a name is never taken for a flag
        TargetKind::Instance => Some(vec![format!("--instance-name={}", target.name)]),
        TargetKind::Version => Some(vec!["--".into(), target.name.clone()]),
        TargetKind::Directory if target.saved => Some(vec![format!("--instance={dir}")]),
        TargetKind::Directory => None,
    }
}

impl App {
    pub(super) fn load_library(&mut self) -> Effect {
        self.requests.library = self.next();
        self.library.loading = true;
        Effect::LoadLibrary(self.requests.library)
    }

    /// Starts the game of the target; `join` is `world` or `server` and its value,
    /// to open or join at once.
    pub(super) fn play(&mut self, offline: bool, join: Option<(&str, &str)>) -> Vec<Effect> {
        let Some(target) = self.target().cloned() else {
            return Vec::new();
        };
        if !self.free() {
            return Vec::new();
        }
        let Some(rest) = run_args(&target) else {
            self.info("choose the version to run in this directory");
            return self.launch_form(join);
        };
        let mut args = vec!["run".to_string()];
        if (offline || self.offline) && target.kind == TargetKind::Instance {
            args.push("--offline".into());
        }
        if let Some((flag, value)) = join {
            args.push(format!("--{flag}={value}"));
        }
        args.extend(rest);
        let invocation = Invocation::new(args).on_terminal();
        self.open_terminal(invocation, target.name)
    }

    /// Everything `rml run` takes.
    fn launch_form(&mut self, join: Option<(&str, &str)>) -> Vec<Effect> {
        let mut extra: Vec<(&str, &str)> = join.into_iter().collect();
        if self.offline && self.instance().is_some() {
            extra.push(("offline", "true"));
        }
        self.open_form("run", &extra)
    }

    /// Opens the form of a command, filled in for the selection.
    pub(super) fn open_form(&mut self, path: &str, extra: &[(&str, &str)]) -> Vec<Effect> {
        let Some(mut form) = Form::of(path) else {
            self.error(format!("this build has no `rml {path}`"));
            return Vec::new();
        };
        for (id, value) in extra {
            form.set(id, value);
        }
        form.prefill(&self.context());
        self.overlay = Overlay::Form(Box::new(form));
        Vec::new()
    }

    pub(super) fn open_menu(&mut self, title: impl Into<String>, items: Vec<(&str, Act)>) {
        let items: Vec<MenuItem> = items
            .into_iter()
            .filter(|(_, act)| match act {
                Act::Form(path, _) => Form::of(path).is_some(),
                _ => true,
            })
            .map(|(label, act)| MenuItem {
                label: label.to_string(),
                act,
            })
            .collect();
        self.overlay = Overlay::Menu {
            title: title.into(),
            list: List::of(items),
        };
    }

    fn library_menu(&mut self) {
        let form = |path| Act::Form(path, Vec::new());
        let mut items = vec![("Launch with options", form("run"))];
        let kind = self.target().map(|t| t.kind);
        if kind == Some(TargetKind::Instance) {
            items.extend([
                ("Edit settings", form("instance edit")),
                ("Rename", form("instance rename")),
                ("Upgrade mods with options", form("resman mods upgrade")),
                ("Export as .mrpack", form("instance export")),
                ("Menu and desktop shortcut", form("instance shortcut")),
                ("Delete a snapshot", form("instance snapshot-delete")),
                ("Playtime", form("instance playtime")),
            ]);
        }
        if self.selected().is_some_and(|row| !row.pack.is_empty()) {
            items.extend([
                ("Upgrade the modpack", form("instance upgrade")),
                ("Repair the modpack", form("instance repair")),
            ]);
        }
        if kind == Some(TargetKind::Version) {
            items.push(("Verify files", form("verify")));
        }
        items.push((
            "Check upgrades of all instances",
            form("instance check-upgrades"),
        ));
        items.extend([
            ("Find out why it crashed", form("crash")),
            ("Install a .mrpack file", form("instance install")),
            (
                "Import from Prism Launcher or MultiMC",
                form("instance import"),
            ),
            (
                "What cleaning would free",
                Act::Exec(Invocation::new(["clean", "--dry-run"])),
            ),
            ("Clean shared files", form("clean")),
        ]);
        let title = self.target().map_or("Actions".into(), |t| t.name.clone());
        self.open_menu(title, items);
    }

    pub(super) fn library_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.rows();
        if self.library.key(key, page) {
            return Vec::new();
        }
        match key.code {
            KeyCode::Char('R') => return vec![self.load_library()],
            KeyCode::Char('n') => {
                return self.open_form("instance create", &[]);
            }
            KeyCode::Char('a') => {
                self.overlay = Overlay::Prompt {
                    kind: Prompt::Directory,
                    input: "~/".into(),
                };
                return Vec::new();
            }
            KeyCode::Char('m') => {
                self.library_menu();
                return Vec::new();
            }
            _ => {}
        }
        let Some(target) = self.target().cloned() else {
            return Vec::new();
        };
        let name = target.name.clone();
        match key.code {
            KeyCode::Enter => return self.show(Screen::Content),
            KeyCode::Char(c @ ('p' | 'P')) => return self.play(c == 'P', None),
            KeyCode::Char('o') => return self.launch_form(None),
            KeyCode::Char('d') => {
                match target.kind {
                    TargetKind::Instance => self.confirm(
                        "Delete instance",
                        vec![format!("Delete '{name}' with all its worlds and mods?")],
                        Effect::Delete(name),
                    ),
                    TargetKind::Version => self.confirm_version_removal(&name),
                    TargetKind::Directory => self.confirm(
                        "Remove from the library",
                        vec![
                            format!("Remove {name} from this list?"),
                            "The directory and its files stay.".into(),
                        ],
                        Effect::ForgetDirectory(target.dir),
                    ),
                }
                return Vec::new();
            }
            KeyCode::Char('i') => {
                self.show_details();
                return Vec::new();
            }
            KeyCode::Char('c' | 's' | 'r' | 'e') if target.kind != TargetKind::Instance => {
                self.info("only instances have this; n makes one");
                return Vec::new();
            }
            _ => {}
        }
        match key.code {
            KeyCode::Char('c') => {
                self.overlay = Overlay::Prompt {
                    input: format!("{name}-copy").into(),
                    kind: Prompt::Clone(name),
                };
                Vec::new()
            }
            KeyCode::Char('s') => {
                self.overlay = Overlay::Prompt {
                    input: Input::default(),
                    kind: Prompt::Snapshot(name),
                };
                Vec::new()
            }
            KeyCode::Char('e') => self.open_form("instance edit", &[]),
            KeyCode::Char('r') => {
                self.fetch("reading snapshots", |n| Effect::LoadSnapshots(n, name))
            }
            _ => Vec::new(),
        }
    }

    /// All details of the selection: beside the list there may be no room for them.
    fn show_details(&mut self) {
        let Some(row) = self.selected() else { return };
        let line = |(label, value): &(&str, String)| format!("{label}: {value}");
        let lines = row.details.iter().map(line).collect();
        self.overlay = Overlay::Help(Page::new(row.target.name.clone(), lines));
    }

    pub(super) fn confirm_version_removal(&mut self, id: &str) {
        let users: Vec<&str> = self
            .library
            .all()
            .iter()
            .filter(|row| row.target.kind == TargetKind::Instance)
            .filter(|row| row.target.version.as_deref() == Some(id))
            .map(|row| row.target.name.as_str())
            .collect();
        let mut lines = vec![format!("Remove Minecraft {id} and its mod loaders?")];
        if !users.is_empty() {
            lines.push(format!(
                "Used by {}: playing installs it again.",
                users.join(", ")
            ));
        }
        self.confirm("Remove version", lines, Effect::RemoveVersion(id.into()));
    }
}
