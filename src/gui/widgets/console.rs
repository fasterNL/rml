//! The output of a program. Only the lines that can be seen are drawn, so it may
//! be long.

use std::collections::VecDeque;

use iced::widget::{Id, column, container, scrollable, space, text};
use iced::{Fill, Task};

use super::clamp::width_of;
use super::dialog::scroll;
use super::{Element, border};
use crate::gui::theme::Ui;

/// Lines kept; the oldest go first.
const KEPT: usize = 5000;
/// Lines drawn above and below what can be seen.
const SPARE: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Normal,
    Warning,
    Error,
}

#[derive(Debug)]
pub struct Line {
    pub text: String,
    pub level: Level,
    /// Characters, each as wide as any other.
    width: usize,
}

/// Lines that are safe to show: the caller cleans them.
#[derive(Debug, Default)]
pub struct Log {
    lines: VecDeque<Line>,
}

impl Log {
    pub fn extend(&mut self, lines: impl IntoIterator<Item = String>) {
        for text in lines {
            let level = match self.lines.back() {
                // The trace of an error belongs to it
                Some(last) if trace(&text) => last.level,
                _ => level(&text),
            };
            let width = text.chars().count();
            self.lines.push_back(Line { text, level, width });
        }
        let extra = self.lines.len().saturating_sub(KEPT);
        self.lines.drain(..extra);
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }
}

fn trace(line: &str) -> bool {
    line.starts_with("    at ") || line.starts_with("Caused by:")
}

/// The level as Minecraft and rml write it: `[12:00:00] [main/WARN]: …`, `error: …`.
fn level(line: &str) -> Level {
    let head: String = line.chars().take(80).collect();
    let has = |words: &[&str]| words.iter().any(|word| head.contains(word));
    if has(&["/ERROR]", "/FATAL]", "[ERROR]", "Exception"]) || head.starts_with("error:") {
        Level::Error
    } else if has(&["/WARN]", "[WARN]"]) || head.starts_with("warn") {
        Level::Warning
    } else {
        Level::Normal
    }
}

/// Where a console is scrolled to.
#[derive(Clone, Copy, Debug)]
pub struct Position {
    top: f32,
    height: f32,
    /// At the end, where new lines appear.
    pub follows: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            top: 0.0,
            height: 0.0,
            follows: true,
        }
    }
}

impl From<scrollable::Viewport> for Position {
    fn from(view: scrollable::Viewport) -> Self {
        let (top, height) = (view.absolute_offset().y, view.bounds().height);
        Self {
            top,
            height,
            follows: view.content_bounds().height - top - height < 24.0,
        }
    }
}

/// Goes to the last line.
pub fn to_end<M: Send + 'static>(id: &'static str) -> Task<M> {
    iced::widget::operation::snap_to(Id::new(id), scrollable::RelativeOffset::END)
}

/// The lines of `log` that `shown` lets through. It is `width` pixels wide.
pub fn console<'a, M: 'a>(
    ui: &Ui,
    id: &'static str,
    log: &'a Log,
    shown: impl Fn(&Line) -> bool,
    position: Position,
    width: f32,
    on_scroll: impl Fn(Position) -> M + 'a,
) -> Element<'a, M> {
    let size = ui.sm();
    let height = (size * 1.55).round();
    let letter = width_of("0000000000", size, ui.fonts.mono) / 10.0;
    let columns = (((width - 48.0) / letter).floor() as usize).max(20);
    let rows = |line: &Line| line.width.div_ceil(columns).max(1);

    let lines: Vec<&Line> = log.lines().filter(|line| shown(line)).collect();
    let total: usize = lines.iter().map(|line| rows(line)).sum();
    // Before the first scrolling the height is not known: as high as the window
    let seen = position.height.max(ui.window.height);
    let visible = (seen / height).ceil() as usize + 2 * SPARE;
    let first = if position.follows {
        total.saturating_sub(visible)
    } else {
        ((position.top / height) as usize).saturating_sub(SPARE)
    };
    let (mut above, mut drawn, mut content) = (0, 0, Vec::new());
    for line in lines {
        let count = rows(line);
        if above + count <= first && drawn == 0 {
            above += count;
            continue;
        }
        if drawn >= visible {
            break;
        }
        drawn += count;
        let color = match line.level {
            Level::Normal => ui.c.text_muted,
            Level::Warning => ui.c.warning.text,
            Level::Error => ui.c.error.text,
        };
        content.push(
            text(broken(&line.text, columns))
                .size(size)
                .font(ui.fonts.mono)
                .line_height(text::LineHeight::Absolute(height.into()))
                .wrapping(text::Wrapping::None)
                .color(color)
                .into(),
        );
    }
    let rest = |rows: usize| space().height(rows as f32 * height);
    let content = column![
        rest(above),
        column(content),
        rest(total.saturating_sub(above + drawn))
    ];
    let (sunken, line, radius) = (ui.c.sunken, ui.c.line, ui.size.radius);
    container(
        scroll(ui, container(content).width(Fill).padding([12, 16]))
            .id(Id::new(id))
            .width(Fill)
            .height(Fill)
            .on_scroll(move |view| on_scroll(view.into())),
    )
    .height(Fill)
    .padding(1)
    .style(move |_| container::Style {
        background: Some(sunken.into()),
        border: border(line, radius),
        ..container::Style::default()
    })
    .into()
}

/// `line` with a break after every so many characters.
fn broken(line: &str, columns: usize) -> std::borrow::Cow<'_, str> {
    if line.len() <= columns {
        return line.into();
    }
    let mut out = String::with_capacity(line.len() + line.len() / columns);
    for (i, c) in line.chars().enumerate() {
        if i > 0 && i % columns == 0 {
            out.push('\n');
        }
        out.push(c);
    }
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_have_their_level_and_the_oldest_go() {
        let mut log = Log::default();
        log.extend(
            [
                "[10:00:00] [main/INFO]: Loading",
                "[10:00:00] [main/WARN]: Slow",
                "error: no such instance",
                "    at net.minecraft.Main(Main.java:1)",
                "done",
            ]
            .map(str::to_string),
        );
        let levels: Vec<Level> = log.lines().map(|l| l.level).collect();
        use Level::*;
        assert_eq!(levels, [Normal, Warning, Error, Error, Normal]);
        log.extend((0..KEPT).map(|n| n.to_string()));
        assert_eq!(log.lines().count(), KEPT);
        assert_eq!(log.lines().next().unwrap().text, "0");
    }

    #[test]
    fn long_lines_are_broken_between_characters() {
        assert_eq!(broken("Привет", 4), "Прив\nет");
        assert_eq!(broken("abcd", 4), "abcd");
    }
}
