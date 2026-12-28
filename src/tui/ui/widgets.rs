//! The parts the screens are made of.

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use super::super::app::{List, Page, Row};
use super::super::images::Source;
use super::super::input::Input;
use super::super::tasks::is_rule;
use super::Ui;
use super::theme::{Colors, Tone};

pub fn width(text: &str) -> usize {
    Span::raw(text).width()
}

/// `text` cut to `room` columns; what is cut ends with `…`.
pub fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let wide = width(c.encode_utf8(&mut [0; 4]));
        if used + wide > room.saturating_sub(1) {
            break;
        }
        out.push(c);
        used += wide;
    }
    if room > 0 {
        out.push('…');
    }
    out
}

/// [`cut`] and padded to exactly `room` columns.
pub fn column(text: &str, room: usize) -> String {
    let mut out = cut(text, room);
    let used = width(&out);
    out.extend(std::iter::repeat_n(' ', room.saturating_sub(used)));
    out
}

/// Breaks at spaces, and inside words only if one is longer than a line.
pub fn wrap(text: &str, room: usize) -> Vec<String> {
    let room = room.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    let indent: String = text.chars().take_while(|c| *c == ' ').collect();
    if indent.len() < room / 2 {
        used = indent.len();
        line.push_str(&indent);
    }
    let mut fresh = true;
    for word in text.split_whitespace() {
        let wide = width(word);
        if !fresh && used + 1 + wide > room {
            lines.push(std::mem::take(&mut line));
            used = 0;
            fresh = true;
        }
        if !fresh {
            line.push(' ');
            used += 1;
        }
        for c in word.chars() {
            let one = width(c.encode_utf8(&mut [0; 4]));
            if used + one > room && used > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push(c);
            used += one;
        }
        fresh = false;
    }
    lines.push(line);
    lines
}

pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// Columns of a line of spans.
fn wide(spans: &[Span]) -> usize {
    spans.iter().map(Span::width).sum()
}

/// `12345` as `12.3k`.
pub fn count(value: u64) -> String {
    match value {
        0..1_000 => value.to_string(),
        1_000..1_000_000 => format!("{:.1}k", value as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1}M", value as f64 / 1e6),
        _ => format!("{:.1}B", value as f64 / 1e9),
    }
}

/// A row of a list, with one line or two.
#[derive(Default)]
pub struct Card<'a> {
    pub icon: Option<&'a Source>,
    pub title: String,
    /// After the title, quieter.
    pub note: String,
    pub right: Vec<Span<'static>>,
    pub sub: String,
    /// Switched off.
    pub off: bool,
    pub mark: Option<(&'static str, Tone)>,
}

/// The first letters of the first two words.
fn monogram(name: &str) -> String {
    let mut words = name
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| w.chars().next());
    let first = words.next();
    let second = words
        .next()
        .or_else(|| name.chars().filter(|c| c.is_alphanumeric()).nth(1));
    let mut out = String::new();
    for c in [first, second].into_iter().flatten() {
        if width(&out) + width(&c.to_string()) <= 2 {
            out.extend(c.to_uppercase().take(1));
        }
    }
    out
}

impl Ui<'_> {
    pub fn block(&self, title: Line<'static>) -> Block<'static> {
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(self.theme.border())
            .title(title)
    }

    /// A panel with a plain title; what is inside it.
    pub fn panel(&self, frame: &mut Frame, area: Rect, title: &str) -> Rect {
        let title = cut(title, usize::from(area.width.saturating_sub(4)));
        let title = Line::styled(
            format!(" {title} "),
            self.theme.role("panel_title").add_modifier(Modifier::BOLD),
        );
        self.framed(frame, area, title)
    }

    pub fn framed(&self, frame: &mut Frame, area: Rect, title: Line<'static>) -> Rect {
        let block = self.block(title);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        inner
    }

    /// The parts of a screen as the title of its panel. Without room for all of
    /// them, those around the current one, with arrows to where there are more.
    pub fn tabs(&self, names: &[&str], at: usize, room: u16) -> Line<'static> {
        let room = usize::from(room);
        let wide = |names: &[&str]| names.iter().map(|n| width(n) + 3).sum::<usize>() + 4;
        let (mut from, mut to) = (0, names.len());
        if wide(names) > room {
            // The arrows
            let room = room.saturating_sub(4);
            to = (at + 1).min(names.len());
            while from + 1 < to && wide(&names[from..to]) > room {
                from += 1;
            }
            while to < names.len() && wide(&names[from..=to]) <= room {
                to += 1;
            }
        }
        let arrow = |text: &'static str| Span::styled(text, self.theme.role("tabs"));
        let mut spans = vec![Span::raw(" ")];
        if from > 0 {
            spans.push(arrow("‹ "));
        }
        for (i, name) in names.iter().enumerate().take(to).skip(from) {
            if i > from {
                spans.push(Span::styled(" │ ", self.theme.component()));
            }
            let style = if i == at {
                self.theme.tab().add_modifier(Modifier::UNDERLINED)
            } else {
                self.theme.role("tabs")
            };
            spans.push(Span::styled(cut(name, room.saturating_sub(10)), style));
        }
        if to < names.len() {
            spans.push(arrow(" ›"));
        }
        spans.push(Span::raw(" "));
        Line::from(spans)
    }

    /// What a list says when it has nothing: a head line and what to do.
    pub fn empty(&self, frame: &mut Frame, area: Rect, head: &str, hint: &str, tone: Tone) {
        let room = usize::from(area.width.saturating_sub(4)).clamp(1, 56);
        let mut lines: Vec<Line> = wrap(head, room)
            .into_iter()
            .map(|l| Line::styled(l, self.theme.strong(tone)))
            .collect();
        if !hint.is_empty() && usize::from(area.height) > lines.len() + 1 {
            lines.push(Line::default());
            let hint = wrap(hint, room);
            lines.extend(hint.into_iter().map(|l| Line::styled(l, self.theme.dim())));
        }
        let height = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let area = centered(area, area.width, height);
        let text = Paragraph::new(lines).alignment(Alignment::Center);
        frame.render_widget(text, area);
    }

    pub fn spinner(&self) -> &'static str {
        const TURNS: [&str; 8] = ["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];
        TURNS[self.app.spinner % TURNS.len()]
    }

    /// The state of a list without rows. Whether it had none.
    pub fn nothing<T: Row>(
        &self,
        frame: &mut Frame,
        area: Rect,
        list: &List<T>,
        head: &str,
        hint: &str,
    ) -> bool {
        if !list.is_empty() {
            return false;
        }
        if list.loading {
            let text = format!("{} loading…", self.spinner());
            self.empty(frame, area, &text, "", Tone::Info);
        } else if let Some(error) = &list.error {
            self.empty(frame, area, error, "R tries again", Tone::Bad);
        } else if list.total() > 0 {
            let head = format!("Nothing matches '{}'", list.query.text());
            self.empty(frame, area, &head, "Esc shows everything", Tone::Quiet);
        } else {
            self.empty(frame, area, head, hint, Tone::Accent);
        }
        true
    }

    /// The filter of a list as a line under its panel title; what is left.
    pub fn filter<T: Row>(&self, frame: &mut Frame, area: Rect, list: &List<T>) -> Rect {
        if (!list.editing && list.query.is_empty()) || area.height < 2 {
            return area;
        }
        let [line, rest] = split_top(area, 1);
        let mut spans = vec![Span::styled(" / ", self.theme.strong(Tone::Info))];
        let found = format!(" {}/{} ", list.len(), list.total());
        let room = usize::from(line.width).saturating_sub(3 + found.len());
        spans.extend(self.input(&list.query, list.editing, room).spans);
        frame.render_widget(Paragraph::new(Line::from(spans)), line);
        let right = Paragraph::new(Line::styled(found, self.theme.dim()));
        frame.render_widget(right.alignment(Alignment::Right), line);
        rest
    }

    /// An input with its cursor in view.
    pub fn input(&self, input: &Input, active: bool, room: usize) -> Line<'static> {
        self.input_text(input.parts(), active, room)
    }

    pub fn input_text(
        &self,
        (before, after): (&str, &str),
        active: bool,
        room: usize,
    ) -> Line<'static> {
        if !active {
            return Line::raw(cut(&format!("{before}{after}"), room));
        }
        let room = room.max(2);
        // As much before the cursor as fits, leaving some for what follows
        let ahead = width(after).min(room / 4);
        let mut start = before.len();
        let mut used = 1 + ahead;
        for (i, c) in before.char_indices().rev() {
            used += width(c.encode_utf8(&mut [0; 4]));
            if used > room {
                break;
            }
            start = i;
        }
        let left = &before[start..];
        let mut rest = after.chars();
        let under = rest.next().map_or(" ".to_string(), |c| c.to_string());
        let space = room.saturating_sub(width(left) + width(&under));
        let cursor = Style::new().add_modifier(Modifier::REVERSED);
        Line::from(vec![
            Span::raw(left.to_string()),
            Span::styled(under, cursor),
            Span::raw(cut(rest.as_str(), space)),
        ])
    }

    /// The icon, or a tile with the first letters of the name.
    pub fn tile(&self, frame: &mut Frame, area: Rect, icon: Option<&Source>, name: &str) {
        if let Some(icon) = icon
            && self.images.crisp()
            && self.images.draw(frame, area, icon)
        {
            return;
        }
        let color = self.theme.tile(name);
        let letters = format!("{:^4}", monogram(name));
        let style = match self.theme.colors {
            Colors::None => Style::new().add_modifier(Modifier::REVERSED),
            Colors::Basic => Style::new().fg(Color::Black).bg(color),
            Colors::True => Style::new().fg(Color::Rgb(236, 242, 238)).bg(color),
        };
        let letters = Line::styled(letters, style.add_modifier(Modifier::BOLD));
        let mut lines = vec![letters];
        if self.theme.colors != Colors::None {
            lines.push(Line::styled("▀▀▀▀", Style::new().fg(color)));
        }
        frame.render_widget(Paragraph::new(lines), area);
    }

    /// Rows of which the selected one is always in view.
    pub fn cards<'a, T: Row + 'a>(
        &self,
        frame: &mut Frame,
        area: Rect,
        list: &'a List<T>,
        card: impl Fn(&'a T) -> Card<'a>,
    ) {
        let tall = self.app.cards() && area.width >= 34;
        self.list(frame, area, list, card, tall, |_| None);
    }

    /// The same with a line between rows of different sections.
    pub fn cards_in_sections<'a, T: Row + 'a>(
        &self,
        frame: &mut Frame,
        area: Rect,
        list: &'a List<T>,
        card: impl Fn(&'a T) -> Card<'a>,
        section: impl Fn(&'a T) -> &'static str,
    ) {
        let tall = self.app.cards() && area.width >= 34;
        let first = list.iter().next().map(&section);
        // What a filter finds is ordered by how well it fits
        let divided = list.query.is_empty() && list.iter().any(|row| Some(section(row)) != first);
        self.list(frame, area, list, card, tall, |row| {
            divided.then(|| section(row))
        });
    }

    /// The same with one line a row.
    pub fn cards_one<'a, T: Row + 'a>(
        &self,
        frame: &mut Frame,
        area: Rect,
        list: &'a List<T>,
        card: impl Fn(&'a T) -> Card<'a>,
    ) {
        self.list(frame, area, list, card, false, |_| None);
    }

    fn list<'a, T: Row + 'a>(
        &self,
        frame: &mut Frame,
        area: Rect,
        list: &'a List<T>,
        card: impl Fn(&'a T) -> Card<'a>,
        tall: bool,
        section: impl Fn(&'a T) -> Option<&'static str>,
    ) {
        /// A row by its index, or the head of a section.
        enum Part {
            Head(&'static str),
            Item(usize),
        }
        let step = if tall { 2 } else { 1 };
        // Every part with the line it starts at
        let mut parts: Vec<(usize, Part)> = Vec::new();
        let (mut lines, mut chosen, mut last) = (0, 0, None);
        for (i, item) in list.iter().enumerate() {
            let name = section(item);
            if name != last {
                parts.extend(name.map(|name| (lines, Part::Head(name))));
                lines += usize::from(name.is_some());
                last = name;
            }
            if i == list.selected {
                chosen = lines;
            }
            parts.push((lines, Part::Item(i)));
            lines += step;
        }
        let fits = usize::from(area.height);
        let bar = lines > fits && area.width > 10;
        let room = Rect {
            width: area.width - u16::from(bar),
            ..area
        };
        let wanted = chosen
            .saturating_sub(fits / 2)
            .min(lines.saturating_sub(fits));
        // Never half a row at the top, and never past the selected one
        let starts = parts.iter().map(|p| p.0);
        let top = starts.clone().find(|at| *at >= wanted).unwrap_or(0);
        let top = if fits < step { chosen } else { top };
        let items: Vec<&T> = list.iter().collect();
        for (at, part) in parts.iter().skip_while(|p| p.0 < top) {
            let high = match part {
                Part::Head(_) => 1,
                Part::Item(_) => step.min(fits),
            };
            if at - top + high > fits {
                break;
            }
            let row = Rect {
                y: room.y + u16::try_from(at - top).unwrap_or(0),
                height: u16::try_from(high).unwrap_or(1),
                ..room
            };
            match part {
                Part::Head(name) => self.section(frame, row, name),
                Part::Item(i) => self.card(frame, row, &card(items[*i]), *i == list.selected, tall),
            }
        }
        if bar {
            self.scrollbar(frame, area, top.min(lines - fits), fits, lines);
        }
    }

    fn section(&self, frame: &mut Frame, row: Rect, name: &str) {
        let room = usize::from(row.width);
        let name = cut(name, room.saturating_sub(6));
        let rest = "─".repeat(room.saturating_sub(width(&name) + 5));
        let line = Line::from(vec![
            Span::styled("── ", self.theme.border()),
            Span::styled(name, self.theme.dim()),
            Span::styled(format!(" {rest}"), self.theme.border()),
        ]);
        frame.render_widget(Paragraph::new(line), row);
    }

    fn card(&self, frame: &mut Frame, row: Rect, card: &Card, selected: bool, tall: bool) {
        let theme = self.theme;
        if selected {
            frame.buffer_mut().set_style(row, theme.cursor());
            let bar =
                vec![Line::styled("▌", theme.strong(Tone::Accent)); usize::from(row.height)];
            frame.render_widget(Paragraph::new(bar), Rect { width: 1, ..row });
        }
        let mut left = 2;
        if tall {
            let tile = Rect {
                x: row.x + 2,
                width: 4,
                ..row
            };
            self.tile(frame, tile, card.icon, &card.title);
            left = 7;
        }
        let text = Rect {
            x: row.x + left,
            width: row.width.saturating_sub(left + 1),
            ..row
        };
        let room = usize::from(text.width);
        // The name matters more than what is right of it
        let mut right: &[Span] = &card.right;
        while wide(right) + right.len() + 12.min(width(&card.title)) > room && !right.is_empty() {
            right = &right[..right.len() - 1];
        }
        let taken = wide(right) + right.len();
        let mut title = Vec::new();
        let mut space = room.saturating_sub(taken);
        if let Some((mark, tone)) = card.mark {
            title.push(Span::styled(format!("{mark} "), theme.tone(tone)));
            space = space.saturating_sub(width(mark) + 1);
        }
        let name = cut(&card.title, space);
        space = space.saturating_sub(width(&name) + 2);
        let style = if card.off {
            theme.dim()
        } else {
            Style::new().add_modifier(Modifier::BOLD)
        };
        title.push(Span::styled(name, style));
        if !card.note.is_empty() && space >= 4 {
            let note = cut(&card.note, space);
            title.push(Span::styled(format!("  {note}"), theme.dim()));
        }
        frame.render_widget(
            Paragraph::new(Line::from(title)),
            Rect { height: 1, ..text },
        );
        if !right.is_empty() {
            let mut spans = Vec::new();
            for span in right {
                spans.push(Span::raw(" "));
                spans.push(span.clone());
            }
            let line = Paragraph::new(Line::from(spans)).alignment(Alignment::Right);
            frame.render_widget(line, Rect { height: 1, ..text });
        }
        if tall && text.height > 1 {
            let sub = Line::styled(cut(&card.sub, room), theme.dim());
            let at = Rect {
                y: text.y + 1,
                height: 1,
                ..text
            };
            frame.render_widget(Paragraph::new(sub), at);
        }
    }

    pub fn scrollbar(&self, frame: &mut Frame, area: Rect, top: usize, fits: usize, len: usize) {
        if len <= fits || area.height < 3 || area.width == 0 {
            return;
        }
        let height = usize::from(area.height);
        let size = (height * fits / len).clamp(1, height);
        let start = (height - size) * top.min(len - fits) / (len - fits);
        let lines: Vec<Line> = (0..height)
            .map(|y| {
                if (start..start + size).contains(&y) {
                    Line::styled("┃", self.theme.tone(Tone::Accent))
                } else {
                    Line::styled("│", self.theme.border())
                }
            })
            .collect();
        let bar = Rect {
            x: area.right() - 1,
            width: 1,
            ..area
        };
        frame.render_widget(Paragraph::new(lines), bar);
    }

    /// Labels and values, the values wrapped beside their labels.
    pub fn facts(&self, facts: &[(&str, String)], room: usize) -> Vec<Line<'static>> {
        let label = facts.iter().map(|f| width(f.0)).max().unwrap_or(0) + 2;
        let mut lines = Vec::new();
        for (name, value) in facts {
            let rows = wrap(value, room.saturating_sub(label));
            for (i, row) in rows.into_iter().enumerate() {
                let head = if i == 0 { *name } else { "" };
                let style = if matches!(*name, "Problem" | "Unfinished") {
                    self.theme.tone(Tone::Bad)
                } else {
                    Style::new()
                };
                lines.push(Line::from(vec![
                    Span::styled(column(head, label), self.theme.dim()),
                    Span::styled(row, style),
                ]));
            }
        }
        lines
    }

    /// A picture with the name beside it, then text: the pane of details.
    pub fn details(
        &self,
        frame: &mut Frame,
        area: Rect,
        icon: Option<&Source>,
        title: &str,
        under: Vec<Line<'static>>,
        body: Vec<Line<'static>>,
    ) {
        let area = Rect {
            x: area.x + 1,
            width: area.width.saturating_sub(2),
            ..area
        };
        let picture = Rect {
            width: 12,
            height: 6,
            ..area
        };
        let shown = area.width >= 28
            && area.height >= 14
            && icon.is_some_and(|icon| {
                self.images.draw(frame, picture, icon) || !self.images.failed(icon, picture)
            });
        let head = if shown {
            Rect {
                x: area.x + 14,
                width: area.width - 14,
                ..area
            }
        } else {
            area
        };
        let bold = self.theme.strong(Tone::Accent);
        let mut lines: Vec<Line> = wrap(title, usize::from(head.width))
            .into_iter()
            .take(3)
            .map(|l| Line::styled(l, bold))
            .collect();
        lines.extend(under);
        let used = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let used = if shown { used.max(6) } else { used } + 1;
        frame.render_widget(Paragraph::new(lines), head);
        if used < area.height {
            let rest = Rect {
                y: area.y + used,
                height: area.height - used,
                ..area
            };
            frame.render_widget(Paragraph::new(body), rest);
        }
    }

    /// The lines of a text as they fit, from its scroll position.
    pub fn text(&self, frame: &mut Frame, area: Rect, page: &Page) {
        let room = usize::from(area.width.saturating_sub(2));
        let fits = usize::from(area.height);
        let lines: Vec<Line> = page
            .lines
            .iter()
            .skip(page.scroll)
            .take(fits)
            .flat_map(|line| self.styled(line, room))
            .collect();
        let inside = Rect {
            x: area.x + 1,
            width: area.width.saturating_sub(2),
            ..area
        };
        frame.render_widget(Paragraph::new(lines), inside);
        self.scrollbar(frame, area, page.scroll, fits, page.lines.len());
    }

    /// Headings of Markdown and the first words of plans and reports in colour.
    fn styled(&self, line: &str, room: usize) -> Vec<Line<'static>> {
        if is_rule(line) {
            return vec![Line::styled("─".repeat(room), self.theme.border())];
        }
        let tone = |tone| self.theme.tone(tone);
        let (text, style) = if let Some(head) = line.strip_prefix('#') {
            let head = head.trim_start_matches('#').trim();
            (head.to_string(), self.theme.strong(Tone::Accent))
        } else {
            let style = match line.split_whitespace().next().unwrap_or("") {
                "add" | "restore" => tone(Tone::Accent),
                "upgrade" | "replace" | "fix:" | "run:" => tone(Tone::Info),
                "remove" | "problem" => tone(Tone::Bad),
                "kept" | "left" | "unknown" | "read:" => self.theme.dim(),
                _ => Style::new(),
            };
            let text = match line.trim_start().strip_prefix("- ") {
                Some(item) => format!("• {item}"),
                None => line.replace("**", ""),
            };
            (text, style)
        };
        wrap(&text, room)
            .into_iter()
            .map(|l| Line::styled(l, style))
            .collect()
    }

    /// A box just large enough for the text.
    pub fn popup(&self, frame: &mut Frame, area: Rect, page: &Page, tone: Tone) {
        let longest = page.lines.iter().map(|l| width(l)).max().unwrap_or(0);
        let wide = longest.max(width(&page.title)).saturating_add(6);
        let wide = u16::try_from(wide).unwrap_or(u16::MAX).clamp(30, 76);
        let room = usize::from(wide.min(area.width).saturating_sub(4));
        let rows: usize = page.lines.iter().map(|l| wrap(l, room).len()).sum();
        let height = u16::try_from(rows + 4).unwrap_or(u16::MAX);
        let at = centered(area, wide, height);
        frame.render_widget(Clear, at);
        let title = cut(&page.title, usize::from(at.width.saturating_sub(4)));
        let block = self
            .block(Line::styled(format!(" {title} "), self.theme.strong(tone)))
            .border_style(self.theme.tone(tone));
        let inner = block.inner(at);
        frame.render_widget(block, at);
        let inner = if inner.height > 3 {
            Rect {
                y: inner.y + 1,
                height: inner.height - 1,
                ..inner
            }
        } else {
            inner
        };
        self.text(frame, inner, page);
    }
}

pub fn split_top(area: Rect, height: u16) -> [Rect; 2] {
    let height = height.min(area.height);
    [
        Rect { height, ..area },
        Rect {
            y: area.y + height,
            height: area.height - height,
            ..area
        },
    ]
}
