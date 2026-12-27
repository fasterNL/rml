//! The components of the design. Each is a function or a small builder that takes
//! the [`Ui`](super::theme::Ui) and gives an element; none knows a page.

pub mod button;
pub mod clamp;
pub mod console;
pub mod data;
pub mod dialog;
pub mod effects;
pub mod feedback;
pub mod forms;
pub mod icon_grid;
pub mod input;
pub mod menu;
pub mod path;
pub mod popup;
pub mod tiles;

use iced::widget::{Svg, container, image, svg, tooltip};
use iced::{Background, Border, Color, Length, Radians, gradient};

use super::icons::Icon;
use super::theme::Ui;

pub type Element<'a, M> = iced::Element<'a, M>;

/// An icon of this size in one colour.
pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a> {
    svg(icon.handle())
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}

/// A border of one pixel.
pub fn border(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

pub fn rounded(radius: f32) -> Border {
    Border {
        radius: radius.into(),
        ..Border::default()
    }
}

/// `fill` with a lower edge in another colour, `edge` pixels high, for something
/// of this height: what gives buttons the look of blocks.
pub fn edged(fill: Color, color: Color, edge: f32, height: f32) -> Background {
    let at = (1.0 - edge / height).clamp(0.0, 0.999);
    gradient::Linear::new(Radians(std::f32::consts::PI))
        .add_stop(0.0, fill)
        .add_stop(at, fill)
        .add_stop(at + 0.001, color)
        .add_stop(1.0, color)
        .into()
}

/// The shadow under menus, dialogs and toasts.
pub fn shadow(ui: &Ui, depth: f32) -> iced::Shadow {
    iced::Shadow {
        color: if ui.dark {
            Color::from_rgba(0.0, 0.0, 0.0, 0.45)
        } else {
            Color::from_rgba8(30, 36, 54, 0.18)
        },
        offset: iced::Vector::new(0.0, depth),
        blur_radius: depth * 3.0,
    }
}

/// A line between things, from left to right.
pub fn rule<'a, M: 'a>(ui: &Ui) -> Element<'a, M> {
    let color = ui.c.line;
    container(iced::widget::space().width(Length::Fill).height(1))
        .style(move |_| container::background(color))
        .into()
}

/// A hint shown after the pointer rests on `content`.
pub fn tip<'a, M: 'a>(
    ui: &Ui,
    content: impl Into<Element<'a, M>>,
    label: impl iced::widget::text::IntoFragment<'a>,
    side: tooltip::Position,
) -> Element<'a, M> {
    let (background, line, radius) = (ui.c.overlay, ui.c.line, ui.size.radius_small());
    let shadow = shadow(ui, 8.0);
    let hint = container(ui.sized(label.into_fragment(), ui.sm()))
        .padding([5, 9])
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: border(line, radius),
            shadow,
            ..container::Style::default()
        });
    tooltip(content, hint, side)
        .gap(6)
        .delay(std::time::Duration::from_millis(400))
        .into()
}

/// A cell of an inventory that holds the picture of something.
pub fn slot<'a, M: 'a>(ui: &Ui, size: f32, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let (background, line) = (ui.c.sunken, ui.c.line);
    let radius = ui.size.radius_small().min(6.0);
    container(content)
        .center(size)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border {
                color: line,
                width: 2.0,
                radius: radius.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// A picture for a [`slot`] of this size. Small ones are pixel art and stay sharp.
pub fn picture<'a, M: 'a>(picture: &super::images::Picture, slot: f32) -> Element<'a, M> {
    let side = (slot * 2.0 / 3.0).round();
    image(picture.handle.clone())
        .width(side)
        .height(side)
        .filter_method(if picture.pixels {
            image::FilterMethod::Nearest
        } else {
            image::FilterMethod::Linear
        })
        .into()
}
