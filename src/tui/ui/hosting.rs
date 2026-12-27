//! The screen of your own servers.

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use rmlib::extra::server::ServerState;

use rmlib::extra::server::PlayerList;

use super::super::app::{ContentRow, HostRow, HostTab, PlayerRow, PropRow, WorldRow};
use super::super::text::sanitize;
use super::Ui;
use super::theme::Tone;
use super::widgets::{Card, cut, split_top, width, wrap};
use crate::shared::hosting::Reach;

fn state_tone(state: ServerState) -> Tone {
    match state {
        ServerState::Running => Tone::Accent,
        ServerState::Starting | ServerState::Stopping => Tone::Warn,
        ServerState::Crashed => Tone::Bad,
        ServerState::Orphaned => Tone::Special,
        _ => Tone::Quiet,
    }
}

/// `192.168.0.5:25565 (local network, wlan0), 10.1.2.3:25565 (ZeroTier, zt0)`
fn places(reach: &[Reach]) -> String {
    let one = |r: &Reach| format!("{} ({})", r.address, r.network());
    reach.iter().map(one).collect::<Vec<_>>().join(", ")
}

impl Ui<'_> {
    pub(super) fn hosting(&self, frame: &mut Frame, area: Rect) {
        let list = &self.app.hosting.list;
        // Beside each other, or on a narrow terminal the list above
        let (left, right) = if area.width >= 70 {
            let wide = (area.width * 2 / 5).clamp(36, 44);
            let left = Rect {
                width: wide,
                ..area
            };
            let right = Rect {
                x: area.x + wide,
                width: area.width - wide,
                ..area
            };
            (left, right)
        } else if list.is_empty() {
            (area, Rect::default())
        } else {
            let rows = u16::try_from(list.len()).unwrap_or(u16::MAX);
            let high = rows.saturating_add(2).min(area.height / 3).max(3);
            let [top, rest] = split_top(area, high);
            (top, rest)
        };
        let count = match list.total() {
            0 => "Your servers".into(),
            count => format!("Your servers · {count}"),
        };
        let inner = self.panel(frame, left, &count);
        let head = "No servers yet";
        let hint = "n makes one. It runs in the background and goes on when rml is closed";
        if !self.nothing(frame, inner, list, head, hint) {
            self.cards(frame, inner, list, |row| self.server_card(row));
        }
        if right.width == 0 {
            return;
        }
        let tab = self.app.hosting.tab;
        if let Some(row) = self.app.server().filter(|r| r.found.is_some()) {
            let inner = self.panel(frame, right, "Not set up");
            let jars = row.found.as_deref().unwrap_or_default();
            let jars: Vec<String> = jars.iter().map(|jar| sanitize(jar)).collect();
            let head = format!("A folder with {}", jars.join(", "));
            let hint = "Enter makes it a server; its files stay as they are";
            self.empty(frame, inner, &head, hint, Tone::Quiet);
            return;
        }
        let core = self.app.server().map(|r| r.core).unwrap_or_default();
        let content = self.app.server().and_then(|r| r.content);
        let tabs = HostTab::of(core, content);
        let names: Vec<&str> = tabs.iter().map(|t| t.title(content)).collect();
        let at = tabs.iter().position(|t| *t == tab).unwrap_or(0);
        let title = self.tabs(&names, at, right.width);
        let mut block = self.block(title);
        if self.app.hosting.focus {
            block = block.border_style(self.theme.tone(Tone::Accent));
        }
        let log = &self.app.hosting.console;
        if tab == HostTab::Console && (log.editing || !log.query.is_empty()) {
            let mut spans = vec![Span::styled(" / ", self.theme.strong(Tone::Info))];
            let room = usize::from(right.width.saturating_sub(8));
            spans.extend(self.input(&log.query, log.editing, room).spans);
            spans.push(Span::raw(" "));
            block = block.title_bottom(Line::from(spans));
        }
        let inner = block.inner(right);
        frame.render_widget(block, right);
        let Some(row) = self.app.server() else {
            return;
        };
        if let Some(problem) = &row.broken {
            self.empty(frame, inner, problem, "", Tone::Bad);
            return;
        }
        match tab {
            HostTab::Console => self.server_console(frame, inner, row),
            HostTab::Players => self.server_players(frame, inner, row),
            HostTab::Settings => self.server_settings(frame, inner, row),
            HostTab::World => self.server_world(frame, inner),
            HostTab::Content => self.server_content(frame, inner, row),
        }
    }

    fn server_card<'a>(&self, row: &'a HostRow) -> Card<'a> {
        let pending = self.app.hosting.pending.iter().rfind(|p| p.0 == row.name);
        let badge = match pending {
            _ if row.broken.is_some() => self.theme.badge("broken", Tone::Bad),
            Some((_, action)) => self.theme.badge(action.doing(), Tone::Warn),
            None => self.theme.badge(row.state.as_str(), state_tone(row.state)),
        };
        if row.found.is_some() {
            return Card {
                title: row.name.clone(),
                right: vec![self.theme.badge("not set up", Tone::Quiet)],
                sub: match row.version.as_str() {
                    "" => "unknown version".into(),
                    version => format!("Minecraft {version}"),
                },
                ..Card::default()
            };
        }
        let sub = match row.players.len() {
            0 if row.state == ServerState::Running => "nobody online".into(),
            0 => row.join_address(),
            count => format!("{count} online: {}", row.players.join(", ")),
        };
        let sub = match row.runs() {
            Some(core) => format!("{core} · {sub}"),
            None => sub,
        };
        Card {
            icon: row.picture.as_ref(),
            title: row.name.clone(),
            note: row.version.clone(),
            right: vec![badge],
            sub: if row.broken.is_some() {
                "it cannot be read".into()
            } else {
                sub
            },
            off: row.broken.is_some(),
            ..Card::default()
        }
    }

    fn server_console(&self, frame: &mut Frame, mut area: Rect, row: &HostRow) {
        let hosting = &self.app.hosting;
        let log = &hosting.console;
        let room = usize::from(area.width);
        // How it stands, when it does not run
        let note = if let Some(problem) = &hosting.console_error {
            Some((problem.clone(), Tone::Bad))
        } else {
            match row.state {
                ServerState::Stopped => Some((
                    "stopped · the end of the last log · s starts".into(),
                    Tone::Quiet,
                )),
                ServerState::Crashed => {
                    let exit = row.exit.as_deref().unwrap_or("it ended by itself");
                    Some((format!("crashed: {exit} · w says why"), Tone::Bad))
                }
                ServerState::Orphaned => Some((
                    "its background process is gone; s ends it".into(),
                    Tone::Special,
                )),
                ServerState::Running if !row.lan.is_empty() => {
                    Some((places(&row.lan), Tone::Quiet))
                }
                _ => None,
            }
        };
        if let Some((text, tone)) = note
            && area.height > 2
        {
            let [line, rest] = split_top(area, 1);
            let text = cut(&text, room);
            frame.render_widget(Paragraph::new(text).style(self.theme.tone(tone)), line);
            area = rest;
        }
        if row.active() && row.state != ServerState::Orphaned && area.height > 1 {
            let [output, line] = split_top(area, area.height - 1);
            area = output;
            let mut spans = vec![Span::styled("> ", self.theme.strong(Tone::Info))];
            if hosting.focus {
                let room = room.saturating_sub(2);
                spans.extend(self.input(&hosting.input, true, room).spans);
            } else {
                let text = if hosting.input.is_empty() {
                    "Enter types a command"
                } else {
                    hosting.input.text()
                };
                spans.push(Span::styled(
                    cut(text, room.saturating_sub(2)),
                    self.theme.dim(),
                ));
            }
            frame.render_widget(Paragraph::new(Line::from(spans)), line);
        }
        let high = usize::from(area.height);
        let query = log.query.text().to_lowercase();
        let styled = |(at, text): (usize, &String)| {
            let style = if log.found == Some(at) {
                self.theme.cursor()
            } else if !query.is_empty() && text.to_lowercase().contains(&query) {
                self.theme.strong(Tone::Accent)
            } else if text.contains("ERROR") || text.contains("FATAL") {
                self.theme.tone(Tone::Bad)
            } else if text.contains("WARN") {
                self.theme.tone(Tone::Warn)
            } else if text.starts_with("> ") {
                self.theme.tone(Tone::Info)
            } else {
                Style::new()
            };
            wrap(text, room.max(1))
                .into_iter()
                .map(move |part| Line::styled(part, style))
        };
        let numbered = log.lines.iter().enumerate();
        let lines: Vec<Line> = if log.follow {
            // From the end, as many as there is room for
            let mut lines: Vec<Line> = Vec::new();
            for line in numbered.rev() {
                if lines.len() >= high {
                    break;
                }
                let mut parts: Vec<Line> = styled(line).collect();
                parts.append(&mut lines);
                lines = parts;
            }
            lines.split_off(lines.len().saturating_sub(high))
        } else {
            numbered.skip(log.top).flat_map(styled).take(high).collect()
        };
        frame.render_widget(Paragraph::new(lines), area);
    }

    fn server_players(&self, frame: &mut Frame, area: Rect, row: &HostRow) {
        let list = &self.app.hosting.players;
        let hint = if row.active() {
            "a adds to the whitelist, operators or bans"
        } else {
            "start the server to add players"
        };
        if self.nothing(frame, area, list, "Nobody is online or listed", hint) {
            return;
        }
        let room = usize::from(area.width);
        self.cards_in_sections(
            frame,
            area,
            list,
            |player: &PlayerRow| {
                let note = cut(&player.note, room.saturating_sub(width(&player.name) + 6));
                Card {
                    title: player.name.clone(),
                    right: vec![Span::styled(note, self.theme.dim())],
                    ..Card::default()
                }
            },
            |player| match player.list {
                None => "Online",
                Some(PlayerList::Whitelist) => "Whitelist",
                Some(PlayerList::Ops) => "Operators",
                Some(PlayerList::Banned) => "Banned",
                Some(PlayerList::BannedIps) => "Banned addresses",
            },
        );
    }

    fn server_world(&self, frame: &mut Frame, area: Rect) {
        let list = &self.app.hosting.world;
        let hint = "b backs the world up, a adds a data pack";
        if self.nothing(frame, area, list, "No backups or data packs", hint) {
            return;
        }
        let room = usize::from(area.width);
        self.cards_in_sections(
            frame,
            area,
            list,
            |item: &WorldRow| {
                let note = cut(&item.note, room.saturating_sub(width(&item.name) + 6));
                Card {
                    title: item.name.clone(),
                    right: vec![Span::styled(note, self.theme.dim())],
                    off: item.pack == Some(false),
                    ..Card::default()
                }
            },
            |item| match item.pack {
                Some(_) => "Data packs",
                None => "Backups",
            },
        );
    }

    fn server_content(&self, frame: &mut Frame, area: Rect, row: &HostRow) {
        let list = &self.app.hosting.content;
        let what = HostTab::Content.title(row.content).to_lowercase();
        let (head, hint) = match row.content {
            None => (
                "What the jar loads is not known".to_string(),
                "a or Enter chooses it: mods or plugins",
            ),
            Some(content) if content.loaders().is_empty() => (
                format!("No {what}"),
                "to search Modrinth, choose the loader: Settings, Loads",
            ),
            Some(_) => (
                format!("No {what}"),
                "a or Enter searches Modrinth for this server",
            ),
        };
        if self.nothing(frame, area, list, &head, hint) {
            return;
        }
        self.cards(frame, area, list, |item: &ContentRow| Card {
            title: if item.name.is_empty() {
                item.file.clone()
            } else {
                item.name.clone()
            },
            note: item.version.clone(),
            right: (!item.enabled)
                .then(|| self.theme.badge("off", Tone::Quiet))
                .into_iter()
                .collect(),
            sub: if item.about.is_empty() {
                item.file.clone()
            } else {
                item.about.clone()
            },
            off: !item.enabled,
            mark: Some(if item.enabled {
                ("●", Tone::Accent)
            } else {
                ("○", Tone::Quiet)
            }),
            ..Card::default()
        });
    }

    fn server_settings(&self, frame: &mut Frame, area: Rect, row: &HostRow) {
        let room = usize::from(area.width);
        let mut notes: Vec<Line> = Vec::new();
        let mut note = |text: &str, style: Style| {
            let lines = wrap(text, room.saturating_sub(2).max(1));
            notes.extend(
                lines
                    .into_iter()
                    .map(|l| Line::styled(format!(" {l}"), style)),
            );
        };
        if row.open {
            note(
                "Online mode is off: anyone who reaches the server can join under any name.",
                self.theme.strong(Tone::Bad),
            );
        }
        if !row.lan.is_empty() {
            let lan = format!(
                "For others: {}. i asks api.ipify.org for the public IP.",
                places(&row.lan)
            );
            note(&lan, self.theme.dim());
        }
        match &row.waiting {
            _ if !row.active() => {}
            None => note("A change needs a restart (r).", self.theme.dim()),
            Some(keys) if !keys.is_empty() => {
                let text = format!("Waits for a restart (r): {}.", keys.join(", "));
                note(&text, self.theme.tone(Tone::Warn));
            }
            Some(_) => {}
        }
        let below = u16::try_from(notes.len()).unwrap_or(0);
        let below = below.min(area.height / 2);
        let [list, rest] = split_top(area, area.height - below);
        frame.render_widget(Paragraph::new(notes).alignment(Alignment::Left), rest);
        self.cards_one(frame, list, &self.app.hosting.settings, |setting| {
            let setting: &PropRow = setting;
            let (value, style) = if setting.value.is_empty() {
                (setting.default, self.theme.dim())
            } else {
                (setting.value.as_str(), self.theme.tone(Tone::Info))
            };
            let value = cut(value, room.saturating_sub(width(&setting.label) + 6));
            Card {
                title: setting.label.clone(),
                right: vec![Span::styled(value, style)],
                ..Card::default()
            }
        });
    }
}
