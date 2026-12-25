//! Buttons, and everything else that is pressed.

use iced::widget::{button, container, row, text};
use iced::{Border, Center, Color, Fill, Length, Shadow};

use super::{Element, edged, icon, rounded};
use crate::gui::icons::Icon;
use crate::gui::theme::{TIGHT, Ui};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Normal,
    Primary,
    Danger,
    Ghost,
}

/// A button with a word, and perhaps an icon.
#[must_use]
pub struct Button<'a, M> {
    ui: &'a Ui,
    label: text::Fragment<'a>,
    icon: Option<Icon>,
    kind: Kind,
    small: bool,
    press: Option<M>,
}

pub fn text_button<'a, M>(ui: &'a Ui, label: impl text::IntoFragment<'a>) -> Button<'a, M> {
    Button {
        ui,
        label: label.into_fragment(),
        icon: None,
        kind: Kind::Normal,
        small: false,
        press: None,
    }
}
impl<M> Button<'_, M> {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The main thing to do on the page. Only one.
    pub fn primary(mut self) -> Self {
        self.kind = Kind::Primary;
        self
    }

    /// Destroys something or ends it.
    pub fn danger(mut self) -> Self {
        self.kind = Kind::Danger;
        self
    }

    pub fn ghost(mut self) -> Self {
        self.kind = Kind::Ghost;
        self
    }

    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Without it the button is disabled.
    pub fn on_press(mut self, message: M) -> Self {
        self.press = Some(message);
        self
    }

    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.press = message;
        self
    }
}

/// The look of a filled button of this height.
fn filled(ui: &Ui, danger: bool, height: f32) -> impl Fn(button::Status) -> button::Style + use<> {
    let c = &ui.c;
    let (fill, hover, edge, ink) = if danger {
        (c.danger, c.danger_hover, c.danger_edge, c.on_danger)
    } else {
        (c.accent, c.accent_hover, c.accent_edge, c.on_accent)
    };
    let radius = ui.size.radius;
    move |status| {
        let active = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let fill = if active { hover } else { fill };
        // Pressed in, the edge is gone
        let edge_height = if status == button::Status::Pressed {
            1.0
        } else {
            3.0
        };
        button::Style {
            background: Some(edged(fill, edge, edge_height, height)),
            text_color: ink,
            border: rounded(radius),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Nothing until the pointer is over it.
fn quiet(ui: &Ui, radius: f32) -> impl Fn(button::Status) -> button::Style + use<> {
    let (hover, text, muted, off) = (ui.c.hover, ui.c.text, ui.c.text_muted, ui.c.text_quiet);
    move |status| {
        let active = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: active.then(|| hover.into()),
            text_color: match status {
                button::Status::Disabled => off,
                _ if active => text,
                _ => muted,
            },
            border: rounded(radius),
            ..button::Style::default()
        }
    }
}

impl<'a, M: Clone + 'a> From<Button<'a, M>> for Element<'a, M> {
    fn from(b: Button<'a, M>) -> Self {
        let ui = b.ui;
        let height = if b.small {
            ui.size.control_small
        } else {
            ui.size.control
        };
        let disabled = b.press.is_none();
        let bold = matches!(b.kind, Kind::Primary | Kind::Danger);
        let ink = match b.kind {
            _ if disabled => ui.c.text_quiet,
            Kind::Normal => ui.c.text,
            Kind::Primary => ui.c.on_accent,
            Kind::Danger => ui.c.on_danger,
            Kind::Ghost => ui.c.text_muted,
        };
        // The colour is that of the button, which changes under the pointer
        let label = text(b.label)
            .size(if b.small { ui.sm() } else { ui.md() })
            .font(if bold { ui.fonts.bold } else { ui.fonts.medium })
            .line_height(TIGHT)
            .wrapping(text::Wrapping::None);
        let content = row![b.icon.map(|i| icon(i, 16.0, ink)), label]
            .spacing(8)
            .align_y(Center);
        let padding = if b.small { 10.0 } else { ui.size.control_x };
        let button = button(container(content).center_y(Fill))
            .height(height)
            .padding([0.0, padding])
            .on_press_maybe(b.press);
        let radius = ui.size.radius;
        let (raised, hover, line, text) = (ui.c.raised, ui.c.hover, ui.c.line, ui.c.text);
        match b.kind {
            _ if disabled => button.style(move |_, _| button::Style {
                background: Some(raised.scale_alpha(0.75).into()),
                text_color: ink,
                border: super::border(line, radius),
                ..button::Style::default()
            }),
            Kind::Ghost => {
                let style = quiet(ui, radius);
                button.style(move |_, status| style(status))
            }
            Kind::Normal => button.style(move |_, status| {
                let active = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let fill = if active { hover } else { raised };
                button::Style {
                    background: Some(edged(fill, line, 2.0, height)),
                    text_color: text,
                    border: super::border(line, radius),
                    ..button::Style::default()
                }
            }),
            Kind::Primary | Kind::Danger => {
                let style = filled(ui, b.kind == Kind::Danger, height);
                button.style(move |_, status| style(status))
            }
        }
        .into()
    }
}

/// A button with only an icon; `label` is its hint.
pub fn icon_button<'a, M: Clone + 'a>(
    ui: &'a Ui,
    shape: Icon,
    label: &'a str,
    small: bool,
    press: M,
) -> Element<'a, M> {
    let side = if small {
        ui.size.control_small
    } else {
        ui.size.control
    };
    let style = quiet(ui, ui.size.radius);
    let content = container(icon(shape, 18.0, ui.c.text_muted)).center(Fill);
    let button = button(content)
        .width(side)
        .height(side)
        .padding(0)
        .on_press(press)
        .style(move |_, status| style(status));
    super::tip(ui, button, label, iced::widget::tooltip::Position::Top)
}

/// The square button that starts a game, or ends the one that runs.
pub fn play_button<'a, M: Clone + 'a>(
    ui: &'a Ui,
    running: bool,
    label: &'a str,
    press: M,
) -> Element<'a, M> {
    let side = ui.size.control;
    let (shape, ink) = if running {
        (Icon::Stop, ui.c.on_danger)
    } else {
        (Icon::Play, ui.c.on_accent)
    };
    let style = filled(ui, running, side);
    let button = button(container(icon(shape, 14.0, ink)).center(Fill))
        .width(side)
        .height(side)
        .padding(0)
        .on_press(press)
        .style(move |_, status| style(status));
    super::tip(ui, button, label, iced::widget::tooltip::Position::Top)
}

/// Words that lead somewhere.
pub fn link<'a, M: Clone + 'a>(
    ui: &Ui,
    label: impl text::IntoFragment<'a>,
    size: f32,
    color: Color,
    press: M,
) -> Element<'a, M> {
    let over = ui.c.text;
    let label = text(label)
        .size(size)
        .font(ui.fonts.normal)
        .line_height(TIGHT);
    button(label)
        .padding(0)
        .on_press(press)
        .style(move |_, status| button::Style {
            text_color: match status {
                button::Status::Hovered | button::Status::Pressed => over,
                _ => color,
            },
            ..button::Style::default()
        })
        .into()
}

/// Something large that can be pressed, such as a tile or a row.
pub fn surface<'a, M: Clone + 'a>(
    ui: &Ui,
    content: impl Into<Element<'a, M>>,
    background: Option<Color>,
    radius: f32,
    press: Option<M>,
) -> iced::widget::Button<'a, M> {
    let (hover, text) = (ui.c.hover, ui.c.text);
    let style = move |_: &iced::Theme, status| {
        let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if over { Some(hover) } else { background }.map(Into::into),
            text_color: text,
            border: Border {
                radius: radius.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    };
    button(content)
        .padding(0)
        .width(Length::Fill)
        .on_press_maybe(press)
        .style(style)
}
