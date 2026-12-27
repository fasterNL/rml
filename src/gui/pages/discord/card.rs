//! The card as others see it in Discord, made of examples.

use iced::widget::{column, container, row, stack, svg};
use iced::{Center, Fill};

use super::Message;
use crate::gui::icons::{self, Icon};
use crate::gui::strings::discord as words;
use crate::gui::theme::Ui;
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::section;
use crate::gui::widgets::{Element, forms, rounded, slot};
use crate::shared::discord::{Card, Facts, Form, Shown, card_of};
use crate::shared::text::sanitize;

const LARGE: f32 = 72.0;
const SMALL: f32 = 28.0;

pub fn view<'a>(ui: &Ui, form: &Form, reasons: &[String]) -> Element<'a, Message> {
    let card = card_of(form.draft.settings(), form.state(), &Facts::example());
    let notes = notes(form, reasons);
    let notes = (!notes.is_empty()).then(|| {
        let note = |note| ui.small(note).color(ui.c.warning.text).into();
        column(notes.into_iter().map(note)).spacing(4)
    });
    let content = column![
        notes,
        forms::card(ui, drawn(ui, &card)),
        ui.small(words::example()).color(ui.c.text_quiet)
    ]
    .spacing(8);
    section(ui, words::card(), None, None, content)
}

/// Why others do not see it.
fn notes(form: &Form, reasons: &[String]) -> Vec<String> {
    let settings = form.draft.settings();
    let state = form.state();
    if !settings.enabled {
        return vec![words::all_off().into()];
    }
    if settings.is_off(state) {
        return vec![match settings.shown_as(state) {
            Some(shown) => words::off_instead(shown),
            None => words::off_nothing().into(),
        }];
    }
    let reasons = reasons.iter();
    reasons.map(|reason| words::not_shown(reason)).collect()
}

fn drawn<'a>(ui: &Ui, card: &Card) -> Element<'a, Message> {
    let line = |text: &str| clamp(ui, sanitize(text), 2).size(ui.sm());
    let lines = card.lines.iter().flatten().map(|text| line(text).into());
    let words = column![
        clamp(ui, "rml", 1).font(ui.fonts.bold),
        column(lines),
        card.time.then(|| line("12:34").color(ui.c.success.text)),
    ]
    .width(Fill);
    let picture = pictures(ui, card);
    let (ground, radius) = (ui.c.hover, ui.size.radius);
    let buttons = card.buttons.iter().map(|(text, _)| {
        // Only looks like a button
        let text = clamp(ui, sanitize(text), 1)
            .size(ui.sm())
            .font(ui.fonts.medium)
            .shrink();
        container(text)
            .center_x(Fill)
            .center_y(ui.size.control_small)
            .padding([0, 8])
            .style(move |_| container::Style {
                background: Some(ground.into()),
                border: rounded(radius),
                ..container::Style::default()
            })
            .into()
    });
    column![
        ui.small(words::playing()).font(ui.fonts.medium),
        row![picture, words].spacing(12).align_y(Center),
        column(buttons).spacing(8)
    ]
    .spacing(12)
    .into()
}

/// The small one lies over a corner of the large one, or stands in its place.
fn pictures<'a>(ui: &Ui, card: &Card) -> Option<Element<'a, Message>> {
    let small = card.small.as_ref().map(|shown| picture(ui, shown, SMALL));
    let Some(large) = &card.large else {
        return card.small.as_ref().map(|shown| picture(ui, shown, LARGE));
    };
    let large =
        container(picture(ui, large, LARGE)).padding(iced::Padding::ZERO.right(6).bottom(6));
    let small = small.map(|small| container(small).align_right(Fill).align_bottom(Fill));
    Some(stack![large, small].into())
}

fn picture<'a>(ui: &Ui, shown: &Shown, size: f32) -> Element<'a, Message> {
    let shape = match shown.name.as_str() {
        "minecraft" => {
            let block = crate::gui::images::block("grass");
            return slot(ui, size, crate::gui::widgets::picture(block, size));
        }
        "launcher" => {
            let logo = svg(icons::logo()).width(size * 0.7).height(size * 0.7);
            return slot(ui, size, logo);
        }
        "server" => Icon::Server,
        "player" => Icon::User,
        "cover" => Icon::Pack,
        "loader" => Icon::Loader,
        _ => Icon::Image,
    };
    forms::mark_slot(ui, size, shape)
}
