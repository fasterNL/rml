//! Menus, to be shown with [`popup`](super::popup).

use std::borrow::Cow;

use iced::widget::{button, column, container, row};
use iced::{Center, Fill};

use super::{Element, border, icon, rounded, rule, shadow};
use crate::gui::icons::Icon;
use crate::gui::theme::Ui;

pub enum Item<'a, M> {
    Do(Icon, &'a str, M),
    /// Deletes something: in the colour of errors.
    Danger(Icon, &'a str, M),
    Line,
    /// What cannot be done now, and why.
    Off(Icon, &'a str, &'a str),
    /// [`Do`](Self::Do) with words that were made for it.
    Say(Icon, String, M),
}

pub fn menu<'a, M: Clone + 'a>(
    ui: &'a Ui,
    items: impl IntoIterator<Item = Item<'a, M>>,
) -> Element<'a, M> {
    let (hover, radius) = (ui.c.hover, ui.size.radius_small());
    let entry = |shape, label: Cow<'a, str>, press, ink: iced::Color, mark| {
        let content = row![icon(shape, 16.0, mark), ui.text(label).color(ink)]
            .spacing(12)
            .align_y(Center);
        button(container(content).center_y(Fill))
            .width(Fill)
            .height(32)
            .padding([0, 12])
            .on_press(press)
            .style(move |_, status| button::Style {
                background: match status {
                    button::Status::Hovered | button::Status::Pressed => Some(hover.into()),
                    _ => None,
                },
                border: rounded(radius),
                ..button::Style::default()
            })
            .into()
    };
    let items = items.into_iter().map(|item| match item {
        Item::Do(shape, label, press) => {
            entry(shape, label.into(), press, ui.c.text, ui.c.text_muted)
        }
        Item::Say(shape, label, press) => {
            entry(shape, label.into(), press, ui.c.text, ui.c.text_muted)
        }
        Item::Danger(shape, label, press) => {
            entry(shape, label.into(), press, ui.c.error.text, ui.c.error.text)
        }
        Item::Line => container(rule(ui)).padding([4, 0]).into(),
        Item::Off(shape, label, why) => {
            let words = column![
                ui.text(label).color(ui.c.text_quiet),
                ui.small(why).color(ui.c.text_quiet)
            ];
            let content = row![icon(shape, 16.0, ui.c.text_quiet), words]
                .spacing(12)
                .align_y(Center);
            container(content).width(Fill).padding([4, 12]).into()
        }
    });
    panel(
        ui,
        232.0,
        448.0,
        super::dialog::scroll(ui, column(items)).into(),
    )
}

/// The surface of a menu, with room for this much.
pub fn panel<'a, M: 'a>(
    ui: &Ui,
    width: f32,
    height: f32,
    content: Element<'a, M>,
) -> Element<'a, M> {
    let (background, line, radius) = (ui.c.overlay, ui.c.line, ui.size.radius);
    let shadow = shadow(ui, 8.0);
    container(content)
        .width(width)
        .max_height(height)
        .padding(4)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: border(line, radius),
            shadow,
            ..container::Style::default()
        })
        .into()
}
