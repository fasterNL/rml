//! Keys while something is shown over the screen.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::input::Input;
#[cfg(feature = "server")]
use super::hosting::HostEffect;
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
            Overlay::Dependencies {
                title,
                mut list,
                mut marked,
            } => {
                if !list.key(key, page) {
                    let row = list.current().cloned();
                    let row = row.filter(|row| !row.hit.id.is_empty());
                    match (code, row) {
                        (KeyCode::Esc | KeyCode::Char('q'), _) => return Vec::new(),
                        (KeyCode::Char('i'), _) if !marked.is_empty() => {
                            // The search can be on the other site by now
                            let mut rows = list.all().iter();
                            let row = rows.find(|r| marked.contains(&r.hit.id));
                            let site = row.map(|r| r.hit.site).unwrap_or_default();
                            return self.install_several(site, marked);
                        }
                        (KeyCode::Char('i'), Some(row)) => return self.install(&row.hit),
                        (KeyCode::Enter, Some(row)) => return self.show_project(&row.hit),
                        (KeyCode::Char('o'), _) => {
                            let wanted = list.all().iter().filter(|r| {
                                r.kind == "optional" && !r.installed && !r.hit.id.is_empty()
                            });
                            marked = wanted.map(|r| r.hit.id.clone()).collect();
                        }
                        (KeyCode::Char(' '), Some(row)) => {
                            let id = row.hit.id;
                            if marked.contains(&id) {
                                marked.retain(|m| *m != id);
                            } else if row.installed || row.kind == "incompatible" {
                                self.info("this one is not to be installed");
                            } else {
                                marked.push(id);
                            }
                        }
                        _ => {}
                    }
                }
                self.overlay = Overlay::Dependencies {
                    title,
                    list,
                    marked,
                };
                Vec::new()
            }
            Overlay::Releases { hit, mut list } => {
                if !list.key(key, page) {
                    match (code, list.current()) {
                        (KeyCode::Esc | KeyCode::Char('q'), _) => return Vec::new(),
                        (KeyCode::Enter | KeyCode::Char('i'), Some(row)) => {
                            return self.install_release(&hit, row);
                        }
                        (KeyCode::Char('d'), Some(row)) => {
                            return self.dependencies(&hit, Some(row.id.clone()));
                        }
                        _ => {}
                    }
                }
                self.overlay = Overlay::Releases { hit, list };
                Vec::new()
            }
            Overlay::Plan(mut view) => match code {
                KeyCode::Char('y' | 'Y') if !view.empty && !view.blocked => {
                    #[cfg(feature = "server")]
                    if view.server
                        && let Some(plan) = view.plan
                    {
                        let apply = Effect::Host(HostEffect::Apply(plan));
                        return self.start_job("applying the changes", apply);
                    }
                    self.start_job("applying the changes", Effect::Apply(view.plan))
                }
                KeyCode::Char('D') if view.again.is_some() => match view.again {
                    Some(mut request) => {
                        request.downloads = true;
                        self.plan_again(request)
                    }
                    None => Vec::new(),
                },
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
                        Act::Theme(index) => self.choose_theme(index),
                        #[cfg(feature = "server")]
                        Act::Host(item) => self.server_menu_item(item),
                    },
                    _ => {
                        self.overlay = Overlay::Menu { title, list };
                        Vec::new()
                    }
                }
            }
            Overlay::ThemePicker { mut list, original } => {
                match code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.theme_index = original;
                        return Vec::new();
                    }
                    KeyCode::Enter => {
                        let index = list.current().and_then(|item| match &item.act {
                            Act::Theme(index) => Some(*index),
                            _ => None,
                        });
                        if let Some(index) = index {
                            return self.choose_theme(index);
                        }
                    }
                    _ => {}
                }
                if list.key(key, page)
                    && let Some(item) = list.current()
                    && let Act::Theme(index) = &item.act
                {
                    self.theme_index = *index;
                }
                self.overlay = Overlay::ThemePicker { list, original };
                Vec::new()
            }
            Overlay::BackgroundPicker(mut list) => {
                match code {
                    KeyCode::Esc | KeyCode::Char('q') => return Vec::new(),
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        if let Some(&effect) = list.current() {
                            return self.choose_background(effect);
                        }
                    }
                    KeyCode::Char('/') => {}
                    _ => {
                        list.key(key, page);
                    }
                }
                self.overlay = Overlay::BackgroundPicker(list);
                Vec::new()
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
            #[cfg(feature = "discord")]
            Overlay::Discord(view) => self.discord_key(view, key),
            Overlay::Console => self.console_key(code),
            Overlay::Terminal => self.terminal_key(key),
        }
    }

    fn project_key(&mut self, mut view: Box<ProjectView>, code: KeyCode) -> Vec<Effect> {
        let count = view.gallery.len();
        match (code, view.picture) {
            (KeyCode::Char('i'), _) => return self.install(&view.hit),
            (KeyCode::Char('d'), _) => return self.dependencies(&view.hit, None),
            (KeyCode::Char('v'), _) => {
                let id = view.hit.id;
                return match view.hit.site {
                    Site::Modrinth => self.open_form("modrinth versions", &[("project_id", &id)]),
                    Site::CurseForge => self.open_form("curseforge files", &[("id_or_slug", &id)]),
                };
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
        let may_be_empty = match &kind {
            Prompt::Snapshot(_) => true,
            #[cfg(feature = "server")]
            Prompt::Server(..) => true,
            _ => false,
        };
        if text.is_empty() && !may_be_empty {
            self.overlay = Overlay::Prompt { kind, input };
            return Vec::new();
        }
        match kind {
            #[cfg(feature = "server")]
            Prompt::Player(server, action) => self.player_action(server, action, Some(text)),
            #[cfg(feature = "server")]
            Prompt::Server(name, row) => {
                if text == row.value && !row.secret {
                    return Vec::new();
                }
                self.save_server_setting(&name, &row, &text)
            }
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
}
