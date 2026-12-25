//! Dialogs and drawers over the window.

use iced::widget::{Scrollable, column, container, mouse_area, opaque, row, scrollable, stack};
use iced::{Center, Fill, Padding, border};

use super::button::{icon_button, text_button};
use super::input::{field, labelled};
use super::{Element, shadow};
use crate::gui::icons::Icon;
use crate::gui::strings;
use crate::gui::theme::{Ui, XL};

/// What a page shows over itself.
pub struct Dialog<'a, M> {
    pub title: String,
    pub body: Element<'a, M>,
    /// Buttons, the one that does something last.
    pub buttons: Vec<Element<'a, M>>,
    pub close: M,
    /// At the right side, as high as the window.
    pub drawer: bool,
}

impl<'a, M: Clone + 'a> Dialog<'a, M> {
    pub fn map<N: Clone + 'a>(self, f: impl Fn(M) -> N + Clone + 'a) -> Dialog<'a, N> {
        let close = f(self.close);
        let buttons = self.buttons.into_iter();
        Dialog {
            title: self.title,
            body: self.body.map(f.clone()),
            buttons: buttons.map(|b| b.map(f.clone())).collect(),
            close,
            drawer: self.drawer,
        }
    }

    /// Puts it over `below`, which cannot be reached until it is closed.
    pub fn over(self, ui: &'a Ui, below: Element<'a, M>) -> Element<'a, M> {
        let close = self.close.clone();
        let drawer = self.drawer;
        let title = container(ui.heading(self.title, XL)).width(Fill);
        let head = row![
            title,
            icon_button(ui, Icon::Close, strings::CLOSE, false, self.close)
        ]
        .spacing(12)
        .align_y(Center);
        let body = container(self.body).width(Fill).padding(Padding {
            top: 4.0,
            right: 24.0,
            bottom: 16.0,
            left: 24.0,
        });
        let foot = container(row(self.buttons).spacing(8).wrap())
            .align_right(Fill)
            .padding(Padding {
                top: 12.0,
                right: 24.0,
                bottom: 16.0,
                left: 24.0,
            });
        let body = scroll(ui, body);
        let content = column![
            container(head).padding(Padding {
                top: 16.0,
                right: 16.0,
                bottom: 8.0,
                left: 24.0,
            }),
            if drawer { body.height(Fill) } else { body },
            foot
        ];
        let (background, line) = (ui.c.overlay, ui.c.line);
        let radius = if drawer { 0.0 } else { ui.size.radius_large() };
        let shadow = shadow(ui, 24.0);
        let panel = container(content).style(move |_| container::Style {
            background: Some(background.into()),
            border: super::border(line, radius),
            shadow,
            ..container::Style::default()
        });
        let (width, height) = (ui.window.width, ui.window.height);
        let place = if drawer {
            container(opaque(
                panel.width(416.0_f32.min(width - 48.0)).height(Fill),
            ))
            .align_right(Fill)
            .height(Fill)
        } else {
            let panel = panel
                .width(480.0_f32.min(width - 32.0))
                .max_height(height - 48.0);
            container(opaque(panel)).center(Fill)
        };
        let scrim = if ui.dark {
            iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6)
        } else {
            iced::Color::from_rgba8(20, 24, 34, 0.38)
        };
        let cover = place.style(move |_| container::background(scrim));
        stack![below, opaque(mouse_area(cover).on_press(close))].into()
    }
}

/// Scrolls up and down, with the bar of the design.
pub fn scroll<'a, M: 'a>(ui: &Ui, content: impl Into<Element<'a, M>>) -> Scrollable<'a, M> {
    let bar = scrollable::Scrollbar::new().width(8).scroller_width(4);
    scrollable(content)
        .direction(scrollable::Direction::Vertical(bar))
        .style(scrollbar(ui))
}

/// The look of every scroll bar.
fn scrollbar(ui: &Ui) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style + use<> {
    let (color, over) = (ui.c.text_quiet.scale_alpha(0.45), ui.c.text_quiet);
    let radius = ui.size.radius_round();
    move |theme, status| {
        let active = match status {
            scrollable::Status::Active { .. } => false,
            scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered,
                is_horizontal_scrollbar_hovered,
                ..
            } => is_vertical_scrollbar_hovered || is_horizontal_scrollbar_hovered,
            scrollable::Status::Dragged { .. } => true,
        };
        let rail = scrollable::Rail {
            background: None,
            border: iced::Border::default(),
            scroller: scrollable::Scroller {
                background: if active { over } else { color }.into(),
                border: border::rounded(radius),
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            ..scrollable::default(theme, status)
        }
    }
}

/// A question before something is done.
#[derive(Clone, Debug)]
pub struct Confirm<M> {
    pub title: String,
    pub text: String,
    /// The word on the button.
    pub button: &'static str,
    pub danger: bool,
    /// What has to be typed first, for what cannot be undone.
    pub word: Option<String>,
    /// Sent on yes.
    pub yes: M,
}

impl<M> Confirm<M> {
    pub fn map<N>(self, f: impl Fn(M) -> N) -> Confirm<N> {
        Confirm {
            title: self.title,
            text: self.text,
            button: self.button,
            danger: self.danger,
            word: self.word,
            yes: f(self.yes),
        }
    }

    pub fn allows(&self, typed: &str) -> bool {
        self.word.as_deref().is_none_or(|word| word == typed.trim())
    }

    /// `typed` is what the user typed so far.
    pub fn dialog<'a, N: Clone + 'a>(
        &'a self,
        ui: &'a Ui,
        typed: &str,
        on_type: impl Fn(String) -> N + 'a,
        yes: N,
        no: N,
    ) -> Dialog<'a, N> {
        let ask = self.word.as_ref().map(|word| {
            let input = field(ui, CONFIRM_FIELD, "", typed, false, on_type);
            let input = if self.allows(typed) {
                input.on_submit(yes.clone())
            } else {
                input
            };
            column![
                ui.text(strings::type_to_confirm(word))
                    .font(ui.fonts.medium)
                    .size(ui.sm()),
                input
            ]
            .spacing(6)
        });
        let button = text_button(ui, self.button).on_press_maybe(self.allows(typed).then_some(yes));
        Dialog {
            title: self.title.clone(),
            body: column![ui.muted(self.text.as_str()), ask]
                .spacing(ui.size.gap)
                .into(),
            buttons: vec![
                text_button(ui, strings::CANCEL).on_press(no.clone()).into(),
                if self.danger {
                    button.danger().into()
                } else {
                    button.primary().into()
                },
            ],
            close: no,
            drawer: false,
        }
    }
}

/// The field of a [`Confirm`].
pub const CONFIRM_FIELD: &str = "confirm";

/// A dialog with a single field.
pub fn form<'a, M: Clone + 'a>(
    ui: &'a Ui,
    title: &str,
    (label, input): (&'a str, iced::widget::TextInput<'a, M>),
    help: &'a str,
    wrong: Option<&'a str>,
    (button, submit): (&'a str, M),
    close: M,
) -> Dialog<'a, M> {
    let input = input.on_submit(submit.clone());
    Dialog {
        title: title.into(),
        body: labelled(ui, label, input, Some(help), wrong),
        buttons: vec![
            text_button(ui, strings::CANCEL)
                .on_press(close.clone())
                .into(),
            text_button(ui, button).primary().on_press(submit).into(),
        ],
        close,
        drawer: false,
    }
}
