//! What stands in the place of content, and what tells how something goes.

use iced::widget::{column, container, progress_bar, row, space};
use iced::{Center, Color, Fill};

use super::button::icon_button;
use super::{Element, border, icon, rounded, shadow};
use crate::gui::icons::Icon;
use crate::gui::images::Picture;
use crate::gui::strings;
use crate::gui::theme::{self, Ui, XL};

/// A page or list with nothing in it: why, and what to do about it.
pub fn empty<'a, M: 'a>(
    ui: &Ui,
    picture: &Picture,
    title: &'a str,
    text: &'a str,
    buttons: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let picture = super::picture(picture, 96.0);
    notice(ui, picture, title.into(), text.into(), buttons)
}

/// Something could not be shown: what is wrong, and what helps.
pub fn failed<'a, M: 'a>(
    ui: &Ui,
    title: &'a str,
    text: &'a str,
    buttons: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mark = icon(Icon::Error, 40.0, ui.c.error.text).into();
    notice(ui, mark, title.into(), text.into(), buttons)
}

pub fn notice<'a, M: 'a>(
    ui: &Ui,
    mark: Element<'a, M>,
    title: String,
    text: String,
    buttons: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let text = container(ui.muted(text).align_x(Center)).max_width(480);
    let buttons = (!buttons.is_empty()).then(|| {
        let row = row(buttons).spacing(8).wrap().align_x(Center);
        container(row).padding(iced::Padding::ZERO.top(12))
    });
    container(
        column![
            mark,
            space().height(2),
            ui.heading(title, XL).align_x(Center),
            text,
            buttons
        ]
        .spacing(8)
        .align_x(Center),
    )
    .center_x(Fill)
    .padding([48, 16])
    .into()
}

fn bone<'a, M: 'a>(ui: &Ui, width: impl Into<iced::Length>, height: f32) -> Element<'a, M> {
    let (color, radius) = (ui.c.hover, ui.size.radius_small());
    container(space().width(width).height(height))
        .style(move |_| container::Style {
            background: Some(color.into()),
            border: rounded(radius),
            ..container::Style::default()
        })
        .into()
}

/// Tiles that are still being loaded, in so many columns.
pub fn loading_tiles<'a, M: 'a>(ui: &Ui, columns: usize, count: usize) -> Element<'a, M> {
    let tile = || {
        let (raised, radius) = (ui.c.raised, ui.size.radius_large());
        let lines =
            column![bone(ui, 140, 14.0), bone(ui, 90, 12.0), bone(ui, 110, 12.0)].spacing(8);
        container(row![bone(ui, 64, 64.0), lines].spacing(12).align_y(Center))
            .width(Fill)
            .padding([14, 12])
            .style(move |_| container::Style {
                background: Some(raised.into()),
                border: rounded(radius),
                ..container::Style::default()
            })
            .into()
    };
    super::tiles::tiles(ui, columns, (0..count).map(|_| tile()))
}

/// The bar of something under way: a share from 0 to 1, or nothing if unknown.
pub fn progress<'a, M: 'a>(ui: &Ui, share: Option<f32>, height: f32) -> Element<'a, M> {
    let (line, control) = (ui.c.line, ui.c.control);
    // What moves without telling how far is a fainter bar all the way
    let color = match share {
        Some(_) => control,
        None => control.scale_alpha(0.45),
    };
    progress_bar(0.0..=1.0, share.unwrap_or(1.0))
        .girth(height)
        .style(move |_| progress_bar::Style {
            background: line.into(),
            bar: color.into(),
            border: rounded(2.0),
        })
        .into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Kind {
    Info,
    Success,
    Warning,
    Error,
}

impl Kind {
    pub fn icon(self) -> Icon {
        match self {
            Self::Info => Icon::Info,
            Self::Success => Icon::Success,
            Self::Warning => Icon::Warning,
            Self::Error => Icon::Error,
        }
    }

    pub fn tone(self, ui: &Ui) -> theme::Tone {
        match self {
            Self::Info => ui.c.info,
            Self::Success => ui.c.success,
            Self::Warning => ui.c.warning,
            Self::Error => ui.c.error,
        }
    }
}

/// A remark at the top of what it is about.
pub fn banner<'a, M: 'a>(
    ui: &Ui,
    kind: Kind,
    title: impl iced::widget::text::IntoFragment<'a>,
    text: &'a str,
    button: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let tone = kind.tone(ui);
    let radius = ui.size.radius;
    let words = column![
        ui.text(title).font(ui.fonts.bold),
        (!text.is_empty()).then(|| ui.muted(text))
    ]
    .width(Fill);
    container(row![icon(kind.icon(), 18.0, tone.text), words, button].spacing(12))
        .width(Fill)
        .padding([12, 16])
        .style(move |_| container::Style {
            background: Some(tone.soft.into()),
            border: rounded(radius),
            ..container::Style::default()
        })
        .into()
}

/// A short message in the corner. It goes away by itself.
#[derive(Clone, Debug)]
pub struct Toast {
    pub kind: Kind,
    pub text: String,
}

impl Toast {
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    pub fn view<'a, M: Clone + 'a>(&'a self, ui: &'a Ui, close: M) -> Element<'a, M> {
        let (background, line, radius) = (ui.c.overlay, ui.c.line_strong, ui.size.radius);
        let shadow = shadow(ui, 8.0);
        let content = row![
            icon(self.kind.icon(), 18.0, self.kind.tone(ui).text),
            container(ui.strong(self.text.as_str())).width(Fill),
            icon_button(ui, Icon::Close, strings::dismiss(), true, close)
        ]
        .spacing(12)
        .align_y(Center);
        container(content)
            .width(352.0_f32.min(ui.window.width - 32.0))
            .padding(iced::Padding::new(8.0).left(12.0))
            .style(move |_| container::Style {
                background: Some(background.into()),
                border: border(line, radius),
                shadow,
                ..container::Style::default()
            })
            .into()
    }
}

/// The mark of a state, with its word next to it.
pub fn state<'a, M: 'a>(ui: &Ui, color: Color, word: &'a str) -> Element<'a, M> {
    let mark = container(space().width(8).height(8)).style(move |_| container::background(color));
    row![mark, ui.small(word)].spacing(7).align_y(Center).into()
}
