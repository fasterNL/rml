//! What the answers of the background tasks change.

use super::*;

impl App {
    /// Takes the result of a fetch if it is still wanted.
    fn fetched<T>(&mut self, request: u64, result: Outcome<T>) -> Option<T> {
        if request != self.requests.fetch {
            return None;
        }
        self.fetching = None;
        match result {
            Ok(value) => {
                self.info("");
                Some(value)
            }
            Err(e) => {
                self.error(e);
                None
            }
        }
    }

    /// Selects what the command line or a finished change asked for.
    fn select_wanted(&mut self) {
        let Some(wanted) = self.wanted.take() else {
            return;
        };
        let found = self.library.select_where(|row| match &wanted {
            Wanted::Named(kind, name) => row.target.kind == *kind && row.target.name == *name,
            Wanted::Directory(dir) => {
                row.target.kind == TargetKind::Directory && row.target.dir == *dir
            }
        });
        if !found && self.library.query.is_empty() {
            self.error(match wanted {
                Wanted::Named(TargetKind::Instance, name) => format!("no instance '{name}'"),
                Wanted::Named(_, name) => format!("version {name} is not installed"),
                Wanted::Directory(dir) => format!("{} is not listed", dir.display()),
            });
        }
    }

    /// Opens the screen the command line asked for, now that there is a target.
    fn open_first(&mut self) -> Vec<Effect> {
        let said = std::mem::take(&mut self.status);
        let mut effects = self.show(self.screen);
        if said.error {
            self.status = said;
        }
        if let Some(query) = self.query.take() {
            match self.screen {
                Screen::Library => self.library.filter(&query),
                Screen::Content => self.content.filter(&query),
                Screen::Modrinth => {
                    self.search.query = query.as_str().into();
                    // Instead of the search without a query
                    effects = self.run_search();
                }
                Screen::Versions => self.versions.paste(&query),
                Screen::Accounts => self.accounts.paste(&query),
                Screen::Logs => self.logs.query = query.as_str().into(),
                Screen::Settings => {}
                Screen::Commands => self.commands.filter(&query),
                #[cfg(feature = "server")]
                Screen::Hosting => {}
            }
        }
        effects
    }

    pub fn on_reply(&mut self, reply: Reply) -> Vec<Effect> {
        match reply {
            #[cfg(feature = "server")]
            Reply::Host(reply) => return self.on_host_reply(reply),
            Reply::Library(request, result) if request == self.requests.library => {
                match result {
                    Ok(rows) => self.library.set(rows),
                    Err(e) => {
                        self.library.fail(e.clone());
                        self.error(e);
                    }
                }
                self.select_wanted();
                if !self.started {
                    self.started = true;
                    return self.open_first();
                }
                if self.screen == Screen::Content {
                    return self.load_content();
                }
            }
            Reply::Content(request, result) if request == self.requests.content => match result {
                Ok(rows) => self.content.set(rows),
                Err(e) => self.content.fail(e),
            },
            Reply::Search(request, result) if request == self.requests.search => match result {
                Ok((hits, total)) => {
                    if !self.search.editing {
                        self.info(format!("{total} projects"));
                    }
                    self.search.total = total;
                    self.search.results = List::of(hits);
                }
                Err(e) => {
                    self.search.results.fail(e.clone());
                    self.error(e);
                }
            },
            Reply::Versions(request, result) if request == self.requests.versions => match result {
                Ok((rows, note)) => self.versions.take(rows, note),
                Err(e) => self.versions.game.fail(e),
            },
            Reply::Loaders(request, result) if request == self.requests.loaders => match result {
                Ok(rows) => self.versions.loaders.set(rows),
                Err(e) => self.versions.loaders.fail(e),
            },
            Reply::Java(request, result) if request == self.requests.java => match result {
                Ok(rows) => self.versions.java.set(rows),
                Err(e) => self.versions.java.fail(e),
            },
            Reply::Accounts(request, result) if request == self.requests.accounts => match result {
                Ok(rows) => self.accounts.profiles.set(rows),
                Err(e) => self.accounts.profiles.fail(e),
            },
            Reply::Site(request, result) if request == self.requests.site => match result {
                Ok(row) => self.accounts.site.set(row.into_iter().collect()),
                Err(e) => self.accounts.site.fail(e),
            },
            Reply::Skins(request, result) if request == self.requests.skins => match result {
                Ok((rows, pages)) => {
                    self.accounts.pages = pages;
                    self.accounts.skins.set(rows);
                }
                Err(e) => self.accounts.skins.fail(e),
            },
            Reply::Size(request, result) if request == self.requests.sizes => {
                match result {
                    Ok(size) => self.sizes.push(size),
                    Err(e) => {
                        self.counting = false;
                        self.error(e);
                    }
                }
                // One for every directory of `DataDir`
                if self.sizes.len() == 6 {
                    self.counting = false;
                }
            }
            Reply::Settings(request, result) if request == self.requests.settings => match result {
                Ok(rows) => {
                    let rows = self.settings_rows(rows);
                    self.settings.set(rows);
                }
                Err(e) => self.settings.fail(e),
            },
            #[cfg(feature = "discord")]
            Reply::Discord(request, result) => {
                if let Some(draft) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    self.overlay = Overlay::Discord(Box::new(DiscordView::new(*draft)));
                }
            }
            Reply::Project(request, result) => {
                if let Some(view) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    self.overlay = Overlay::Project(view);
                }
            }
            Reply::Dependencies(request, result) => {
                if let Some((title, rows)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    if rows.is_empty() {
                        self.info(format!("{title} names no dependencies"));
                    } else {
                        self.overlay = Overlay::Dependencies {
                            title,
                            list: List::of(rows),
                            marked: Vec::new(),
                        };
                    }
                }
            }
            Reply::Releases(request, result) => {
                if let Some((hit, rows)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None | Overlay::Project(_))
                {
                    let mut list = List::of(rows);
                    // What is taken unless something else is chosen
                    list.select_where(|row| row.channel == "release");
                    self.overlay = Overlay::Releases { hit, list };
                    return vec![Effect::FlushInput];
                }
            }
            Reply::Plan(request, result) => {
                if let Some(view) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None | Overlay::Project(_))
                {
                    self.overlay = Overlay::Plan(view);
                    return vec![Effect::FlushInput];
                }
            }
            Reply::Blocked(view) => {
                if matches!(self.overlay, Overlay::None) {
                    self.overlay = Overlay::Plan(view);
                    return vec![Effect::FlushInput];
                }
            }
            Reply::Snapshots(request, result) => {
                if let Some((rows, pending)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                    && let Some(instance) = self.instance()
                {
                    if pending {
                        self.confirm(
                            "Undo interrupted change",
                            vec![
                                format!("A change of '{instance}' did not finish."),
                                "Restore the state from before it?".into(),
                            ],
                            Effect::Recover(instance),
                        );
                        return vec![Effect::FlushInput];
                    } else if rows.is_empty() {
                        self.info(format!("no snapshots of '{instance}'; s makes one"));
                    } else {
                        let list = List::of(rows);
                        self.overlay = Overlay::Snapshots { instance, list };
                    }
                }
            }
            Reply::Backups(request, result) => {
                if let Some((dir, world, rows)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    if rows.is_empty() {
                        self.info(format!("no backups of '{world}'; b makes one"));
                    } else {
                        let list = List::of(rows);
                        self.overlay = Overlay::Backups { dir, world, list };
                    }
                }
            }
            Reply::RollbackPlan(request, result) => {
                if let Some((instance, id, changes)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    if changes.is_empty() {
                        self.info(format!("'{instance}' already matches snapshot {id}"));
                    } else {
                        let mut lines = vec![
                            format!("Roll '{instance}' back to snapshot {id}?"),
                            String::new(),
                        ];
                        lines.extend(changes);
                        self.confirm("Roll back", lines, Effect::Rollback(instance, id));
                        return vec![Effect::FlushInput];
                    }
                }
            }
            Reply::Log(request, result) if request == self.requests.log => {
                self.logs.loading = false;
                match result {
                    Ok(Some((lines, stamp))) => {
                        self.logs.lines = lines;
                        self.logs.stamp = stamp;
                        let bottom = self.bottom();
                        if self.logs.follow {
                            self.logs.top = bottom;
                        } else {
                            self.logs.top = self.logs.top.min(bottom);
                        }
                        self.logs.found = self.logs.found.filter(|&i| i < self.logs.lines.len());
                    }
                    Ok(None) => {}
                    Err(e) => self.error(e),
                }
            }
            Reply::Crash(request, lines) if request == self.requests.crash => {
                self.logs.crash.lines = lines;
                self.logs.crash.scroll = 0;
            }
            Reply::Output(lines) => self.console.push(lines),
            Reply::Printed(bytes) => {
                if let Some(terminal) = &mut self.terminal {
                    terminal.parser.process(&bytes);
                }
            }
            Reply::Suggested(request, found) if request == self.requests.suggest => {
                if let Overlay::Form(form) | Overlay::Filters(form) = &mut self.overlay {
                    form.suggested(found);
                }
            }
            Reply::Returned(outcome) => return self.returned(outcome),
            Reply::Exited(outcome) => {
                self.job = None;
                match &outcome {
                    Ok(text) => self.info(text.clone()),
                    Err(e) => {
                        self.wanted = None;
                        self.error(e.clone())
                    }
                }
                self.console.outcome = Some(outcome);
                return self.reload();
            }
            Reply::JavaNeeded(id, java) => {
                self.versions.needed.insert(id, Some(java));
            }
            Reply::Progress(text) => {
                if self.job.is_some() {
                    self.info(text);
                }
            }
            Reply::Opened(Err(e)) => self.error(e),
            Reply::Opened(Ok(())) => {}
            Reply::JobDone(result) => {
                self.job = None;
                match result {
                    Ok(text) => self.info(text),
                    Err(e) => {
                        self.wanted = None;
                        self.error(e)
                    }
                }
                return self.reload();
            }
            _ => {}
        }
        Vec::new()
    }
}
