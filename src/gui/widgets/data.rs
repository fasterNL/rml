//! Lists, tiles, tables and what stands in them.

use iced::widget::{column, container, row, space};
use iced::{Center, Fill};

use super::{Element, icon, rounded, rule};
use crate::gui::icons::Icon;
use crate::gui::theme::{self, LG, TIGHT, Ui, XS};

/// A word about the state of something, on a ground of its colour.
pub fn badge<'a, M: 'a>(
    ui: &Ui,
    tone: Option<theme::Tone>,
    shape: Option<Icon>,
    word: &'a str,
) -> Element<'a, M> {
    let (ink, ground) = match tone {
        Some(tone) => (tone.text, tone.soft),
        None => (ui.c.text_muted, ui.c.hover),
    };
    let radius = ui.size.radius_small();
    let word = ui
        .sized(word, XS)
        .font(ui.fonts.medium)
        .line_height(TIGHT)
        .wrapping(iced::widget::text::Wrapping::None)
        .color(ink);
    let content = row![shape.map(|s| icon(s, 13.0, ink)), word]
        .spacing(5)
        .align_y(Center);
    container(content)
        .center_y(22)
        .padding([0, 7])
        .style(move |_| container::Style {
            background: Some(ground.into()),
            border: rounded(radius),
            ..container::Style::default()
        })
        .into()
}

/// A part of a page: its name, how many things there are, and something at the end.
pub fn section<'a, M: 'a>(
    ui: &Ui,
    title: &'a str,
    count: Option<usize>,
    end: Option<Element<'a, M>>,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let count = count.map(|n| ui.sized(n.to_string(), XS).color(ui.c.text_quiet));
    let head = row![
        ui.heading(title, LG).color(ui.c.title),
        count,
        space().width(Fill),
        end
    ]
    .spacing(12)
    .height(28)
    .align_y(Center);
    column![head, content.into()].spacing(8).into()
}

/// How many columns of at least `least` pixels a page has room for.
pub fn columns(ui: &Ui, least: f32) -> usize {
    let gap = ui.size.gap;
    (((ui.page_width() + gap) / (least + gap)).floor() as usize).max(1)
}

/// Rows with lines between them.
pub fn list<'a, M: 'a>(ui: &Ui, rows: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    let mut content = Vec::new();
    for row in rows {
        if !content.is_empty() {
            content.push(rule(ui));
        }
        content.push(row);
    }
    column(content).into()
}

/// Names and values below each other.
pub fn properties<'a, M: 'a>(
    ui: &Ui,
    rows: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Element<'a, M> {
    let rows = rows.into_iter().map(|(name, value)| {
        let name = container(ui.text(name).color(ui.c.text_quiet)).width(112);
        let value = ui
            .text(value)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
        row![name, container(value).width(Fill)].spacing(16).into()
    });
    column(rows).spacing(7).into()
}
