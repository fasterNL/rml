//! What is shown over a screen.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use super::super::app::{CreateForm, LOADERS, List, Overlay, Page, ProjectView, Prompt, Row};
use super::super::form::{Field, Form, Kind, Value};
use super::Ui;
use super::theme::Tone;
use super::widgets::{Card, centered, column, cut, split_top, width, wrap};

impl Ui<'_> {
    pub(super) fn overlay(&self, frame: &mut Frame, area: Rect) {
        match &self.app.overlay {
            Overlay::None => {}
            Overlay::Help(page) => {
                let inner = self.panel(frame, area, &page.title);
                self.text(frame, inner, page);
            }
            Overlay::Confirm { lines, .. } => self.popup(frame, area, lines, Tone::Warn),
            Overlay::Create(form) => self.create(frame, area, form),
            Overlay::Prompt { kind, input } => {
                let (title, note) = match kind {
                    Prompt::Clone(source) => (format!("Copy {source}"), "Name of the copy"),
                    Prompt::Snapshot(name) => (
                        format!("Snapshot of {name}"),
                        "A note for the list, or nothing",
                    ),
                    Prompt::Directory => (
                        "Add a game directory".into(),
                        "It is listed in the library; nothing in it is changed",
                    ),
                    Prompt::Setting(key) => (
                        format!("Change {key}"),
                        "The new directory; files are not moved",
                    ),
                };
                let inner = self.dialog(frame, area, 66, 6, &title);
                let line = self.input(input, true, usize::from(inner.width));
                let note = cut(note, usize::from(inner.width));
                let lines = vec![Line::styled(note, self.theme.dim()), Line::default(), line];
                frame.render_widget(Paragraph::new(lines), inner);
            }
            Overlay::Snapshots { instance, list } => {
                let title = format!("Snapshots of {instance}");
                self.choose(frame, area, &title, list, |row| row.label.clone());
            }
            Overlay::Backups { world, list, .. } => {
                let title = format!("Backups of {world}");
                self.choose(frame, area, &title, list, |row| row.label.clone());
            }
            Overlay::Menu { title, list } => {
                self.choose(frame, area, title, list, |item| item.label.clone());
            }
            Overlay::Project(view) => self.project(frame, area, view),
            Overlay::Plan(view) => {
                let tone = if view.blocked {
                    Tone::Bad
                } else {
                    Tone::Accent
                };
                self.popup(frame, area, &view.page, tone);
            }
            Overlay::Form(form) => self.form(frame, area, form, "Command"),
            Overlay::Filters(form) => self.form(frame, area, form, "Filters"),
            Overlay::Console => self.console(frame, area),
        }
    }

    /// An empty box in the middle; what is inside, with some air.
    fn dialog(&self, frame: &mut Frame, area: Rect, wide: u16, high: u16, title: &str) -> Rect {
        let at = centered(area, wide, high);
        frame.render_widget(Clear, at);
        let title = cut(title, usize::from(at.width.saturating_sub(4)));
        let block = self
            .block(Line::styled(
                format!(" {title} "),
                self.theme.strong(Tone::Accent),
            ))
            .border_style(self.theme.tone(Tone::Accent));
        let inner = block.inner(at);
        frame.render_widget(block, at);
        Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        }
    }

    fn choose<'a, T: Row + 'a>(
        &self,
        frame: &mut Frame,
        area: Rect,
        title: &str,
        list: &'a List<T>,
        label: impl Fn(&T) -> String,
    ) {
        let longest = list.all().iter().map(|r| width(&label(r))).max();
        let wide = longest.unwrap_or(0).max(width(title)).max(34) + 8;
        let wide = u16::try_from(wide).unwrap_or(u16::MAX);
        let extra = if list.editing || !list.query.is_empty() {
            3
        } else {
            2
        };
        let high = u16::try_from(list.total() + extra).unwrap_or(u16::MAX);
        let inner = self.dialog(frame, area, wide, high, title);
        let inner = self.filter(frame, inner, list);
        if self.nothing(frame, inner, list, "Nothing here", "") {
            return;
        }
        self.cards_one(frame, inner, list, |row| Card {
            title: label(row),
            ..Card::default()
        });
    }

    fn create(&self, frame: &mut Frame, area: Rect, form: &CreateForm) {
        let inner = self.dialog(frame, area, 62, 8, "New instance");
        let room = usize::from(inner.width).saturating_sub(18);
        let field = |i: usize, label: &str, value: Line<'static>, empty: bool, note: &str| {
            let active = form.field == i;
            let style = if active {
                self.theme.strong(Tone::Accent)
            } else {
                Style::new()
            };
            let mark = if active { "▌ " } else { "  " };
            let mut spans = vec![Span::styled(format!("{mark}{}", column(label, 16)), style)];
            if empty && !active {
                spans.push(Span::styled(note.to_string(), self.theme.dim()));
            } else {
                spans.extend(value.spans);
            }
            Line::from(spans)
        };
        let text = |i: usize, input| self.input(input, form.field == i, room);
        let loader = LOADERS[form.loader.min(LOADERS.len() - 1)];
        let loader = Line::from(vec![
            Span::styled("‹ ", self.theme.dim()),
            Span::raw(loader),
            Span::styled(" ›", self.theme.dim()),
        ]);
        let mut lines = vec![
            field(
                0,
                "Name",
                text(0, &form.name),
                form.name.is_empty(),
                "required",
            ),
            field(
                1,
                "Minecraft",
                text(1, &form.version),
                form.version.is_empty(),
                "required, e.g. 1.21.1",
            ),
            field(2, "Loader", loader, false, ""),
            field(
                3,
                "Loader version",
                text(3, &form.loader_version),
                form.loader_version.is_empty(),
                "latest",
            ),
        ];
        if inner.height > 5 {
            lines.insert(0, Line::default());
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn project(&self, frame: &mut Frame, area: Rect, view: &ProjectView) {
        if let Some(at) = view.picture
            && let Some((source, caption)) = view.gallery.get(at)
        {
            let title = format!(
                "{} · picture {}/{}",
                view.page.title,
                at + 1,
                view.gallery.len()
            );
            let inner = self.panel(frame, area, &title);
            let [picture, line] = split_top(inner, inner.height.saturating_sub(1));
            if !self.images.draw(frame, picture, source) {
                if self.images.failed(source, picture) {
                    let hint = "The terminal, NO_COLOR or --no-images rule it out, or it is broken";
                    self.empty(
                        frame,
                        picture,
                        "This picture cannot be shown",
                        hint,
                        Tone::Quiet,
                    );
                } else {
                    let text = format!("{} loading…", self.spinner());
                    self.empty(frame, picture, &text, "", Tone::Info);
                }
            }
            let caption = cut(caption, usize::from(line.width));
            let caption = Paragraph::new(caption).style(self.theme.dim()).centered();
            frame.render_widget(caption, line);
            return;
        }
        let side = area.width >= 90;
        let text = if side {
            Rect {
                width: area.width * 65 / 100,
                ..area
            }
        } else {
            area
        };
        let inner = self.panel(frame, text, &view.page.title);
        if side {
            self.text(frame, inner, &view.page);
            let right = Rect {
                x: text.right(),
                width: area.width - text.width,
                ..area
            };
            let inner = self.panel(frame, right, "Project");
            let mut facts = view.facts.clone();
            if !view.gallery.is_empty() {
                facts.push(("Pictures", format!("{}, g shows them", view.gallery.len())));
            }
            let body = self.facts(&facts, usize::from(inner.width.saturating_sub(2)));
            let icon = view.hit.icon.as_ref();
            self.details(frame, inner, icon, &view.hit.title, Vec::new(), body);
        } else {
            // The facts scroll away with the text
            let mut page = view.page.clone();
            let facts = view
                .facts
                .iter()
                .map(|(name, value)| format!("{name}: {value}"));
            page.lines
                .splice(1..1, std::iter::once(String::new()).chain(facts));
            self.text(frame, inner, &page);
        }
    }

    fn form(&self, frame: &mut Frame, area: Rect, form: &Form, kind: &str) {
        let title = format!("{kind} · rml {}", form.spec.title());
        let inner = self.panel(frame, area, &title);
        let room = usize::from(inner.width.saturating_sub(2));
        // The command line and what clap says about it
        let mut foot: Vec<Line> = Vec::new();
        if let Some(error) = &form.error {
            let lines = wrap(error, room).into_iter().take(3);
            foot.extend(lines.map(|l| Line::styled(l, self.theme.tone(Tone::Bad))));
        }
        if form.exposes() {
            let text = "This secret becomes an argument: other programs of this computer see it";
            foot.push(Line::styled(cut(text, room), self.theme.tone(Tone::Warn)));
        }
        let preview = wrap(&form.preview(), room.saturating_sub(2));
        let longest = if inner.height > 14 { 4 } else { 1 };
        for (i, line) in preview.into_iter().take(longest).enumerate() {
            let mark = if i == 0 { "$ " } else { "  " };
            foot.push(Line::from(vec![
                Span::styled(mark, self.theme.strong(Tone::Accent)),
                Span::raw(line),
            ]));
        }
        let mut help: Vec<Line> = Vec::new();
        if let Some(field) = form.spec.fields.get(form.at) {
            help.extend(self.field_help(form, field, room));
            help.truncate(if inner.height > 14 { 4 } else { 1 });
        } else {
            help.push(Line::styled(
                "This command takes no arguments",
                self.theme.dim(),
            ));
        }
        let foot_rows = u16::try_from(foot.len()).unwrap_or(1);
        let help_rows = if inner.height > 14 { 4 } else { 1 };
        let fields_rows = inner.height.saturating_sub(foot_rows + help_rows + 2);
        let [fields, rest] = split_top(inner, fields_rows.max(1));
        self.fields(frame, fields, form);
        let [rule, rest] = split_top(rest, 1);
        let line = "─".repeat(usize::from(rule.width));
        frame.render_widget(
            Paragraph::new(line.clone()).style(self.theme.border()),
            rule,
        );
        let pad = |r: Rect| Rect {
            x: r.x + 1,
            width: r.width.saturating_sub(2),
            ..r
        };
        let [help_at, rest] = split_top(rest, help_rows);
        frame.render_widget(Paragraph::new(help), pad(help_at));
        let [rule, rest] = split_top(rest, 1);
        frame.render_widget(Paragraph::new(line).style(self.theme.border()), rule);
        frame.render_widget(Paragraph::new(foot), pad(rest));
    }

    fn field_help(&self, form: &Form, field: &Field, room: usize) -> Vec<Line<'static>> {
        let mut text = field.help.replace('\n', " ");
        match &form.values[form.at] {
            Value::Choice(Some(i)) => {
                if let Kind::Choice(values) = &field.kind
                    && let Some((name, help)) = values.get(*i)
                    && !help.is_empty()
                {
                    text = format!("{text} — {name}: {help}");
                }
            }
            Value::Text(_) if field.kind == Kind::Many => {
                text.push_str(". Several: with spaces between; 'quote' one that has spaces");
            }
            _ => {}
        }
        let mut lines: Vec<Line> = wrap(&text, room).into_iter().map(Line::raw).collect();
        let others: Vec<&str> = form
            .spec
            .fields
            .iter()
            .filter(|f| field.conflicts.contains(&f.id))
            .map(|f| f.label.as_str())
            .collect();
        if !others.is_empty() {
            let text = format!("Not together with {}", others.join(", "));
            lines.push(Line::styled(cut(&text, room), self.theme.dim()));
        }
        lines
    }

    fn fields(&self, frame: &mut Frame, area: Rect, form: &Form) {
        let fits = usize::from(area.height);
        let len = form.values.len();
        let top = form
            .at
            .saturating_sub(fits / 2)
            .min(len.saturating_sub(fits));
        let labels = form.spec.fields.iter().map(|f| width(&f.label));
        let label = labels.max().unwrap_or(0).min(usize::from(area.width) / 2);
        let room = usize::from(area.width).saturating_sub(label + 6);
        for (row, at) in (top..len).take(fits).enumerate() {
            let field = &form.spec.fields[at];
            let active = at == form.at;
            let line = Rect {
                y: area.y + u16::try_from(row).unwrap_or(0),
                height: 1,
                ..area
            };
            if active {
                frame.buffer_mut().set_style(line, self.theme.cursor());
            }
            let mut spans = vec![
                Span::styled(
                    if active { "▌" } else { " " },
                    self.theme.strong(Tone::Accent),
                ),
                Span::styled(
                    if field.required { "*" } else { " " },
                    self.theme.strong(Tone::Warn),
                ),
                Span::styled(
                    format!("{}  ", column(&field.label, label)),
                    if active || form.is_set(at) {
                        Style::new().add_modifier(Modifier::BOLD)
                    } else {
                        self.theme.dim()
                    },
                ),
            ];
            spans.extend(self.field_value(field, &form.values[at], active, room));
            frame.render_widget(Paragraph::new(Line::from(spans)), line);
        }
        self.scrollbar(frame, area, top, fits, len);
    }

    fn field_value(
        &self,
        field: &Field,
        value: &Value,
        active: bool,
        room: usize,
    ) -> Vec<Span<'static>> {
        let on = self.theme.tone(Tone::Accent);
        let default = if field.default.is_empty() {
            if field.required { "required" } else { "–" }.to_string()
        } else {
            field.default.clone()
        };
        let default = Span::styled(cut(&default, room), self.theme.dim());
        match value {
            Value::Flag(true) => vec![Span::styled("● on", on)],
            Value::Flag(false) => vec![Span::styled("○ off", self.theme.dim())],
            Value::Choice(chosen) => {
                let Kind::Choice(values) = &field.kind else {
                    return Vec::new();
                };
                let shown = match chosen.and_then(|i| values.get(i)) {
                    Some((name, _)) => Span::styled(cut(name, room), on),
                    None => default,
                };
                if active {
                    let arrow = |text| Span::styled(text, self.theme.dim());
                    vec![arrow("‹ "), shown, arrow(" ›")]
                } else {
                    vec![shown]
                }
            }
            Value::Optional(on_, input) if input.is_empty() && !active => {
                if *on_ {
                    vec![Span::styled("● on", on)]
                } else {
                    vec![default]
                }
            }
            Value::Optional(set, input) => {
                let mut spans = Vec::new();
                if input.is_empty() {
                    let text = if *set {
                        "● on, or a value: "
                    } else {
                        "○ off, or a value: "
                    };
                    spans.push(Span::styled(text, self.theme.dim()));
                }
                let used: usize = spans.iter().map(Span::width).sum();
                let space = room.saturating_sub(used);
                spans.extend(self.secret_or_text(field, input.parts(), active, space));
                spans
            }
            Value::Text(input) if input.is_empty() && !active => vec![default],
            Value::Text(input) => self.secret_or_text(field, input.parts(), active, room),
        }
    }

    fn secret_or_text(
        &self,
        field: &Field,
        (before, after): (&str, &str),
        active: bool,
        room: usize,
    ) -> Vec<Span<'static>> {
        if !field.secret {
            return self.input_text((before, after), active, room).spans;
        }
        let dots = |text: &str| "•".repeat(text.chars().count());
        let hidden = (dots(before), dots(after));
        self.input_text((&hidden.0, &hidden.1), active, room).spans
    }

    fn console(&self, frame: &mut Frame, area: Rect) {
        let console = &self.app.console;
        let state = match &console.outcome {
            None if console.stopping => Span::styled(" stopping… ", self.theme.tone(Tone::Warn)),
            None => Span::styled(
                format!(" {} running ", self.spinner()),
                self.theme.tone(Tone::Info),
            ),
            Some(Ok(_)) => Span::styled(" ✓ done ", self.theme.strong(Tone::Accent)),
            Some(Err(_)) => Span::styled(" ✗ failed ", self.theme.strong(Tone::Bad)),
        };
        let room = usize::from(area.width).saturating_sub(state.width() + 6);
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled("$ ", self.theme.strong(Tone::Accent)),
            Span::raw(cut(&console.title, room)),
            Span::raw(" "),
        ]);
        let block = self.block(title).title(Line::from(state).right_aligned());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if console.lines.is_empty() {
            let text = match &console.outcome {
                None => "waiting for output…",
                Some(Ok(_)) => "It printed nothing.",
                Some(Err(e)) => e,
            };
            self.empty(frame, inner, text, "", Tone::Quiet);
            return;
        }
        let fits = usize::from(inner.height);
        let last = console.lines.len().saturating_sub(fits);
        let mut page = Page::new("", Vec::new());
        page.scroll = if console.follow {
            last
        } else {
            console.top.min(last)
        };
        // Only what is seen is wrapped, from the end when following it
        let room = usize::from(inner.width.saturating_sub(2));
        let mut lines: Vec<Line> = console
            .lines
            .iter()
            .skip(page.scroll)
            .take(fits)
            .flat_map(|line| self.output(line, room))
            .collect();
        if console.follow && lines.len() > fits {
            lines.drain(..lines.len() - fits);
        }
        let text = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        frame.render_widget(Paragraph::new(lines), text);
        self.scrollbar(frame, inner, page.scroll, fits, console.lines.len());
    }

    /// A line of a program: columns are kept, so it is cut only at the edge.
    fn output(&self, line: &str, room: usize) -> Vec<Line<'static>> {
        let lower = line.trim_start().to_lowercase();
        let style = if lower.starts_with("!err")
            || lower.starts_with("error")
            || lower.starts_with("failed")
        {
            self.theme.tone(Tone::Bad)
        } else if lower.starts_with("warn") {
            self.theme.tone(Tone::Warn)
        } else if lower.starts_with("ok") || lower.starts_with("done") {
            self.theme.tone(Tone::Accent)
        } else {
            Style::new()
        };
        let mut lines = Vec::new();
        let mut row = String::new();
        let mut used = 0;
        for c in line.chars() {
            let wide = width(c.encode_utf8(&mut [0; 4]));
            if used + wide > room.max(1) && used > 0 {
                lines.push(Line::styled(std::mem::take(&mut row), style));
                used = 0;
                // A very long line is not worth a whole screen of work
                if lines.len() > 200 {
                    break;
                }
            }
            row.push(c);
            used += wide;
        }
        lines.push(Line::styled(row, style));
        lines
    }
}
