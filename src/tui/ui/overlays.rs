//! What is shown over a screen.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use rmlib::core::icons;

use super::super::app::{DependencyRow, List, Overlay, Page, ProjectView, Prompt, ReleaseRow, Row};
use super::super::form::{Field, Form, Kind, Value, secret_from};
use super::super::images::Source;
use super::super::text::{Output, clean};
use super::Ui;
use super::theme::{Colors, Tone};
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
                    #[cfg(feature = "server")]
                    Prompt::Player(server, action) => (
                        format!("{server}: {}", player_title(*action)),
                        match action {
                            rmlib::extra::server::PlayerAction::BanIp => "An address, or a player",
                            _ => "Name of the player",
                        },
                    ),
                    #[cfg(feature = "server")]
                    Prompt::Server(name, row) => (
                        format!("{} of {name}", row.label),
                        if row.secret {
                            "Hidden. Empty keeps the stored value; needs a restart"
                        } else if row.option.is_some() {
                            "Empty puts the default back; a running server needs a restart"
                        } else {
                            "A running server needs a restart"
                        },
                    ),
                    Prompt::Setting(key) => (
                        format!("Change {key}"),
                        "The new directory; files are not moved",
                    ),
                };
                let inner = self.dialog(frame, area, 66, 6, &title);
                #[cfg(feature = "server")]
                let secret = matches!(kind, Prompt::Server(_, row) if row.secret);
                #[cfg(not(feature = "server"))]
                let secret = false;
                let room = usize::from(inner.width);
                let line = if secret {
                    let (before, after) = input.parts();
                    let dots = |text: &str| "•".repeat(text.chars().count());
                    self.input_text((&dots(before), &dots(after)), true, room)
                } else {
                    self.input(input, true, room)
                };
                let note = cut(note, usize::from(inner.width));
                let lines = vec![Line::styled(note, self.theme.dim()), Line::default(), line];
                frame.render_widget(Paragraph::new(lines), inner);
            }
            Overlay::Snapshots { instance, list } => {
                let title = format!("Snapshots of {instance}");
                self.choose(frame, area, &title, list, |row| row.label.clone());
            }
            Overlay::Dependencies {
                title,
                list,
                marked,
            } => {
                let inner = self.panel(frame, area, &format!("Dependencies of {title}"));
                let inner = self.filter(frame, inner, list);
                if self.nothing(frame, inner, list, "Nothing here", "") {
                    return;
                }
                let card = |row| {
                    let row: &DependencyRow = row;
                    let mut right = Vec::new();
                    if row.installed {
                        right.push(self.theme.badge("installed", Tone::Quiet));
                    }
                    if marked.contains(&row.hit.id) {
                        right.push(self.theme.badge("chosen", Tone::Accent));
                    }
                    Card {
                        icon: row.hit.icon.as_ref(),
                        title: row.hit.title.clone(),
                        right,
                        sub: row.hit.description.clone(),
                        off: row.installed,
                        ..Card::default()
                    }
                };
                self.cards_in_sections(frame, inner, list, card, |row| match row.kind.as_str() {
                    "required" => "Required, installed along with it",
                    "optional" => "Optional",
                    "incompatible" => "Does not work with",
                    _ => "Included",
                });
            }
            Overlay::Releases { hit, list } => {
                let title = format!("Versions of {}", hit.title);
                self.releases(frame, area, &title, list);
            }
            Overlay::Backups { world, list, .. } => {
                let title = format!("Backups of {world}");
                self.choose(frame, area, &title, list, |row| row.label.clone());
            }
            Overlay::Menu { title, list } => {
                self.choose(frame, area, title, list, |item| item.label.clone());
            }
            Overlay::ThemePicker { list, .. } => {
                self.choose(frame, area, "Launcher themes · preview", list, |item| {
                    item.label.clone()
                });
            }
            Overlay::BackgroundPicker(list) => {
                self.choose(frame, area, "Background effect", list, |effect| {
                    effect.name().into()
                });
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
            #[cfg(feature = "discord")]
            Overlay::Discord(view) => self.discord(frame, area, view),
            Overlay::Console => self.console(frame, area),
            Overlay::Terminal => self.terminal(frame, area),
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

    fn releases(&self, frame: &mut Frame, area: Rect, title: &str, list: &List<ReleaseRow>) {
        let filter = u16::from(list.editing || !list.query.is_empty());
        let high = u16::try_from(list.total()).unwrap_or(u16::MAX);
        let high = high.saturating_add(2 + filter).min(24);
        let inner = self.dialog(frame, area, 84, high, title);
        let inner = self.filter(frame, inner, list);
        if self.nothing(frame, inner, list, "Nothing here", "") {
            return;
        }
        self.cards_one(frame, inner, list, |row| Card {
            title: row.number.clone(),
            note: format!("{} · {} · {}", row.date, row.games, row.loaders),
            right: vec![self.theme.badge(
                &row.channel,
                match row.channel.as_str() {
                    "release" => Tone::Accent,
                    "beta" => Tone::Info,
                    _ => Tone::Warn,
                },
            )],
            ..Card::default()
        });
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
        let mut title = match form.spec.title().as_str() {
            "instance create" => "New instance".to_string(),
            command => format!("{kind} · rml {command}"),
        };
        // Says that there is more than fits
        let count = form.spec.fields.len();
        if count > 1 {
            title = format!("{title} · argument {}/{count}", form.at + 1);
        }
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
        // Beside the arguments, or below them where that is too narrow
        let beside = inner.width >= 70;
        let mut help: Vec<Line> = Vec::new();
        let help_room = if beside {
            usize::from(inner.width * 2 / 5).saturating_sub(2)
        } else {
            room
        };
        if let Some(field) = form.spec.fields.get(form.at) {
            help.extend(self.field_help(form, field, help_room));
            if !beside {
                help.truncate(if inner.height > 14 { 3 } else { 1 });
            }
        } else {
            help.push(Line::styled(
                "This command takes no arguments",
                self.theme.dim(),
            ));
        }
        let foot_rows = u16::try_from(foot.len()).unwrap_or(1);
        let help_rows = match (beside, inner.height) {
            (true, _) => 0,
            (false, 15..) => 7,
            (false, _) => 1,
        };
        let rules = if beside { 1 } else { 2 };
        let fields_rows = inner.height.saturating_sub(foot_rows + help_rows + rules);
        let [mut fields, rest] = split_top(inner, fields_rows.max(1));
        if beside {
            let side = Rect {
                x: fields.right() - inner.width * 2 / 5,
                width: inner.width * 2 / 5,
                ..fields
            };
            fields.width -= side.width;
            let block = Block::new()
                .borders(Borders::LEFT)
                .border_style(self.theme.border());
            let at = block.inner(side);
            frame.render_widget(block, side);
            self.suggestions(frame, at, form, std::mem::take(&mut help));
        }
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
        let mut rest = rest;
        let mut rule = rule;
        if !beside {
            let [help_at, below] = split_top(rest, help_rows);
            self.suggestions(frame, help_at, form, help);
            [rule, rest] = split_top(below, 1);
        }
        frame.render_widget(Paragraph::new(line).style(self.theme.border()), rule);
        frame.render_widget(Paragraph::new(foot), pad(rest));
    }

    /// What the active argument is, and what it can be.
    fn suggestions(&self, frame: &mut Frame, area: Rect, form: &Form, help: Vec<Line>) {
        let area = Rect {
            x: area.x + 1,
            width: area.width.saturating_sub(2),
            ..area
        };
        let mut lines = help;
        let mut area = area;
        let field = form.spec.fields.get(form.at);
        if field.is_some_and(|f| f.id == "icon") {
            if form.nothing_to_suggest() {
                let text = "No icons yet: `rml init` installs the standard ones";
                let text = wrap(text, usize::from(area.width));
                lines.truncate(usize::from(area.height).saturating_sub(text.len()));
                let tone = self.theme.tone(Tone::Warn);
                lines.extend(text.into_iter().map(|l| Line::styled(l, tone)));
            }
            area.height -= self.icon_preview(frame, area, form, lines.len());
        }
        let (found, chosen) = form.suggestions();
        let height = usize::from(area.height);
        if found.is_empty() {
            if form.suggest.waiting && lines.len() + 1 < height {
                let text = format!("{} looking for suggestions", self.spinner());
                lines.push(Line::styled(text, self.theme.dim()));
            }
        } else if lines.len() + 1 < height {
            if lines.len() + 4 < height {
                lines.push(Line::default());
            }
            let fits = height - lines.len();
            let room = usize::from(area.width).saturating_sub(2);
            let top = chosen
                .unwrap_or(0)
                .saturating_sub(fits / 2)
                .min(found.len().saturating_sub(fits));
            let widest = found.iter().skip(top).take(fits).map(|c| width(&c.value));
            let wide = widest.max().unwrap_or(0).min(room);
            for (at, candidate) in found.iter().enumerate().skip(top).take(fits) {
                let (mark, style) = if Some(at) == chosen {
                    ("› ", self.theme.strong(Tone::Accent))
                } else {
                    ("  ", Style::new())
                };
                let mut spans = vec![
                    Span::styled(mark, style),
                    Span::styled(column(&candidate.value, wide), style),
                ];
                let left = room.saturating_sub(wide + 2);
                if left > 3 && !candidate.help.is_empty() {
                    let help = cut(&candidate.help, left);
                    spans.push(Span::styled(format!("  {help}"), self.theme.dim()));
                }
                lines.push(Line::from(spans));
            }
        }
        frame.render_widget(Paragraph::new(lines), area);
    }

    /// The icon named in the field, at the bottom of the pane if the list keeps
    /// enough rows; how many rows it takes.
    fn icon_preview(&self, frame: &mut Frame, area: Rect, form: &Form, above: usize) -> u16 {
        /// Rows of the picture with the gap, and the least left for the list.
        const TAKEN: u16 = 7;
        const LIST: usize = 5;
        let name = form.value("icon").unwrap_or_default();
        let room = usize::from(area.height) >= above + usize::from(TAKEN) + LIST;
        if !room || area.width < 12 || !icons::is_icon_name(&name) {
            return 0;
        }
        let picture = Rect {
            y: area.bottom() - (TAKEN - 1),
            width: 12,
            height: TAKEN - 1,
            ..area
        };
        let source = Source::File(icons::icons_dir().join(format!("{name}.png")));
        let shown =
            self.images.draw(frame, picture, &source) || !self.images.failed(&source, picture);
        if shown { TAKEN } else { 0 }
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
        // From where on it is not shown
        let from = if field.secret {
            Some(0)
        } else if field.id == "set" {
            secret_from(&format!("{before}{after}"))
        } else {
            None
        };
        let Some(from) = from else {
            return self.input_text((before, after), active, room).spans;
        };
        let dots = |text: &str, at: usize| -> String {
            let hide = |(i, c)| if at + i < from { c } else { '•' };
            text.chars().enumerate().map(hide).collect()
        };
        let hidden = (dots(before, 0), dots(after, before.chars().count()));
        self.input_text((&hidden.0, &hidden.1), active, room).spans
    }

    /// Without borders at the sides, so that a long address can be copied.
    fn terminal(&self, frame: &mut Frame, area: Rect) {
        let Some(terminal) = &self.app.terminal else {
            return;
        };
        let screen = terminal.parser.screen();
        let mut state = match &terminal.outcome {
            None => Span::styled(
                format!(" {} running ", self.spinner()),
                self.theme.tone(Tone::Info),
            ),
            Some(Ok(text)) => Span::styled(format!(" ✓ {text} "), self.theme.strong(Tone::Accent)),
            Some(Err(_)) => Span::styled(" ✗ failed ", self.theme.strong(Tone::Bad)),
        };
        if screen.scrollback() > 0 {
            state = Span::styled(
                format!(" {} rows back ", screen.scrollback()),
                self.theme.tone(Tone::Warn),
            );
        }
        let room = usize::from(area.width).saturating_sub(state.width() + 6);
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled("$ ", self.theme.strong(Tone::Accent)),
            Span::raw(cut(&terminal.title, room)),
            Span::raw(" "),
        ]);
        let block = Block::new()
            .borders(Borders::TOP)
            .border_style(self.theme.border())
            .title(title)
            .title(Line::from(state).right_aligned());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let (rows, columns) = screen.size();
        let cursor = (terminal.running() && !screen.hide_cursor() && screen.scrollback() == 0)
            .then(|| screen.cursor_position());
        for row in 0..rows.get().min(inner.height) {
            let mut spans: Vec<Span> = Vec::new();
            for column in 0..columns.get().min(inner.width) {
                let Some(cell) = screen.cell(row, column) else {
                    break;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut style = self.cell_style(cell);
                if cursor == Some((row, column)) {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                let text = match cell.contents() {
                    "" => " ",
                    text => text,
                };
                match spans.last_mut() {
                    Some(last) if last.style == style => last.content.to_mut().push_str(text),
                    _ => spans.push(Span::styled(text.to_string(), style)),
                }
            }
            if terminal.mask {
                let text: String = spans.iter().map(|s| s.content.as_ref()).collect();
                let text = text.trim_end();
                let safe = clean(text);
                if safe != text {
                    spans = vec![Span::raw(safe)];
                }
            }
            let at = Rect {
                y: inner.y + row,
                height: 1,
                ..inner
            };
            frame.render_widget(Paragraph::new(Line::from(spans)), at);
        }
    }

    fn cell_style(&self, cell: &vt100::Cell) -> Style {
        let color = |color| match color {
            vt100::Color::Default => None,
            vt100::Color::Idx(index) => Some(Color::Indexed(index)),
            vt100::Color::Rgb(r, g, b) => Some(Color::Rgb(r, g, b)),
        };
        let mut style = Style::new();
        if self.theme.colors != Colors::None {
            style.fg = color(cell.fgcolor());
            style.bg = color(cell.bgcolor());
        }
        for (on, modifier) in [
            (cell.bold(), Modifier::BOLD),
            (cell.dim(), Modifier::DIM),
            (cell.italic(), Modifier::ITALIC),
            (cell.underline(), Modifier::UNDERLINED),
            (cell.inverse(), Modifier::REVERSED),
        ] {
            if on {
                style = style.add_modifier(modifier);
            }
        }
        style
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
    fn output(&self, output: &Output, room: usize) -> Vec<Line<'static>> {
        let line = output.text.as_str();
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
        let own = self.theme.colors != Colors::None && !output.styles.is_empty();
        let mut styles = output.styles.iter().peekable();
        let mut style = if own { Style::new() } else { style };
        let mut lines = Vec::new();
        let mut row: Vec<Span> = Vec::new();
        let mut used = 0;
        for (at, c) in line.char_indices() {
            while let Some((_, next)) = styles.next_if(|s| own && s.0 <= at) {
                style = *next;
            }
            let mut text = [0; 4];
            let text = c.encode_utf8(&mut text);
            let wide = width(text);
            if used + wide > room.max(1) && used > 0 {
                lines.push(Line::from(std::mem::take(&mut row)));
                used = 0;
                // A very long line is not worth a whole screen of work
                if lines.len() > 200 {
                    break;
                }
            }
            match row.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push(c),
                _ => row.push(Span::styled(text.to_string(), style)),
            }
            used += wide;
        }
        lines.push(Line::from(row));
        lines
    }
}

#[cfg(feature = "server")]
fn player_title(action: rmlib::extra::server::PlayerAction) -> &'static str {
    use rmlib::extra::server::PlayerAction as Action;
    match action {
        Action::Kick => "kick",
        Action::Ban => "ban",
        Action::BanIp => "ban an address",
        Action::Op => "new operator",
        _ => "add to the whitelist",
    }
}
