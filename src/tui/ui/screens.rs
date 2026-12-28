//! The eight screens.

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::super::app::{
    AccountTab, ContentKind, LibraryRow, LogSource, SkinSource, TargetKind, VersionTab,
};
use super::super::form::Kind;
use super::super::images::Source;
use super::super::tasks::size;
use super::super::text::clean;
use super::theme::{Theme, Tone};
use super::widgets::{Card, count, cut, split_top, width, wrap};
use super::{Ui, target_mark};

const OPEN_LOGIN: &str = "not encrypted: anyone who copies the file can use it";

/// A list and, where there is room, its details.
fn halves(area: Rect, at_least: u16, percent: u16) -> (Rect, Option<Rect>) {
    if area.width < at_least {
        return (area, None);
    }
    let left = area.width * percent / 100;
    (
        Rect {
            width: left,
            ..area
        },
        Some(Rect {
            x: area.x + left,
            width: area.width - left,
            ..area
        }),
    )
}

fn loader_badge(theme: Theme, loader: &str) -> Span<'static> {
    let tone = match loader {
        "fabric" => Tone::Warn,
        "quilt" => Tone::Special,
        "neoforge" | "forge" => Tone::Bad,
        _ => Tone::Quiet,
    };
    theme.badge(loader, tone)
}

impl Ui<'_> {
    fn room(&self, area: Rect) -> usize {
        usize::from(area.width.saturating_sub(2))
    }

    pub(super) fn library(&self, frame: &mut Frame, area: Rect) {
        let (left, right) = halves(area, 70, 60);
        let list = &self.app.library;
        let inner = self.panel(frame, left, &format!("Library {}", counted(list.total())));
        let inner = self.filter(frame, inner, list);
        let head = "No instances yet";
        let hint = "n makes one, a adds a game directory such as ~/.minecraft, 3 finds modpacks";
        if !self.nothing(frame, inner, list, head, hint) {
            let card = |row| {
                let row: &LibraryRow = row;
                let target = &row.target;
                let mut right = Vec::new();
                if row.broken {
                    right.push(self.theme.badge("broken", Tone::Bad));
                } else if let Some(loader) = target.loader {
                    right.push(loader_badge(self.theme, loader));
                }
                let version = target.version.clone().unwrap_or_default();
                let mut sub: Vec<String> = Vec::new();
                match target.kind {
                    TargetKind::Instance => {
                        sub.push(row.pack.clone());
                        sub.push(match row.played.as_str() {
                            "" if row.broken => "its settings cannot be read".into(),
                            "" => "never played".into(),
                            time => format!("played {time}"),
                        });
                    }
                    TargetKind::Version => {
                        sub.push("installed version".into());
                        let loaders = row.details.iter().find(|d| d.0 == "Loaders");
                        sub.extend(loaders.map(|l| l.1.clone()));
                    }
                    TargetKind::Directory => sub.push("game directory".into()),
                }
                sub.retain(|s| !s.is_empty());
                Card {
                    icon: row.icon.as_ref(),
                    title: target.name.clone(),
                    note: if target.kind == TargetKind::Version {
                        String::new()
                    } else {
                        version
                    },
                    right,
                    sub: sub.join(" · "),
                    off: row.broken,
                    mark: Some(target_mark(target.kind)),
                }
            };
            self.cards_in_sections(frame, inner, list, card, |row| match row.target.kind {
                TargetKind::Instance => "My instances",
                TargetKind::Directory => "Game directories",
                TargetKind::Version => "Installed versions, played in ~/.minecraft",
            });
        }
        let Some(right) = right else { return };
        let inner = self.panel(frame, right, "Details");
        let Some(row) = self.app.selected() else {
            return;
        };
        let kind = match row.target.kind {
            TargetKind::Instance => "instance",
            TargetKind::Version => "installed version",
            TargetKind::Directory => "game directory",
        };
        let under = vec![Line::styled(kind, self.theme.dim())];
        let facts = self.facts(&row.details, self.room(inner));
        self.details(
            frame,
            inner,
            row.icon.as_ref(),
            &row.target.name,
            under,
            facts,
        );
    }

    pub(super) fn content(&self, frame: &mut Frame, area: Rect) {
        let app = self.app;
        let (left, right) = halves(area, 70, 60);
        let names: Vec<&str> = ContentKind::ALL.iter().map(|k| k.title()).collect();
        let at = ContentKind::ALL.iter().position(|k| *k == app.kind);
        let title = self.tabs(&names, at.unwrap_or(0), left.width);
        let list = &app.content;
        let inner = self.framed(frame, left, title);
        let inner = self.filter(frame, inner, list);
        let Some(target) = app.target() else {
            let hint = "1 shows the library: select what to work on";
            self.empty(frame, inner, "Nothing selected", hint, Tone::Quiet);
            return;
        };
        let what = app.kind.title().to_lowercase();
        let head = format!("No {what} in {}", target.name);
        let shots = app.kind.is_screenshots();
        let servers = app.kind.is_servers();
        let hint = if servers {
            "n adds one"
        } else if shots {
            "Press F2 in the game to take one"
        } else if app.kind.is_worlds() {
            "Worlds appear here once the game made them"
        } else {
            "i finds some on Modrinth or CurseForge"
        };
        if self.nothing(frame, inner, list, &head, hint) {
            if let Some(right) = right {
                self.panel(frame, right, "Details");
            }
            return;
        }
        let worlds = app.kind.is_worlds();
        self.cards(frame, inner, list, |row| {
            let named = !row.name.is_empty() && app.cards();
            let mut right: Vec<Span> = Vec::new();
            if !row.enabled {
                right.push(
                    self.theme
                        .badge(if worlds { "gone" } else { "off" }, Tone::Quiet),
                );
            }
            for badge in &row.badges {
                let known = matches!(badge.as_str(), "fabric" | "quilt" | "neoforge" | "forge");
                right.push(match badge.as_str() {
                    _ if known => loader_badge(self.theme, badge),
                    "open" => self.theme.badge(badge, Tone::Warn),
                    _ => self.theme.badge(badge, Tone::Quiet),
                });
            }
            Card {
                icon: row.icon.as_ref(),
                title: if named { &row.name } else { &row.file }.clone(),
                note: row.version.clone(),
                right,
                sub: if row.about.is_empty() || (named && row.about == row.name) {
                    row.file.clone()
                } else {
                    row.about.clone()
                },
                off: !row.enabled,
                mark: (!worlds && !shots && !servers).then_some(if row.enabled {
                    ("●", Tone::Accent)
                } else {
                    ("○", Tone::Quiet)
                }),
            }
        });
        let Some(right) = right else { return };
        let inner = self.panel(frame, right, "Details");
        let Some(row) = list.current() else { return };
        if shots {
            let bold = self.theme.strong(Tone::Accent);
            let name = cut(&row.name, self.room(inner));
            let mut facts = vec![Line::styled(name, bold), Line::default()];
            facts.extend(self.facts(&row.details, self.room(inner)));
            let picture = Source::Screenshot(row.path.clone());
            self.portrait(frame, inner, Some(&picture), facts);
            return;
        }
        let title = if row.name.is_empty() {
            &row.file
        } else {
            &row.name
        };
        let mut under = Vec::new();
        if !row.version.is_empty() {
            under.push(Line::raw(cut(&row.version, self.room(inner))));
        }
        if !worlds && !servers {
            let (text, tone) = if row.enabled {
                ("enabled", Tone::Accent)
            } else {
                ("disabled", Tone::Quiet)
            };
            under.push(Line::from(self.theme.badge(text, tone)));
        }
        let mut body: Vec<Line> = Vec::new();
        if !worlds && !row.about.is_empty() {
            body.extend(
                wrap(&row.about, self.room(inner))
                    .into_iter()
                    .map(Line::raw),
            );
            body.push(Line::default());
        }
        body.extend(self.facts(&row.details, self.room(inner)));
        self.details(frame, inner, row.icon.as_ref(), title, under, body);
    }

    pub(super) fn modrinth(&self, frame: &mut Frame, area: Rect) {
        let search = &self.app.search;
        let filters = &search.filters;
        let [top, rest] = split_top(area, 3);
        let mut chips = vec![Span::raw(" ")];
        let mut used = 6 + filters.site.title().len();
        for (text, tone) in [
            (filters.kind.as_str(), Tone::Accent),
            (filters.game_version.as_str(), Tone::Info),
            (filters.loader.as_str(), Tone::Warn),
            (filters.category.as_str(), Tone::Special),
            (filters.index.as_str(), Tone::Quiet),
        ] {
            used += width(text) + 3;
            if !text.is_empty() && used < usize::from(top.width) {
                chips.push(self.theme.badge(text, tone));
                chips.push(Span::raw(" "));
            }
        }
        let site = filters.site.title();
        #[allow(unused_mut)]
        let mut title = Line::styled(format!(" {site} "), self.theme.strong(Tone::Accent));
        #[cfg(feature = "server")]
        if let Some(server) = &search.server {
            let text = format!(
                " Modrinth → server {} ({}, {}) ",
                clean(&server.name),
                server.core.title(),
                clean(&server.version)
            );
            title = Line::styled(text, self.theme.strong(Tone::Special));
        }
        let mut block = self.block(title);
        block = block.title(Line::from(chips).alignment(Alignment::Right));
        if search.editing {
            block = block.border_style(self.theme.tone(Tone::Accent));
        }
        let inner = block.inner(top);
        frame.render_widget(block, top);
        let mut spans = vec![Span::styled(" / ", self.theme.strong(Tone::Info))];
        let room = usize::from(inner.width.saturating_sub(4));
        if search.query.is_empty() && !search.editing {
            spans.push(Span::styled("press / to search", self.theme.dim()));
        } else {
            spans.extend(self.input(&search.query, search.editing, room).spans);
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), inner);

        let (left, right) = halves(rest, 96, 60);
        let list = &search.results;
        let title = if search.total > 0 && !list.is_empty() {
            format!(
                "{} projects · page {}/{}",
                count(search.total),
                filters.page,
                search.pages()
            )
        } else {
            "Results".into()
        };
        let inner = self.panel(frame, left, &title);
        let (head, hint) = if self.app.offline {
            (
                "Offline session",
                "offline mode is on: searching needs the network",
            )
        } else {
            (
                "Nothing found",
                "f changes the filters, t the type of project",
            )
        };
        if self.nothing(frame, inner, list, head, hint) {
            if let Some(right) = right {
                self.panel(frame, right, "About");
            }
            return;
        }
        self.cards(frame, inner, list, |hit| Card {
            icon: hit.icon.as_ref(),
            title: hit.title.clone(),
            note: format!("by {}", hit.author),
            right: vec![Span::styled(
                format!("↓ {}", count(hit.downloads)),
                self.theme.tone(Tone::Info),
            )],
            sub: hit.description.clone(),
            ..Card::default()
        });
        let (Some(right), Some(hit)) = (right, list.current()) else {
            return;
        };
        let inner = self.panel(frame, right, "About");
        let under = vec![
            Line::styled(format!("by {}", hit.author), self.theme.dim()),
            Line::from(vec![
                Span::styled(
                    format!("↓ {}", count(hit.downloads)),
                    self.theme.tone(Tone::Info),
                ),
                Span::styled(
                    format!("  ♥ {}", count(hit.follows)),
                    self.theme.tone(Tone::Bad),
                ),
            ]),
        ];
        let mut body: Vec<Line> = wrap(&hit.description, self.room(inner))
            .into_iter()
            .map(Line::raw)
            .collect();
        body.push(Line::default());
        let facts = [
            ("Type", hit.kind.clone()),
            ("Tags", hit.categories.join(", ")),
            ("Updated", hit.updated.clone()),
        ];
        body.extend(self.facts(&facts, self.room(inner)));
        self.details(frame, inner, hit.icon.as_ref(), &hit.title, under, body);
    }

    pub(super) fn versions(&self, frame: &mut Frame, area: Rect) {
        let versions = &self.app.versions;
        let (left, right) = halves(area, 70, 60);
        let names: Vec<&str> = VersionTab::ALL.iter().map(|t| t.title()).collect();
        let at = VersionTab::ALL.iter().position(|t| *t == versions.tab);
        let title = self.tabs(&names, at.unwrap_or(0), left.width);
        let mut inner = self.framed(frame, left, title);
        let mark = |installed: bool| {
            Some(if installed {
                ("●", Tone::Accent)
            } else {
                ("○", Tone::Quiet)
            })
        };
        let mut facts: Vec<(&str, String)> = Vec::new();
        let mut name = String::new();
        let mut state = None;
        let mut hint = Vec::new();
        match versions.tab {
            VersionTab::Game => {
                let list = &versions.game;
                inner = self.filter(frame, inner, list);
                if inner.height > 6 {
                    let [line, rest] = split_top(inner, 1);
                    let text = match &versions.note {
                        Some(note) => note.clone(),
                        None => format!("{} · {}", versions.shown.title(), list.len()),
                    };
                    let text = format!(" {}", cut(&text, self.room(line)));
                    frame.render_widget(Paragraph::new(text).style(self.theme.dim()), line);
                    inner = rest;
                }
                let hint_text = "s shows other kinds, R asks again";
                if !self.nothing(frame, inner, list, "No versions", hint_text) {
                    self.cards_one(frame, inner, list, |v| Card {
                        title: v.id.clone(),
                        note: v.loaders.join(", "),
                        mark: mark(v.installed),
                        right: [v.date.clone(), v.kind.clone()]
                            .into_iter()
                            .filter(|t| !t.is_empty())
                            .map(|t| Span::styled(t, self.theme.dim()))
                            .collect(),
                        ..Card::default()
                    });
                }
                if let Some(v) = list.current() {
                    name = format!("Minecraft {}", v.id);
                    state = Some(v.installed);
                    facts.push(("Type", v.kind.clone()));
                    facts.push(("Released", v.date.clone()));
                    facts.push(("Loaders", v.loaders.join(", ")));
                    let java = match versions.needed.get(&v.id) {
                        None => "J shows which".into(),
                        Some(None) => "reading…".into(),
                        Some(Some(Ok(major))) => major.to_string(),
                        Some(Some(Err(e))) => e.clone(),
                    };
                    facts.push(("Java", java));
                    hint.push("Playing an instance installs what it needs by itself.");
                }
            }
            VersionTab::Java => {
                let list = &versions.java;
                inner = self.filter(frame, inner, list);
                let hint_text = "i installs one; games also get the one they need by themselves";
                if !self.nothing(frame, inner, list, "No Java found", hint_text) {
                    self.cards_one(frame, inner, list, |j| Card {
                        title: j.name.clone(),
                        note: j.version.clone(),
                        mark: mark(j.managed),
                        right: vec![if j.managed {
                            self.theme.badge("rml", Tone::Accent)
                        } else {
                            self.theme.badge("system", Tone::Quiet)
                        }],
                        ..Card::default()
                    });
                }
                if let Some(j) = list.current() {
                    name = format!("Java {}", j.name);
                    facts.push(("Version", j.version.clone()));
                    let owner = if j.managed { "rml" } else { "the system" };
                    facts.push(("Belongs to", owner.into()));
                    facts.push(("Program", j.path.clone()));
                }
            }
            #[allow(unreachable_patterns)]
            tab => {
                let list = &versions.loaders;
                inner = self.filter(frame, inner, list);
                let version = self.app.game_version();
                let head = match &version {
                    Some(version) => format!("No {} for {version}", tab.title()),
                    None => "Choose a Minecraft version first".into(),
                };
                if !self.nothing(frame, inner, list, &head, "← goes back to Minecraft") {
                    self.cards_one(frame, inner, list, |l| Card {
                        title: l.version.clone(),
                        mark: mark(l.installed),
                        right: if l.installed {
                            vec![self.theme.badge("installed", Tone::Accent)]
                        } else {
                            Vec::new()
                        },
                        ..Card::default()
                    });
                }
                if let Some(l) = list.current() {
                    name = format!("{} {}", tab.title(), l.version);
                    state = Some(l.installed);
                    facts.push(("Minecraft", version.unwrap_or_default()));
                }
            }
        }
        let Some(right) = right else { return };
        let inner = self.panel(frame, right, "Details");
        if name.is_empty() {
            return;
        }
        facts.retain(|f| !f.1.is_empty());
        let under = state
            .map(|installed| {
                Line::from(if installed {
                    self.theme.badge("installed", Tone::Accent)
                } else {
                    self.theme.badge("not installed", Tone::Quiet)
                })
            })
            .into_iter()
            .collect();
        let mut body = self.facts(&facts, self.room(inner));
        for text in hint {
            body.push(Line::default());
            let lines = wrap(text, self.room(inner));
            body.extend(lines.into_iter().map(|l| Line::styled(l, self.theme.dim())));
        }
        self.details(frame, inner, None, &name, under, body);
    }

    pub(super) fn accounts(&self, frame: &mut Frame, area: Rect) {
        let accounts = &self.app.accounts;
        let (left, right) = halves(area, 70, 60);
        let names: Vec<&str> = AccountTab::ALL.iter().map(|t| t.title()).collect();
        let at = AccountTab::ALL.iter().position(|t| *t == accounts.tab);
        let title = self.tabs(&names, at.unwrap_or(0), left.width);
        let inner = self.framed(frame, left, title);
        if accounts.tab == AccountTab::Profiles {
            let list = &accounts.profiles;
            let inner = self.filter(frame, inner, list);
            let hint = if cfg!(feature = "ely") {
                "Accounts to play with: n signs in with Microsoft, e with Ely.by. Without one the game starts offline"
            } else {
                "n signs in with Microsoft; without an account the game starts offline"
            };
            if self.nothing(frame, inner, list, "No game accounts", hint) {
                if let Some(right) = right {
                    self.panel(frame, right, "Details");
                }
                return;
            }
            let provider = |id: &str| match id {
                "ms" => ("Microsoft", Tone::Info),
                "offline" => ("Offline", Tone::Quiet),
                _ => ("Ely.by", Tone::Accent),
            };
            self.cards(frame, inner, list, |row| {
                let (name, tone) = provider(row.provider);
                let mut right = vec![self.theme.badge(name, tone)];
                if row.default {
                    right.insert(0, self.theme.badge("default", Tone::Accent));
                }
                if row.open {
                    right.insert(0, self.theme.badge("not encrypted", Tone::Warn));
                }
                Card {
                    icon: row.icon.as_ref(),
                    title: row.name.clone(),
                    right,
                    sub: row.uuid.clone(),
                    ..Card::default()
                }
            });
            let (Some(right), Some(row)) = (right, list.current()) else {
                return;
            };
            let inner = self.panel(frame, right, "Details");
            let (name, tone) = provider(row.provider);
            let mut facts = vec![("UUID", row.uuid.clone())];
            if let Some(owned) = row.license {
                let text = if owned {
                    "owns Minecraft"
                } else {
                    "no license"
                };
                facts.push(("License", text.into()));
            }
            if row.open {
                facts.push(("Saved", OPEN_LOGIN.into()));
            }
            facts.push(("Used for", "playing: u sets it for the instance".into()));
            let default = if row.default {
                "launches that name no account"
            } else {
                "no: s makes it the default"
            };
            facts.push(("Default", default.into()));
            facts.retain(|f| !f.1.is_empty());
            let under = vec![Line::from(self.theme.badge(name, tone))];
            let body = self.facts(&facts, self.room(inner));
            self.details(frame, inner, row.icon.as_ref(), &row.name, under, body);
            return;
        }
        #[cfg(feature = "ely")]
        if accounts.tab == AccountTab::Site {
            self.site(frame, inner, right);
            return;
        }
        let list = &accounts.skins;
        let inner = self.filter(frame, inner, list);
        let mut inner = inner;
        if inner.height > 6 {
            let [line, rest] = split_top(inner, 1);
            let pages = accounts.pages.max(1);
            let mut text = format!(
                " {} · page {}/{pages}",
                accounts.source.title(),
                accounts.page.max(1)
            );
            let searched = accounts.searched();
            if !searched.is_empty() {
                text = format!("{text} · {}", clean(&searched));
            }
            let text = cut(&text, usize::from(line.width));
            frame.render_widget(Paragraph::new(text).style(self.theme.dim()), line);
            inner = rest;
        }
        let head = match accounts.source {
            SkinSource::Worn => "You wear no skin",
            _ if accounts.search.is_some() => "No such skins",
            _ => "No skins",
        };
        let hint = if accounts.search.is_some() {
            "f changes the search, Esc ends it"
        } else {
            "s looks elsewhere"
        };
        let gone = self.nothing(frame, inner, list, head, hint);
        if !gone {
            self.cards(frame, inner, list, |row| Card {
                icon: row.icon.as_ref(),
                title: format!("#{}", row.id),
                note: format!("{} wear it", count(row.wearers)),
                right: vec![
                    self.theme
                        .badge(if row.slim { "slim" } else { "classic" }, Tone::Quiet),
                ],
                sub: row.tags.join(", "),
                ..Card::default()
            });
        }
        let Some(right) = right else { return };
        let inner = self.panel(frame, right, "Skin");
        let Some(row) = list.current() else { return };
        let model = if row.slim {
            "slim arms"
        } else {
            "classic arms"
        };
        let mut facts = vec![
            ("Skin", format!("#{}", row.id)),
            ("Model", model.into()),
            (
                "Layers",
                if accounts.inner_only {
                    "base only, v adds the outer one".into()
                } else {
                    "base and outer, v hides the outer one".into()
                },
            ),
            ("Worn by", row.wearers.to_string()),
            ("Views", row.views.to_string()),
            ("Tags", row.tags.join(", ")),
        ];
        facts.retain(|f| !f.1.is_empty());
        let facts = self.facts(&facts, self.room(inner));
        self.portrait(frame, inner, row.icon.as_ref(), facts);
    }

    /// The player as large as the text below it allows.
    fn portrait(
        &self,
        frame: &mut Frame,
        inner: Rect,
        icon: Option<&Source>,
        facts: Vec<Line<'static>>,
    ) {
        let below = u16::try_from(facts.len()).unwrap_or(u16::MAX);
        let height = inner.height.saturating_sub(below + 2).min(20);
        let mut text = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        if let Some(icon) = icon
            && height >= 6
        {
            let icon = &icon.with_outer(!self.app.accounts.inner_only);
            let picture = Rect {
                y: inner.y + 1,
                height,
                ..text
            };
            if !self.images.failed(icon, picture) {
                if !self.images.draw(frame, picture, icon) {
                    self.empty(frame, picture, self.spinner(), "", Tone::Info);
                }
                [_, text] = split_top(text, height + 2);
            }
        }
        frame.render_widget(Paragraph::new(facts), text);
    }

    #[cfg(feature = "ely")]
    fn site(&self, frame: &mut Frame, left: Rect, right: Option<Rect>) {
        let list = &self.app.accounts.site;
        let hint =
            "b takes the login from a browser where you are signed in to ely.by, k takes a key";
        if !self.nothing(frame, left, list, "Not signed in to the skin site", hint) {
            self.cards(frame, left, list, |row| Card {
                icon: row.icon.as_ref(),
                title: if row.nickname.is_empty() {
                    "Saved login".into()
                } else {
                    row.nickname.clone()
                },
                right: {
                    let state = match row.problem {
                        Some(_) => self.theme.badge("not confirmed", Tone::Warn),
                        None => self.theme.badge("signed in", Tone::Accent),
                    };
                    let open = row
                        .open
                        .then(|| self.theme.badge("not encrypted", Tone::Warn));
                    open.into_iter().chain([state]).collect()
                },
                sub: row
                    .problem
                    .clone()
                    .unwrap_or_else(|| "login of the Ely.by site".into()),
                ..Card::default()
            });
        }
        let Some(right) = right else { return };
        let inner = self.panel(frame, right, "What it is for");
        let room = self.room(inner);
        let mut body = Vec::new();
        if let Some(row) = list.current() {
            let from = if row.variable {
                "the variable ELY_COOKIE"
            } else {
                "the saved login"
            };
            let mut facts = vec![("Key from", from.into())];
            if row.open {
                facts.push(("Saved", OPEN_LOGIN.into()));
            }
            if let Some(id) = row.id {
                facts.insert(0, ("Site id", format!("#{id}")));
                let skin = match &row.skin {
                    Some(skin) if skin.tags.is_empty() => format!("skin #{}", skin.id),
                    Some(skin) => format!("skin #{}, {}", skin.id, skin.tags.join(", ")),
                    None => "no skin".into(),
                };
                facts.insert(0, ("Wears", skin));
            }
            body.extend(self.facts(&facts, room));
            body.push(Line::default());
        }
        for text in [
            "The login of the website ely.by, used through its API (morelyapi) for the tab Skins: wear, upload, edit and collect them.",
            "The game does not use it. To play with an Ely.by account, sign in on the tab Game accounts.",
        ] {
            body.extend(
                wrap(text, room)
                    .into_iter()
                    .map(|l| Line::styled(l, self.theme.dim())),
            );
            body.push(Line::default());
        }
        let skin = list.current().and_then(|row| row.skin.as_ref());
        if let Some(skin) = skin {
            self.portrait(frame, inner, skin.icon.as_ref(), body);
            return;
        }
        let title = "Ely.by site";
        self.details(frame, inner, None, title, Vec::new(), body);
    }

    pub(super) fn logs(&self, frame: &mut Frame, area: Rect) {
        let logs = &self.app.logs;
        if logs.show_crash {
            let inner = self.panel(frame, area, &logs.crash.title);
            self.text(frame, inner, &logs.crash);
            return;
        }
        let sources = [LogSource::Launcher, LogSource::Game, LogSource::Report];
        let names = sources.map(LogSource::title);
        let at = sources.iter().position(|s| *s == logs.source).unwrap_or(0);
        let mut block = self.block(self.tabs(&names, at, area.width));
        if logs.follow && area.width >= 60 {
            let mark = Line::styled(" following ", self.theme.tone(Tone::Accent));
            block = block.title(mark.alignment(Alignment::Right));
        }
        if logs.editing || !logs.query.is_empty() {
            let mut spans = vec![Span::styled(" / ", self.theme.strong(Tone::Info))];
            let room = usize::from(area.width.saturating_sub(8));
            spans.extend(self.input(&logs.query, logs.editing, room).spans);
            spans.push(Span::raw(" "));
            block = block.title_bottom(Line::from(spans));
        }
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if logs.target.is_none() {
            let hint = "1 shows the library: select whose logs to read";
            self.empty(frame, inner, "Nothing selected", hint, Tone::Quiet);
            return;
        }
        let query = logs.query.text().to_lowercase();
        let lines: Vec<Line> = logs
            .lines
            .iter()
            .enumerate()
            .skip(logs.top)
            .take(usize::from(inner.height))
            .map(|(i, text)| {
                let shown: String = text.chars().skip(logs.left).collect();
                let style = if logs.found == Some(i) {
                    self.theme.cursor()
                } else if !query.is_empty() && text.to_lowercase().contains(&query) {
                    self.theme.strong(Tone::Accent)
                } else if text.contains("ERROR") || text.contains("FATAL") {
                    self.theme.tone(Tone::Bad)
                } else if text.contains("WARN") {
                    self.theme.tone(Tone::Warn)
                } else if text.starts_with("\tat ") || text.starts_with("    at ") {
                    self.theme.dim()
                } else {
                    Style::new()
                };
                Line::styled(shown, style)
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), inner);
        let fits = usize::from(inner.height);
        self.scrollbar(frame, inner, logs.top, fits, logs.lines.len());
    }

    pub(super) fn settings(&self, frame: &mut Frame, area: Rect) {
        let list = &self.app.settings;
        let (left, right) = halves(area, 70, 60);
        let inner = self.panel(frame, left, "Directories and appearance");
        let background = self.app.active_background().name();
        if self.nothing(frame, inner, list, "Nothing to configure", "") {
            return;
        }
        self.cards(frame, inner, list, |row| {
            let choice = match row.key {
                "theme" => Some(super::theme_name(self.app.theme_index)),
                "background_effect" => Some(background),
                _ => None,
            };
            let badge = if row.overridden {
                self.theme.badge("this session", Tone::Special)
            } else if choice.is_some() {
                self.theme.badge("appearance", Tone::Special)
            } else if row.configured == row.default {
                self.theme.badge("default", Tone::Quiet)
            } else {
                self.theme.badge("changed", Tone::Info)
            };
            let mut right = vec![badge];
            if !row.writable {
                right.insert(0, self.theme.badge("read-only", Tone::Bad));
            }
            Card {
                title: row.about.into(),
                right,
                sub: choice.map_or_else(
                    || match self.app.sizes.iter().find(|s| s.0 == row.key) {
                        Some((_, taken)) => {
                            format!("{} · {}", size(taken.bytes), row.effective)
                        }
                        None => row.effective.clone(),
                    },
                    |name| format!("{name} · Enter to choose"),
                ),
                ..Card::default()
            }
        });
        let (Some(right), Some(row)) = (right, list.current()) else {
            return;
        };
        let inner = self.panel(frame, right, "Details");
        if row.key == "theme" {
            let theme_dir = musutils::fs::config::config_dir("rml").join("themes");
            let facts = vec![
                (
                    "Preview",
                    super::theme_name(self.app.theme_index).to_owned(),
                ),
                ("Theme files", theme_dir.display().to_string()),
            ];
            let mut body = self.facts(&facts, self.room(inner));
            body.push(Line::default());
            body.extend(wrap("Select this row and press Enter to preview themes. Enter applies the preview; Esc discards it.", self.room(inner)).into_iter().map(|line| Line::styled(line, self.theme.dim())));
            self.details(frame, inner, None, row.about, Vec::new(), body);
            return;
        }
        if row.key == "background_effect" {
            let facts = [("Preview", background.to_owned())];
            let mut body = self.facts(&facts, self.room(inner));
            body.push(Line::default());
            let note = "Enter opens the effect picker. B toggles the background for this session.";
            body.extend(
                wrap(note, self.room(inner))
                    .into_iter()
                    .map(|line| Line::styled(line, self.theme.dim())),
            );
            self.details(frame, inner, None, row.about, Vec::new(), body);
            return;
        }
        if matches!(row.key, "offline" | "images" | "discord") {
            let mut facts = vec![("Used now", row.effective.clone())];
            if row.overridden {
                facts.push(("Stored", row.configured.clone()));
            }
            facts.push(("Default", row.default.clone()));
            let mut body = self.facts(&facts, self.room(inner));
            let text = if row.overridden {
                "A flag decides this session; Enter changes what later ones start with."
            } else if row.key == "discord" {
                "Enter opens what your Discord profile shows; it is kept in discord.json."
            } else {
                "Enter switches it; it is kept in tui.json."
            };
            body.push(Line::default());
            let note = wrap(text, self.room(inner));
            body.extend(note.into_iter().map(|l| Line::styled(l, self.theme.dim())));
            self.details(frame, inner, None, row.about, Vec::new(), body);
            return;
        }
        let state = match (row.writable, row.exists) {
            (false, _) => "not writable",
            (true, true) => "there, writable",
            (true, false) => "made when needed",
        };
        let mut facts = vec![("Used now", row.effective.clone())];
        if row.overridden {
            facts.push(("In the file", row.configured.clone()));
        }
        facts.push(("Default", row.default.clone()));
        facts.push(("State", state.into()));
        let taken = self.app.sizes.iter().find(|s| s.0 == row.key);
        if let Some((_, taken)) = taken {
            facts.push((
                "Size",
                format!("{} in {} files", size(taken.bytes), taken.files),
            ));
            if taken.unreadable > 0 {
                facts.push(("Unreadable", format!("{}, not counted", taken.unreadable)));
            }
        } else if self.app.counting && row.key != "auth_path" {
            facts.push(("Size", "counting…".into()));
        }
        let mut body = self.facts(&facts, self.room(inner));
        let text = if row.overridden {
            "Given by a flag or a variable for this session only. w writes it to the file."
        } else {
            "Changing a directory does not move the files in it."
        };
        body.push(Line::default());
        let note = wrap(text, self.room(inner));
        body.extend(note.into_iter().map(|l| Line::styled(l, self.theme.dim())));
        let under = vec![Line::styled(row.key, self.theme.dim())];
        self.details(frame, inner, None, row.about, under, body);
    }

    pub(super) fn commands(&self, frame: &mut Frame, area: Rect) {
        let list = &self.app.commands;
        let (left, right) = halves(area, 70, 50);
        let title = format!("Commands {}", counted(list.total()));
        let inner = self.panel(frame, left, &title);
        let inner = self.filter(frame, inner, list);
        if self.nothing(frame, inner, list, "No commands", "") {
            return;
        }
        self.cards_one(frame, inner, list, |spec| {
            let title = spec.title();
            Card {
                note: if right.is_none() {
                    spec.about.clone()
                } else {
                    String::new()
                },
                title,
                ..Card::default()
            }
        });
        let (Some(right), Some(spec)) = (right, list.current()) else {
            return;
        };
        let inner = self.panel(frame, right, "About");
        let room = self.room(inner);
        let mut body: Vec<Line> = wrap(&spec.about, room).into_iter().map(Line::raw).collect();
        body.push(Line::default());
        for field in &spec.fields {
            let name = match field.kind {
                Kind::Flag => field.label.clone(),
                Kind::Many => format!("{} …", field.label),
                _ => format!("{} ·", field.label),
            };
            let tone = if field.required {
                Tone::Warn
            } else {
                Tone::Info
            };
            let first = field.help.lines().next().unwrap_or("");
            let space = room.saturating_sub(width(&name) + 2);
            body.push(Line::from(vec![
                Span::styled(name, self.theme.tone(tone).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  {}", cut(first, space)), self.theme.dim()),
            ]));
        }
        let title = format!("rml {}", spec.title());
        self.details(frame, inner, None, &title, Vec::new(), body);
    }
}

fn counted(count: usize) -> String {
    if count == 0 {
        String::new()
    } else {
        format!("· {count}")
    }
}
