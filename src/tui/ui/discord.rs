//! The states on the left, the fields of one in the middle and its card on the right.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use super::super::app::{Cell, DiscordView, Entry};
use super::Ui;
use super::theme::Tone;
use super::widgets::{column, cut, split_top, width, wrap};
use crate::shared::discord::{self, Facts, State, VARIABLES};

const STATES: u16 = 18;
const CARD: u16 = 40;

impl Ui<'_> {
    pub(super) fn discord(&self, frame: &mut Frame, area: Rect, view: &DiscordView) {
        let titles = DiscordView::titles();
        if area.width < STATES + CARD + 50 {
            let title = self.tabs(&titles, view.page, area.width.saturating_sub(2));
            let inner = self.framed(frame, area, title);
            let rows = u16::try_from(view.pages[view.page].len()).unwrap_or(u16::MAX);
            let [fields, rest] = split_top(inner, rows.min(inner.height));
            self.entries(frame, fields, view);
            if rest.height > 1 {
                let [rule, rest] = split_top(rest, 1);
                let line = "─".repeat(usize::from(rule.width));
                frame.render_widget(Paragraph::new(line).style(self.theme.border()), rule);
                let wide = rest.width / 2;
                let (left, right) = (
                    Rect {
                        width: wide,
                        ..rest
                    },
                    Rect {
                        x: rest.x + wide,
                        width: rest.width - wide,
                        ..rest
                    },
                );
                self.entry_help(frame, left, view.current());
                self.discord_card(frame, right, view);
            }
            return;
        }
        let inner = self.panel(frame, area, "Discord activity");
        let states = Rect {
            width: STATES,
            ..inner
        };
        let card = Rect {
            x: inner.right() - CARD,
            width: CARD,
            ..inner
        };
        let middle = Rect {
            x: states.right(),
            width: inner.width - STATES - CARD,
            ..inner
        };
        self.states(frame, states, view, &titles);
        let beside = |frame: &mut Frame, area: Rect| {
            let block = Block::new()
                .borders(Borders::LEFT)
                .border_style(self.theme.border());
            let at = block.inner(area);
            frame.render_widget(block, area);
            at
        };
        let middle = beside(frame, middle);
        let rows = u16::try_from(view.pages[view.page].len()).unwrap_or(u16::MAX);
        let [fields, rest] = split_top(middle, rows.saturating_add(1).min(middle.height));
        self.entries(frame, fields, view);
        self.entry_help(frame, rest, view.current());
        let card = beside(frame, card);
        self.discord_card(frame, card, view);
    }

    fn states(&self, frame: &mut Frame, area: Rect, view: &DiscordView, titles: &[&str]) {
        let settings = view.draft.settings();
        for (at, (title, row)) in titles.iter().zip(area.rows()).enumerate() {
            let off = match at.checked_sub(1) {
                Some(state) => settings.is_off(State::ALL[state]),
                None => !settings.enabled,
            };
            if at == view.page {
                frame.buffer_mut().set_style(row, self.theme.cursor());
            }
            let wrong = view.pages[at].iter().any(|entry| entry.error.is_some());
            let mark = match (wrong, off) {
                (true, _) => Span::styled("! ", self.theme.strong(Tone::Bad)),
                (_, true) => Span::styled("○ ", self.theme.dim()),
                _ => Span::styled("● ", self.theme.tone(Tone::Accent)),
            };
            let style = if at == view.page {
                Style::new().add_modifier(Modifier::BOLD)
            } else {
                Style::new()
            };
            let title = Span::styled(title.to_string(), style);
            frame.render_widget(Paragraph::new(Line::from(vec![mark, title])), row);
        }
    }

    fn entries(&self, frame: &mut Frame, area: Rect, view: &DiscordView) {
        let entries = &view.pages[view.page];
        let label = entries.iter().map(|e| width(e.label)).max().unwrap_or(0);
        let room = usize::from(area.width).saturating_sub(label + 5);
        let fits = usize::from(area.height).max(1);
        let top = (view.row + 1).saturating_sub(fits);
        for ((at, entry), row) in entries.iter().enumerate().skip(top).zip(area.rows()) {
            let active = at == view.row;
            if active {
                frame.buffer_mut().set_style(row, self.theme.cursor());
            }
            let style = if entry.error.is_some() {
                self.theme.strong(Tone::Bad)
            } else if active {
                Style::new().add_modifier(Modifier::BOLD)
            } else {
                self.theme.dim()
            };
            let mark = if active { "▌ " } else { "  " };
            let mut spans = vec![
                Span::styled(mark, self.theme.strong(Tone::Accent)),
                Span::styled(format!("{}  ", column(entry.label, label)), style),
            ];
            spans.extend(self.entry_value(view, entry, active, room));
            frame.render_widget(Paragraph::new(Line::from(spans)), row);
        }
    }

    fn entry_value(
        &self,
        view: &DiscordView,
        entry: &Entry,
        active: bool,
        room: usize,
    ) -> Vec<Span<'static>> {
        let settings = view.draft.settings();
        match entry.cell.switched(settings) {
            Some(true) => return vec![Span::styled("● on", self.theme.tone(Tone::Accent))],
            Some(false) => return vec![Span::styled("○ off", self.theme.dim())],
            None => {}
        }
        if let Cell::Text(state, field) = entry.cell
            && entry.input.is_empty()
            && !active
        {
            let button = settings.look(state).button(field);
            let usual = button.map_or("–", |button| button.text());
            return vec![Span::styled(cut(usual, room), self.theme.dim())];
        }
        self.input(&entry.input, active, room).spans
    }

    fn entry_help(&self, frame: &mut Frame, area: Rect, entry: &Entry) {
        let room = usize::from(area.width.saturating_sub(3)).max(1);
        let mut lines: Vec<Line> = Vec::new();
        let mut say = |text: &str, style: Style| {
            let wrapped = wrap(text, room).into_iter();
            lines.extend(wrapped.map(|line| Line::styled(line, style)));
        };
        if let Some(error) = &entry.error {
            say(error, self.theme.tone(Tone::Bad));
        }
        let text = match entry.cell {
            Cell::Switch(None) => "Shows what you do in your Discord profile",
            Cell::Switch(Some(State::Launcher)) => {
                "Shown while no game runs, and instead of what is off"
            }
            Cell::Switch(Some(State::Multiplayer)) => {
                "Off shows singleplayer instead, with the name of the server as the world"
            }
            Cell::Switch(Some(_)) => "Off shows the launcher instead",
            Cell::Key(discord::Key::HideAddress) => {
                "Everybody who sees your profile sees the address. On leaves it out, with the icon of the server and the join button"
            }
            Cell::Key(discord::Key::HideWorld) => "Shows Hidden world instead of the name",
            Cell::Key(discord::Key::HideNick) => "Leaves out your nickname, head and profile",
            Cell::Key(discord::Key::Idle) => {
                "Minutes without mouse and keyboard until the second line says Away; 0 is never"
            }
            Cell::Time(_) => "One clock for everything, since rml was opened",
            Cell::Line(..) => "Up to 128 characters; empty takes the line away. Values:",
            Cell::Text(..) => "Up to 32 characters; empty for the usual text",
            Cell::Picture(..) | Cell::Opens(..) => "←/→ choose, or type a link with https://",
        };
        say(text, self.theme.dim());
        let mut pair = |name: String, about: &str| {
            let space = room.saturating_sub(width(&name) + 2);
            lines.push(Line::from(vec![
                Span::styled(name, self.theme.tone(Tone::Info)),
                Span::styled(format!("  {}", cut(about, space)), self.theme.dim()),
            ]));
        };
        if let Cell::Line(state, _) = entry.cell {
            for (name, about, _) in VARIABLES.iter().filter(|known| known.2.contains(&state)) {
                pair(format!("{{{name}}}"), about);
            }
        }
        for (name, about) in entry.cell.names() {
            pair(name.to_string(), about);
        }
        frame.render_widget(Paragraph::new(lines), padded(area));
    }

    fn discord_card(&self, frame: &mut Frame, area: Rect, view: &DiscordView) {
        let settings = view.draft.settings();
        let state = view.state();
        let area = padded(area);
        let room = usize::from(area.width);
        let mut lines = vec![Line::styled(
            cut(&format!("{state}, with example values"), room),
            self.theme.dim(),
        )];
        for line in discord::draw(&discord::card_of(settings, state, &Facts::example()), false) {
            lines.push(Line::raw(cut(&line, room)));
        }
        let note = if !settings.enabled {
            Some("The activity is off: nothing is shown".to_string())
        } else if settings.is_off(state) {
            Some(match settings.shown_as(state) {
                Some(shown) => format!("Off: {shown} is shown instead"),
                None => "Off: nothing is shown instead".into(),
            })
        } else {
            None
        };
        if let Some(note) = note {
            lines.push(Line::default());
            let note = wrap(&note, room).into_iter();
            lines.extend(note.map(|line| Line::styled(line, self.theme.tone(Tone::Warn))));
        }
        frame.render_widget(Paragraph::new(lines), area);
    }
}

fn padded(area: Rect) -> Rect {
    Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        ..area
    }
}
