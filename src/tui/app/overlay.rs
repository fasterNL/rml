//! Keys while something is shown over the screen.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::input::Input;
use super::*;

impl App {
    pub(super) fn overlay_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.page();
        let code = key.code;
        match std::mem::take(&mut self.overlay) {
            Overlay::None => Vec::new(),
            Overlay::Help(mut help) => {
                if help.key(code, page) {
                    self.overlay = Overlay::Help(help);
                }
                Vec::new()
            }
            Overlay::Confirm {
                mut lines,
                action,
                back,
            } => match code {
                KeyCode::Char('y' | 'Y') => {
                    let title = lines.title;
                    self.launch(&title, *action)
                }
                KeyCode::Char('n' | 'N' | 'q') | KeyCode::Esc => {
                    self.info("nothing was changed");
                    self.overlay = *back;
                    Vec::new()
                }
                _ => {
                    lines.key(code, page);
                    self.overlay = Overlay::Confirm {
                        lines,
                        action,
                        back,
                    };
                    Vec::new()
                }
            },
            Overlay::Create(form) => self.create_key(form, key),
            Overlay::Prompt { kind, input } => self.prompt_key(kind, input, key),
            Overlay::Snapshots { instance, mut list } => {
                if list.key(key, page) {
                    self.overlay = Overlay::Snapshots { instance, list };
                    return Vec::new();
                }
                match (code, list.current().map(|r| r.id)) {
                    (KeyCode::Esc | KeyCode::Char('q'), _) => Vec::new(),
                    (KeyCode::Enter, Some(id)) => self.fetch("comparing with the snapshot", |n| {
                        Effect::PlanRollback(n, instance, id)
                    }),
                    (KeyCode::Char('d'), Some(id)) => {
                        let id = id.to_string();
                        let command = super::super::form::Invocation::new([
                            "instance",
                            "snapshot-delete",
                            "--",
                            &instance,
                            &id,
                        ]);
                        let lines = vec![format!("Delete snapshot {id} of '{instance}'?")];
                        self.confirm("Delete snapshot", lines, Effect::Exec(command));
                        if let Overlay::Confirm { back, .. } = &mut self.overlay {
                            **back = Overlay::Snapshots { instance, list };
                        }
                        Vec::new()
                    }
                    _ => {
                        self.overlay = Overlay::Snapshots { instance, list };
                        Vec::new()
                    }
                }
            }
            Overlay::Backups {
                dir,
                world,
                mut list,
            } => {
                let moved = list.key(key, page);
                match (code, list.current().map(|r| r.id.clone())) {
                    (KeyCode::Esc | KeyCode::Char('q'), _) if !moved => {}
                    (KeyCode::Enter, Some(backup)) if !moved => {
                        let lines = vec![
                            format!("Replace '{world}' with the backup {backup}?"),
                            "The world as it is now is backed up first.".into(),
                        ];
                        let action = Effect::RestoreWorld {
                            dir: dir.clone(),
                            world: world.clone(),
                            backup,
                        };
                        self.confirm("Restore world", lines, action);
                        if let Overlay::Confirm { back, .. } = &mut self.overlay {
                            **back = Overlay::Backups { dir, world, list };
                        }
                    }
                    _ => self.overlay = Overlay::Backups { dir, world, list },
                }
                Vec::new()
            }
            Overlay::Project(view) => self.project_key(view, code),
            Overlay::Plan(mut view) => match code {
                KeyCode::Char('y' | 'Y') if !view.empty && !view.blocked => {
                    self.start_job("applying the changes", Effect::Apply(view.plan))
                }
                KeyCode::Esc | KeyCode::Char('n' | 'N' | 'q') => {
                    self.info("nothing was changed");
                    Vec::new()
                }
                _ => {
                    view.page.key(code, page);
                    self.overlay = Overlay::Plan(view);
                    Vec::new()
                }
            },
            Overlay::Menu { title, mut list } => {
                if list.key(key, page) {
                    self.overlay = Overlay::Menu { title, list };
                    return Vec::new();
                }
                match (code, list.current().cloned()) {
                    (KeyCode::Esc | KeyCode::Char('q' | 'm'), _) => Vec::new(),
                    (KeyCode::Enter | KeyCode::Char(' '), Some(item)) => match item.act {
                        Act::Form(path, extra) => {
                            let extra: Vec<(&str, &str)> =
                                extra.iter().map(|(id, v)| (*id, v.as_str())).collect();
                            self.open_form(path, &extra)
                        }
                        Act::Exec(command) => self.exec(command),
                    },
                    _ => {
                        self.overlay = Overlay::Menu { title, list };
                        Vec::new()
                    }
                }
            }
            Overlay::Form(mut form) => match code {
                KeyCode::Esc => {
                    self.info("");
                    Vec::new()
                }
                KeyCode::Enter => self.submit(form),
                _ => {
                    form.key(key, page);
                    self.overlay = Overlay::Form(form);
                    Vec::new()
                }
            },
            Overlay::Filters(mut form) => match code {
                KeyCode::Esc => Vec::new(),
                KeyCode::Enter => match form.build() {
                    Ok(_) => self.apply_filters(&form),
                    Err(error) => {
                        form.error = Some(error);
                        self.overlay = Overlay::Filters(form);
                        Vec::new()
                    }
                },
                _ => {
                    form.key(key, page);
                    self.overlay = Overlay::Filters(form);
                    Vec::new()
                }
            },
            Overlay::Console => self.console_key(code),
        }
    }

    fn project_key(&mut self, mut view: Box<ProjectView>, code: KeyCode) -> Vec<Effect> {
        let count = view.gallery.len();
        match (code, view.picture) {
            (KeyCode::Char('i'), _) => return self.install(&view.hit),
            (KeyCode::Char('v'), _) => {
                let id = view.hit.id;
                return self.open_form("modrinth versions", &[("project_id", &id)]);
            }
            (KeyCode::Esc | KeyCode::Char('q' | 'g'), Some(_)) => view.picture = None,
            (KeyCode::Esc | KeyCode::Char('q'), None) => return Vec::new(),
            (KeyCode::Char('g'), None) => {
                if count > 0 {
                    view.picture = Some(0);
                } else {
                    self.info("this project has no pictures");
                }
            }
            (KeyCode::Right | KeyCode::Char('l' | ' ' | 'j') | KeyCode::Down, Some(at)) => {
                view.picture = Some((at + 1) % count.max(1))
            }
            (KeyCode::Left | KeyCode::Char('h' | 'k') | KeyCode::Up, Some(at)) => {
                view.picture = Some((at + count.max(1) - 1) % count.max(1))
            }
            _ => {
                let page = self.page();
                view.page.key(code, page);
            }
        }
        self.overlay = Overlay::Project(view);
        Vec::new()
    }

    fn prompt_key(&mut self, kind: Prompt, mut input: Input, key: KeyEvent) -> Vec<Effect> {
        match key.code {
            KeyCode::Esc => return Vec::new(),
            KeyCode::Enter => {}
            _ => {
                input.key(key);
                self.overlay = Overlay::Prompt { kind, input };
                return Vec::new();
            }
        }
        let text = input.text().trim().to_string();
        if text.is_empty() && !matches!(kind, Prompt::Snapshot(_)) {
            self.overlay = Overlay::Prompt { kind, input };
            return Vec::new();
        }
        match kind {
            Prompt::Snapshot(name) => self.start_job(
                format!("saving a snapshot of {name}"),
                Effect::Snapshot(name, text),
            ),
            Prompt::Clone(source) => {
                let what = format!("copying {source} to {text}");
                let effects = self.start_job(what, Effect::Clone(source, text.clone()));
                if !effects.is_empty() {
                    self.wanted = Some(Wanted::Named(TargetKind::Instance, text));
                }
                effects
            }
            Prompt::Directory => {
                let dir = super::super::args::absolute(text.into());
                self.wanted = Some(Wanted::Directory(dir.clone()));
                self.start_job("adding the directory", Effect::AddDirectory(dir))
            }
            Prompt::Setting(key) => {
                self.confirm_setting(key, Some(text));
                if let Overlay::Confirm { back, .. } = &mut self.overlay {
                    **back = Overlay::Prompt {
                        kind: Prompt::Setting(key),
                        input,
                    };
                }
                Vec::new()
            }
        }
    }

    fn create_key(&mut self, mut form: CreateForm, key: KeyEvent) -> Vec<Effect> {
        match key.code {
            KeyCode::Esc => return Vec::new(),
            KeyCode::Tab | KeyCode::Down => form.field = (form.field + 1) % FORM_FIELDS,
            KeyCode::BackTab | KeyCode::Up => {
                form.field = (form.field + FORM_FIELDS - 1) % FORM_FIELDS
            }
            // Everything `rml instance create` takes
            KeyCode::Char('o') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let mut extra = vec![("name", form.name.text()), ("version", form.version.text())];
                let loader = LOADERS[form.loader.min(LOADERS.len() - 1)];
                if loader != "none" {
                    extra.push((loader, form.loader_version.text()));
                }
                extra.retain(|(id, value)| !value.is_empty() || *id == loader);
                return self.open_form("instance create", &extra);
            }
            KeyCode::Left if form.field == 2 => {
                form.loader = (form.loader + LOADERS.len() - 1) % LOADERS.len()
            }
            KeyCode::Right | KeyCode::Char(' ') if form.field == 2 => {
                form.loader = (form.loader + 1) % LOADERS.len()
            }
            KeyCode::Enter => {
                let version = form.version.text().trim().to_string();
                if form.name.is_empty() || version.is_empty() {
                    self.error("a name and a Minecraft version are required");
                } else {
                    let name = form.name.text().to_string();
                    let effects = self.start_job(
                        format!("creating {name}"),
                        Effect::Create {
                            name: name.clone(),
                            version,
                            loader: LOADERS[form.loader.min(LOADERS.len() - 1)],
                            loader_version: form.loader_version.text().trim().to_string(),
                        },
                    );
                    if !effects.is_empty() {
                        self.wanted = Some(Wanted::Named(TargetKind::Instance, name));
                        return effects;
                    }
                }
            }
            _ => {
                match form.field {
                    0 => form.name.key(key),
                    1 => form.version.key(key),
                    3 => form.loader_version.key(key),
                    _ => false,
                };
            }
        }
        self.overlay = Overlay::Create(form);
        Vec::new()
    }
}
