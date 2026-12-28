//! Drawing. Reads the state and never changes it.

mod background;
#[cfg(feature = "discord")]
mod discord;
#[cfg(feature = "server")]
mod hosting;
mod keys;
mod overlays;
mod screens;
mod theme;
mod widgets;

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use rmlib::core::config::path_overrides;

use super::app::{App, Overlay, Screen, TargetKind};
use super::images::Images;
use widgets::{cut, split_top, width};

pub use background::background_visible;
pub use keys::help;
pub use theme::{Colors, Theme, Tone, theme_count, theme_name};
#[cfg(test)]
pub use widgets::{cut as cut_text, wrap as wrap_text};

/// Below this nothing but a notice is drawn.
pub const MIN_SIZE: (u16, u16) = (30, 8);

/// What the drawing looks at.
pub struct Ui<'a> {
    pub app: &'a App,
    pub theme: Theme,
    pub images: &'a Images,
}

pub fn draw(frame: &mut Frame, app: &App, theme: Theme, images: &Images) {
    let theme = theme.with_theme(app.theme_index);
    let area = frame.area();
    if area.width < MIN_SIZE.0 || area.height < MIN_SIZE.1 {
        let text = format!(
            "Terminal too small: {}x{} needed. q quits.",
            MIN_SIZE.0, MIN_SIZE.1
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    }
    // Pictures would shine through what is shown over them
    let covered = !matches!(app.overlay, Overlay::None);
    let nothing = Images::none();
    let ui = Ui {
        app,
        theme,
        images: if covered { &nothing } else { images },
    };
    let chrome = app.chrome();
    let [tabs, rest] = split_top(area, 1);
    let [target, rest] = split_top(rest, chrome - 3);
    let [body, below] = split_top(rest, rest.height.saturating_sub(2));
    let [status, hints] = split_top(below, 1);
    ui.top(frame, tabs);
    if target.height > 0 {
        ui.target(frame, target);
    }
    // What covers everything needs nothing behind it
    #[cfg(feature = "discord")]
    let discord = matches!(app.overlay, Overlay::Discord(_));
    #[cfg(not(feature = "discord"))]
    let discord = false;
    let full = matches!(
        app.overlay,
        Overlay::Help(_)
            | Overlay::Project(_)
            | Overlay::Form(_)
            | Overlay::Filters(_)
            | Overlay::Console
            | Overlay::Terminal
    );
    if !full && !discord {
        match app.screen {
            Screen::Library => ui.library(frame, body),
            Screen::Content => ui.content(frame, body),
            Screen::Modrinth => ui.modrinth(frame, body),
            Screen::Versions => ui.versions(frame, body),
            Screen::Accounts => ui.accounts(frame, body),
            Screen::Logs => ui.logs(frame, body),
            Screen::Settings => ui.settings(frame, body),
            Screen::Commands => ui.commands(frame, body),
            #[cfg(feature = "server")]
            Screen::Hosting => ui.hosting(frame, body),
        }
    }
    let ui = Ui { app, theme, images };
    ui.overlay(frame, body);
    ui.status(frame, status);
    ui.hints(frame, hints);
    background::draw(frame, area, app, theme);
}

impl Ui<'_> {
    fn top(&self, frame: &mut Frame, area: Rect) {
        let room = usize::from(area.width);
        // Shorter names where the full ones do not fit
        let title = |screen: Screen, short: bool| match screen {
            Screen::Commands if short => "CLI",
            #[cfg(feature = "server")]
            Screen::Hosting if short => "Host",
            #[cfg(feature = "server")]
            Screen::Versions if short => "Vers",
            #[cfg(feature = "server")]
            Screen::Accounts if short => "Users",
            #[cfg(feature = "server")]
            Screen::Settings if short => "Setup",
            screen => screen.title(),
        };
        let long = |short: bool| -> usize {
            let one = |&s: &Screen| title(s, short).len() + 3;
            Screen::ALL.iter().map(one).sum::<usize>() + 1
        };
        let brand = " ▞ rml ";
        let with_brand = long(false) + 7 + width(brand) < room;
        let short = !with_brand && long(false) > room;
        let all = long(short) <= room;
        let air = if long(short) + 7 <= room { " " } else { "" };
        let mut spans = Vec::new();
        if with_brand {
            spans.push(Span::styled(brand, self.theme.brand()));
            spans.push(Span::raw(" "));
        }
        for (i, &screen) in Screen::ALL.iter().enumerate() {
            let active = screen == self.app.screen;
            let number = i + 1;
            if active {
                let text = format!(" {number} {} ", title(screen, short));
                spans.push(Span::styled(text, self.theme.active()));
                continue;
            }
            spans.push(Span::styled(format!(" {number}"), self.theme.tab()));
            spans.push(if all {
                Span::styled(
                    format!(" {}{air}", title(screen, short)),
                    self.theme.role("tabs"),
                )
            } else {
                Span::raw("")
            });
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    /// What the screens work on, and what is special about this session.
    fn target(&self, frame: &mut Frame, area: Rect) {
        let mut right = Vec::new();
        #[cfg(feature = "server")]
        if self.app.screen != Screen::Hosting {
            let badge = match &self.app.running_servers()[..] {
                [] => None,
                [name] => Some(format!("server {}", cut(name, 16))),
                names => Some(format!("{} servers", names.len())),
            };
            right.extend(badge.map(|text| self.theme.badge(&text, Tone::Accent)));
        }
        if self.app.offline {
            right.push(self.theme.badge("offline", Tone::Warn));
        }
        if let Some(dir) = path_overrides().instances {
            let dir = super::tasks::short(&dir);
            let dir = cut(&super::text::sanitize(&dir), usize::from(area.width / 3));
            right.push(self.theme.badge(&dir, Tone::Special));
        }
        let taken: usize = right.iter().map(|s| s.width() + 1).sum();
        let room = usize::from(area.width).saturating_sub(taken + 4);
        let line = match self.app.target() {
            Some(target) => {
                let (mark, tone) = target_mark(target.kind);
                let name = cut(&target.name, room);
                let mut spans = vec![
                    Span::styled(format!(" {mark} "), self.theme.tone(tone)),
                    Span::styled(name.clone(), self.theme.strong(tone)),
                ];
                let mut about = Vec::new();
                if target.kind != TargetKind::Version {
                    about.extend(target.version.clone());
                }
                about.extend(target.loader.map(str::to_string));
                let about = cut(
                    &format!("  {}", about.join(" · ")),
                    room.saturating_sub(width(&name)),
                );
                spans.push(Span::styled(about, self.theme.dim()));
                Line::from(spans)
            }
            None => Line::styled("   nothing selected", self.theme.dim()),
        };
        frame.render_widget(Paragraph::new(line), area);
        let mut spans = Vec::new();
        for badge in right {
            spans.push(badge);
            spans.push(Span::raw(" "));
        }
        let right = Paragraph::new(Line::from(spans)).alignment(Alignment::Right);
        frame.render_widget(right, area);
    }

    fn status(&self, frame: &mut Frame, area: Rect) {
        let app = self.app;
        let (mark, mark_style, text_style) = if app.busy() {
            let style = self
                .theme
                .role("info")
                .add_modifier(ratatui::style::Modifier::BOLD);
            (self.spinner(), style, self.theme.role("info"))
        } else if app.status.error {
            let style = self
                .theme
                .role("error")
                .add_modifier(ratatui::style::Modifier::BOLD);
            ("✗", style, self.theme.role("error"))
        } else if app.status.text.is_empty() {
            (" ", self.theme.dim(), self.theme.dim())
        } else {
            let style = self
                .theme
                .role("success")
                .add_modifier(ratatui::style::Modifier::BOLD);
            ("✓", style, self.theme.role("success"))
        };
        let room = usize::from(area.width).saturating_sub(3);
        let line = Line::from(vec![
            Span::styled(format!(" {mark} "), mark_style),
            Span::styled(cut(&app.status.text, room), text_style),
        ]);
        frame.render_widget(Paragraph::new(line), area);
    }

    fn hints(&self, frame: &mut Frame, area: Rect) {
        let mut spans = vec![Span::raw(" ")];
        let mut used = 1;
        for (key, what) in keys::hints(self.app) {
            let wide = width(key) + 1 + width(what) + 3;
            // Whole ones only
            if used + wide > usize::from(area.width) + 2 {
                continue;
            }
            used += wide;
            spans.push(Span::styled(*key, self.theme.hint()));
            spans.push(Span::styled(
                format!(" {what}   "),
                self.theme.role("hints"),
            ));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }
}

/// How the kinds of targets look.
fn target_mark(kind: TargetKind) -> (&'static str, Tone) {
    match kind {
        TargetKind::Instance => ("◆", Tone::Accent),
        TargetKind::Version => ("●", Tone::Info),
        TargetKind::Directory => ("■", Tone::Warn),
    }
}
