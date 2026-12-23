//! Drawing. Reads the state and never changes it.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List as ListWidget, ListItem, ListState, Paragraph, Wrap};

use super::app::{App, CreateForm, LOADERS, List, ModRow, Overlay, Page, Prompt, Screen};

/// Below this nothing but a notice is drawn.
pub const MIN_SIZE: (u16, u16) = (30, 8);

/// Keys and what they do, by section; also the help overlay.
const KEYS: &[(&str, &[(&str, &str)])] = &[
    (
        "Everywhere",
        &[
            ("1-4, Tab", "switch screen"),
            ("j/k, arrows", "move"),
            ("PgUp/PgDn", "move a page"),
            ("g/G", "first, last"),
            ("Esc", "close, cancel, back"),
            ("?", "this help"),
            ("Ctrl+L", "redraw"),
            ("q, Ctrl+C", "quit"),
        ],
    ),
    (
        "Instances",
        &[
            ("p", "play"),
            ("P", "play offline"),
            ("Enter", "show its mods"),
            ("n", "new instance"),
            ("c", "copy"),
            ("d", "delete"),
            ("s", "snapshot"),
            ("r", "roll back"),
            ("R", "reload"),
        ],
    ),
    (
        "Mods",
        &[
            ("Space, Enter", "enable or disable"),
            ("d", "remove, keeping a backup"),
            ("u", "check for upgrades"),
            ("y", "apply the shown plan"),
            ("R", "reload"),
        ],
    ),
    (
        "Search",
        &[
            ("/", "edit the query"),
            ("Enter", "search; details of a result"),
            ("i", "install with dependencies"),
        ],
    ),
    (
        "Logs",
        &[
            ("f", "follow the end"),
            ("/", "search"),
            ("n/N", "next, previous match"),
            ("h/l", "scroll sideways"),
            ("s", "rml-latest.log or latest.log"),
            ("c", "crash analysis"),
            ("R", "reload"),
        ],
    ),
];

pub fn help() -> Page {
    let mut lines = Vec::new();
    for (section, keys) in KEYS {
        lines.push(format!("{section}:"));
        lines.extend(keys.iter().map(|(key, what)| format!("  {key:<14}{what}")));
    }
    Page {
        title: "Help".into(),
        lines,
        scroll: 0,
    }
}

/// Styles that keep their meaning without colour.
#[derive(Clone, Copy)]
pub struct Theme {
    pub color: bool,
}

impl Theme {
    /// Colour unless `NO_COLOR` is set to something.
    pub fn from_env() -> Self {
        Self {
            color: std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()),
        }
    }

    fn fg(self, color: Color) -> Style {
        if self.color {
            Style::new().fg(color)
        } else {
            Style::new()
        }
    }

    fn accent(self) -> Style {
        self.fg(Color::Cyan).add_modifier(Modifier::BOLD)
    }

    fn error(self) -> Style {
        self.fg(Color::Red).add_modifier(Modifier::BOLD)
    }

    fn dim(self) -> Style {
        Style::new().add_modifier(Modifier::DIM)
    }

    fn cursor(self) -> Style {
        Style::new().add_modifier(Modifier::REVERSED)
    }
}

pub fn draw(frame: &mut Frame, app: &App, theme: Theme) {
    let area = frame.area();
    if area.width < MIN_SIZE.0 || area.height < MIN_SIZE.1 {
        let text = format!(
            "Terminal too small: {}x{} needed. q quits.",
            MIN_SIZE.0, MIN_SIZE.1
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    }
    let [tabs, body, status, hints] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    draw_tabs(frame, app, theme, tabs);
    match app.screen {
        Screen::Instances => instances(frame, app, theme, body),
        Screen::Mods => mods(frame, app, theme, body),
        Screen::Search => search(frame, app, theme, body),
        Screen::Logs => logs(frame, app, theme, body),
    }
    draw_status(frame, app, theme, status);
    frame.render_widget(Paragraph::new(hint(app)).style(theme.dim()), hints);
    overlay(frame, app, theme, body);
}

fn draw_tabs(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let mut spans = Vec::new();
    for (i, screen) in Screen::ALL.into_iter().enumerate() {
        let style = if screen == app.screen {
            theme.accent().add_modifier(Modifier::REVERSED)
        } else {
            Style::new()
        };
        spans.push(Span::styled(
            format!(" {} {} ", i + 1, screen.title()),
            style,
        ));
    }
    if let Some(row) = app.selected() {
        spans.push(Span::styled(format!("  [{}]", row.name), theme.dim()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_status(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let busy = app.job.is_some() || app.fetching.is_some() || app.search.results.loading;
    let spinner = if busy {
        ["| ", "/ ", "- ", "\\ "][app.spinner % 4]
    } else {
        ""
    };
    let style = if app.status.error {
        theme.error()
    } else {
        theme.fg(Color::Green)
    };
    let prefix = if app.status.error { "error: " } else { "" };
    let text = format!("{spinner}{prefix}{}", app.status.text);
    frame.render_widget(Paragraph::new(text).style(style), area);
}

fn hint(app: &App) -> &'static str {
    match &app.overlay {
        Overlay::Confirm { .. } => "y yes  n no",
        Overlay::Create(_) => "Tab field  Left/Right loader  Enter create  Esc cancel",
        Overlay::Prompt { .. } => "Enter ok  Esc cancel",
        Overlay::Snapshots { .. } => "Enter roll back to it  Esc close",
        Overlay::Details { .. } => "i install  j/k scroll  Esc close",
        Overlay::Plan(view) if !view.empty && !view.blocked => "y apply  n cancel",
        Overlay::Plan(_) | Overlay::Help(_) => "j/k scroll  Esc close",
        Overlay::None => match app.screen {
            Screen::Instances => "p play  n new  c copy  d delete  s snapshot  r rollback  ? help",
            Screen::Mods => "Space on/off  d remove  u upgrades  R reload  ? help",
            Screen::Search if app.search.editing => "Enter search  Esc results",
            Screen::Search => "/ query  Enter details  i install  ? help",
            Screen::Logs if app.logs.editing => "Enter find  Esc cancel",
            Screen::Logs => "f follow  / find  n/N  s source  c crash  ? help",
        },
    }
}

fn block(title: impl Into<String>) -> Block<'static> {
    Block::bordered().title(format!(" {} ", title.into()))
}

/// A list with a cursor, or `empty` when there is nothing in it.
fn list<T>(
    frame: &mut Frame,
    theme: Theme,
    area: Rect,
    title: impl Into<String>,
    list: &List<T>,
    empty: &str,
    row: impl Fn(&T) -> Line<'static>,
) {
    let block = block(title);
    if list.items.is_empty() {
        let text = if list.loading { "loading..." } else { empty };
        let text = Paragraph::new(text.to_string()).wrap(Wrap { trim: true });
        frame.render_widget(text.block(block), area);
        return;
    }
    let widget = ListWidget::new(list.items.iter().map(|item| ListItem::new(row(item))))
        .block(block)
        .highlight_style(theme.cursor());
    let mut state = ListState::default().with_selected(Some(list.selected));
    frame.render_stateful_widget(widget, area, &mut state);
}

/// `text` cut or padded to `width` columns; what is cut ends with `…`.
fn column(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    let room = if Line::from(text).width() > width {
        width.saturating_sub(1)
    } else {
        width
    };
    for c in text.chars() {
        let wide = Span::raw(c.to_string()).width();
        if used + wide > room {
            break;
        }
        out.push(c);
        used += wide;
    }
    if room < width {
        out.push('…');
        used += 1;
    }
    out.extend(std::iter::repeat_n(' ', width - used));
    out
}

fn instances(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let (left, right) = if area.width >= 70 {
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(62), Constraint::Percentage(38)])
                .areas(area);
        (left, Some(right))
    } else {
        (area, None)
    };
    let inner = usize::from(left.width.saturating_sub(2));
    // Name, version, loader, then the pack in what is left
    let name = (inner * 2 / 5).clamp(8, 24);
    list(
        frame,
        theme,
        left,
        "Instances",
        &app.instances,
        "No instances yet: press n to create one.",
        |row| {
            Line::from(format!(
                "{} {} {} {}",
                column(&row.name, name),
                column(&row.version, 8),
                column(row.loader.unwrap_or("vanilla"), 8),
                row.pack
            ))
        },
    );
    if let Some(right) = right {
        let lines: Vec<Line> = app
            .selected()
            .map(|row| row.details.iter().map(|l| Line::from(l.clone())).collect())
            .unwrap_or_default();
        let details = Paragraph::new(lines)
            .block(block("Details"))
            .wrap(Wrap { trim: false });
        frame.render_widget(details, right);
    }
}

fn mods(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let inner = usize::from(area.width.saturating_sub(2));
    // The mark says whether a mod is on: the suffix would only cost room
    let shown = |m: &ModRow| m.file.trim_end_matches(".disabled").to_string();
    let longest = app
        .mods
        .items
        .iter()
        .map(|m| Line::from(shown(m)).width())
        .max()
        .unwrap_or(0);
    // Mark and version come first: the name takes what they leave
    let file = longest.min(inner.saturating_sub(17)).max(8);
    let rest = inner.saturating_sub(6 + file + 1 + 10 + 1);
    let title = match app.selected() {
        Some(row) => format!("Mods of {} ({})", row.name, app.mods.items.len()),
        None => "Mods".into(),
    };
    list(
        frame,
        theme,
        area,
        title,
        &app.mods,
        "No mods. Search (3) installs them.",
        |m| {
            let mark = if m.enabled { "[on] " } else { "[off]" };
            let line = Line::from(format!(
                "{mark} {} {} {}",
                column(&shown(m), file),
                column(&m.version, 10),
                column(&m.name, rest)
            ));
            if m.enabled {
                line
            } else {
                line.style(theme.dim())
            }
        },
    );
}

/// The end of `text` that fits, for an input line.
fn tail(text: &str, width: usize) -> String {
    let mut used = 0;
    let mut start = text.len();
    for (i, c) in text.char_indices().rev() {
        used += Span::raw(c.to_string()).width();
        if used > width {
            break;
        }
        start = i;
    }
    text[start..].to_string()
}

fn input(text: &str, active: bool, width: u16) -> Line<'static> {
    let width = usize::from(width).saturating_sub(1);
    let mut spans = vec![Span::raw(tail(text, width))];
    if active {
        spans.push(Span::styled(
            " ",
            Style::new().add_modifier(Modifier::REVERSED),
        ));
    }
    Line::from(spans)
}

fn search(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let about = if area.height >= 14 { 5 } else { 0 };
    let [query, results, description] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(about),
    ])
    .areas(area);
    let filter = match app.selected() {
        Some(row) => match row.loader {
            Some(loader) => format!("Modrinth mods for {} {loader}", row.version),
            None => format!("{} has no mod loader", row.name),
        },
        None => "no instance".into(),
    };
    let line = input(
        &app.search.query,
        app.search.editing,
        query.width.saturating_sub(2),
    );
    frame.render_widget(Paragraph::new(line).block(block(filter)), query);
    list(
        frame,
        theme,
        results,
        "Results",
        &app.search.results,
        "Type a query and press Enter.",
        |hit| {
            Line::from(format!(
                "{} {:>10}  {}",
                column(&hit.title, 28),
                hit.downloads,
                hit.author
            ))
        },
    );
    if about > 0 {
        let text = app
            .search
            .results
            .current()
            .map(|hit| hit.description.clone())
            .unwrap_or_default();
        let text = Paragraph::new(text)
            .block(block("About"))
            .wrap(Wrap { trim: true });
        frame.render_widget(text, description);
    }
}

fn logs(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    let logs = &app.logs;
    if logs.show_crash {
        page(frame, area, &logs.crash);
        return;
    }
    let mut title = logs.source.file().to_string();
    if logs.follow {
        title.push_str(" [follow]");
    }
    if logs.editing || !logs.query.is_empty() {
        title.push_str(&format!(" /{}", logs.query));
        if logs.editing {
            title.push('_');
        }
    }
    let block = block(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if logs.instance.is_none() {
        frame.render_widget(Paragraph::new("No instance selected."), inner);
        return;
    }
    let query = logs.query.to_lowercase();
    let lines: Vec<Line> = logs
        .lines
        .iter()
        .enumerate()
        .skip(logs.top)
        .take(usize::from(inner.height))
        .map(|(i, text)| {
            let shown: String = text.chars().skip(logs.left).collect();
            let style = if logs.found == Some(i) {
                theme.cursor()
            } else if !query.is_empty() && text.to_lowercase().contains(&query) {
                theme.accent()
            } else if text.contains("ERROR") || text.contains("FATAL") {
                theme.fg(Color::Red)
            } else if text.contains("WARN") {
                theme.fg(Color::Yellow)
            } else {
                Style::new()
            };
            Line::styled(shown, style)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

/// A scrollable, wrapped text in a box.
fn page(frame: &mut Frame, area: Rect, page: &Page) {
    let lines: Vec<Line> = page
        .lines
        .iter()
        .skip(page.scroll)
        .take(usize::from(area.height))
        .map(|l| Line::from(l.clone()))
        .collect();
    let text = Paragraph::new(lines)
        .block(block(page.title.clone()))
        .wrap(Wrap { trim: false });
    frame.render_widget(text, area);
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// A box large enough for the text, up to the whole area.
fn popup(frame: &mut Frame, area: Rect, text: &Page) {
    let width = area.width.min(76);
    let inner = usize::from(width.saturating_sub(2)).max(1);
    let rows: usize = text
        .lines
        .iter()
        .map(|l| Line::from(l.as_str()).width().div_ceil(inner).max(1))
        .sum();
    let height = u16::try_from(rows + 2).unwrap_or(u16::MAX);
    let area = centered(area, width, height);
    frame.render_widget(Clear, area);
    page(frame, area, text);
}

fn form(frame: &mut Frame, theme: Theme, area: Rect, form: &CreateForm) {
    let area = centered(area, 60, 7);
    let width = area.width.saturating_sub(20);
    let field = |i: usize, label: &str, value: &str, note: &str| {
        let mut line = input(value, form.field == i && i != 2, width);
        if value.is_empty() && form.field != i {
            line = Line::styled(note.to_string(), theme.dim());
        }
        let style = if form.field == i {
            theme.accent()
        } else {
            Style::new()
        };
        line.spans
            .insert(0, Span::styled(format!("{label:<16}"), style));
        line
    };
    let loader = format!("< {} >", LOADERS[form.loader.min(LOADERS.len() - 1)]);
    let lines = vec![
        field(0, "Name", &form.name, ""),
        field(1, "Minecraft", &form.version, "e.g. 1.21.1"),
        field(2, "Loader", &loader, ""),
        field(3, "Loader version", &form.loader_version, "latest"),
    ];
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(lines).block(block("New instance")), area);
}

fn overlay(frame: &mut Frame, app: &App, theme: Theme, area: Rect) {
    match &app.overlay {
        Overlay::None => {}
        // The whole body: a narrower box would leave scraps of the screen
        Overlay::Help(text) => {
            frame.render_widget(Clear, area);
            page(frame, area, text);
        }
        Overlay::Confirm { lines, .. } => popup(frame, area, lines),
        Overlay::Create(state) => form(frame, theme, area, state),
        Overlay::Prompt { kind, input: text } => {
            let title = match kind {
                Prompt::Clone(source) => format!("Name of the copy of {source}"),
                Prompt::Snapshot(name) => format!("Snapshot of {name}: message (optional)"),
            };
            let area = centered(area, 60, 3);
            let line = input(text, true, area.width.saturating_sub(2));
            frame.render_widget(Clear, area);
            frame.render_widget(Paragraph::new(line).block(block(title)), area);
        }
        Overlay::Snapshots {
            instance,
            list: rows,
        } => {
            let height = u16::try_from(rows.items.len() + 2).unwrap_or(u16::MAX);
            let area = centered(area, 76, height);
            frame.render_widget(Clear, area);
            let title = format!("Snapshots of {instance}");
            list(frame, theme, area, title, rows, "", |row| {
                Line::from(row.label.clone())
            });
        }
        Overlay::Details { page: text, .. } => {
            frame.render_widget(Clear, area);
            page(frame, area, text);
        }
        Overlay::Plan(view) => popup(frame, area, &view.page),
    }
}
