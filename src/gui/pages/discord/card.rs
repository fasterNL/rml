//! The card as others see it in a profile of Discord, made of examples.

use iced::widget::{column, container, image, row, space, stack, svg};
use iced::{Center, Color, Fill, Padding};

use super::Message;
use crate::gui::icons::{self, Icon};
use crate::gui::images;
use crate::gui::strings::discord as words;
use crate::gui::theme::{Ui, XS};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::section;
use crate::gui::widgets::{Element, icon, rounded};
use crate::shared::discord::{Card, Facts, Form, Shown, card_of};
use crate::shared::text::sanitize;

/// As wide as Discord draws it.
pub const WIDTH: f32 = 360.0;
const LARGE: f32 = 72.0;
const SMALL: f32 = 20.0;
/// Around the small picture, and how far that lies outside of the large one.
const EDGE: f32 = 3.0;
const OUT: f32 = 6.0;
const GAP: f32 = 12.0;
const RADIUS: f32 = 8.0;

/// Those of Discord, not of the theme: the card is to look as it does there.
#[derive(Clone, Copy)]
struct Colors {
    ground: Color,
    name: Color,
    text: Color,
    quiet: Color,
    time: Color,
    /// Under an icon that stands for a picture.
    tile: Color,
    button: Color,
    button_text: Color,
}

const DARK: Colors = Colors {
    ground: Color::from_rgb8(35, 36, 40),
    name: Color::from_rgb8(242, 243, 245),
    text: Color::from_rgb8(219, 222, 225),
    quiet: Color::from_rgb8(181, 186, 193),
    time: Color::from_rgb8(35, 165, 90),
    tile: Color::from_rgb8(63, 65, 71),
    button: Color::from_rgb8(78, 80, 88),
    button_text: Color::WHITE,
};

const LIGHT: Colors = Colors {
    ground: Color::from_rgb8(242, 243, 245),
    name: Color::from_rgb8(6, 6, 7),
    text: Color::from_rgb8(49, 51, 56),
    quiet: Color::from_rgb8(78, 80, 88),
    time: Color::from_rgb8(36, 128, 70),
    tile: Color::from_rgb8(212, 215, 220),
    button: Color::from_rgb8(224, 225, 229),
    button_text: Color::from_rgb8(49, 51, 56),
};

pub fn view<'a>(ui: &Ui, form: &Form, reasons: &[String]) -> Element<'a, Message> {
    let card = card_of(form.draft.settings(), form.state(), &Facts::example());
    let notes = notes(form, reasons);
    let notes = (!notes.is_empty()).then(|| {
        let note = |note| ui.small(note).color(ui.c.warning.text).into();
        column(notes.into_iter().map(note)).spacing(4)
    });
    let content = column![
        notes,
        drawn(ui, &card),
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
    let c = if ui.dark { DARK } else { LIGHT };
    let line = |text: &str| clamp(ui, sanitize(text), 1).color(c.text).tight();
    let lines = card.lines.iter().flatten().map(|text| line(text).into());
    let time = card.time.then(|| {
        let time = line("12:34").size(ui.sm()).font(ui.fonts.medium);
        row![icon(Icon::Gamepad, 16.0, c.time), time.color(c.time)]
            .spacing(4)
            .align_y(Center)
    });
    let name = line("rml").font(ui.fonts.bold).color(c.name);
    let words = column![name, column(lines).spacing(2), time].spacing(2);
    let both = card.large.is_some() && card.small.is_some();
    let what = row![pictures(c, card), words.width(Fill)]
        .spacing(if both { GAP - OUT } else { GAP })
        .align_y(Center);
    let buttons = card.buttons.iter().map(|(text, _)| {
        // Only looks like a button
        let text = line(text).font(ui.fonts.medium).color(c.button_text);
        container(text.shrink())
            .center_x(Fill)
            .center_y(32)
            .padding([0, 12])
            .style(move |_| filled(c.button, RADIUS))
            .into()
    });
    let buttons = (!card.buttons.is_empty()).then(|| column(buttons).spacing(8));
    let head = ui.sized(words::playing(), XS).font(ui.fonts.bold);
    let content = column![head.color(c.quiet), what, buttons].spacing(10);
    container(content)
        .width(Fill)
        .max_width(WIDTH)
        .padding([14, 16])
        .style(move |_| filled(c.ground, 10.0))
        .into()
}

fn filled(color: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(color.into()),
        border: rounded(radius),
        ..container::Style::default()
    }
}

/// The small one lies over a corner of the large one, or stands in its place.
fn pictures<'a>(c: Colors, card: &Card) -> Option<Element<'a, Message>> {
    let large = |shown| picture(c, shown, LARGE);
    let (Some(under), Some(over)) = (&card.large, &card.small) else {
        return card.large.as_ref().or(card.small.as_ref()).map(large);
    };
    let small = picture(c, over, SMALL);
    let small = container(small)
        .padding(EDGE)
        .style(move |_| filled(c.ground, SMALL / 2.0 + EDGE));
    let place = LARGE + OUT - SMALL - 2.0 * EDGE;
    let small = container(small).padding(Padding::ZERO.top(place).left(place));
    Some(
        stack![
            space().width(LARGE + OUT).height(LARGE + OUT),
            large(under),
            small
        ]
        .into(),
    )
}

fn picture<'a>(c: Colors, shown: &Shown, size: f32) -> Element<'a, Message> {
    let radius = if size == LARGE { RADIUS } else { size / 2.0 };
    let shape = match shown.name.as_str() {
        "minecraft" => {
            return image(images::block("grass").handle.clone())
                .width(size)
                .height(size)
                .filter_method(image::FilterMethod::Nearest)
                .border_radius(radius)
                .into();
        }
        "launcher" => None,
        "server" => Some(Icon::Server),
        "player" => Some(Icon::User),
        "cover" => Some(Icon::Pack),
        "loader" => Some(Icon::Loader),
        _ => Some(Icon::Image),
    };
    let mark = match shape {
        Some(shape) => icon(shape, (size / 2.0).max(14.0), c.text),
        None => svg(icons::logo()).width(size * 0.7).height(size * 0.7),
    };
    container(mark)
        .center(size)
        .style(move |_| filled(c.tile, radius))
        .into()
}
