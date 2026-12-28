//! Fields and choices.

use iced::widget::{
    Id, button, column, container, pick_list, row, scrollable, stack, text, text_input, toggler,
};
use iced::{Border, Center, Fill};

use super::{Element, border, edged, icon, rounded};
use crate::gui::icons::Icon;
use crate::gui::theme::{TIGHT, Ui};

fn field_style(ui: &Ui, wrong: bool) -> impl Fn(text_input::Status) -> text_input::Style + use<> {
    let c = ui.c;
    let radius = ui.size.radius;
    move |status| {
        let (color, width) = match status {
            text_input::Status::Focused { .. } => (c.focus, 2.0),
            _ if wrong => (c.error.mark, 1.0),
            text_input::Status::Hovered => (c.text_quiet, 1.0),
            text_input::Status::Active => (c.line_strong, 1.0),
            text_input::Status::Disabled => (c.line, 1.0),
        };
        text_input::Style {
            background: c.sunken.into(),
            border: Border {
                color,
                width,
                radius: radius.into(),
            },
            icon: c.text_quiet,
            placeholder: c.text_quiet,
            value: c.text,
            selection: c.accent.scale_alpha(0.5),
        }
    }
}

/// A line of text. `wrong` marks a value that is refused.
pub fn field<'a, M: Clone + 'a>(
    ui: &Ui,
    id: &'static str,
    placeholder: &str,
    value: &str,
    wrong: bool,
    on_input: impl Fn(String) -> M + 'a,
) -> text_input::TextInput<'a, M> {
    let style = field_style(ui, wrong);
    let height = ui.md() * 1.3;
    text_input(placeholder, value)
        .id(Id::new(id))
        .on_input(on_input)
        .font(ui.fonts.normal)
        .size(ui.md())
        .line_height(text::LineHeight::Absolute(height.into()))
        .padding([(ui.size.control - height) / 2.0, 12.0])
        .style(move |_, status| style(status))
}

/// A field with a name above it and help, or what is wrong, below it.
pub fn labelled<'a, M: 'a>(
    ui: &Ui,
    label: &'a str,
    field: impl Into<Element<'a, M>>,
    help: Option<&'a str>,
    wrong: Option<&'a str>,
) -> Element<'a, M> {
    let label = ui.sized(label, ui.sm()).font(ui.fonts.medium);
    column![label, field.into(), below(ui, help, wrong)]
        .spacing(6)
        .into()
}

/// [`labelled`] with room for small buttons at the end of the name.
#[cfg(feature = "discord")]
pub fn labelled_with<'a, M: 'a>(
    ui: &Ui,
    label: &'a str,
    end: Option<Element<'a, M>>,
    field: impl Into<Element<'a, M>>,
    help: Option<&'a str>,
    wrong: Option<std::borrow::Cow<'a, str>>,
) -> Element<'a, M> {
    let label = ui.sized(label, ui.sm()).font(ui.fonts.medium);
    let head = row![container(label).width(Fill), end]
        .height(ui.size.control_small)
        .align_y(Center);
    let field = column![field.into(), below(ui, help, wrong)].spacing(6);
    column![head, field].spacing(2).into()
}

fn below<'a, M: 'a>(
    ui: &Ui,
    help: Option<&'a str>,
    wrong: Option<impl text::IntoFragment<'a>>,
) -> Option<Element<'a, M>> {
    match wrong {
        Some(wrong) => Some(refused(ui, wrong)),
        None => help.map(|help| ui.small(help).color(ui.c.text_quiet).into()),
    }
}

/// What is wrong with a field.
pub fn refused<'a, M: 'a>(ui: &Ui, wrong: impl text::IntoFragment<'a>) -> Element<'a, M> {
    row![
        icon(Icon::Error, 16.0, ui.c.error.text),
        ui.small(wrong).color(ui.c.error.text)
    ]
    .spacing(6)
    .align_y(Center)
    .into()
}

/// A field to look for something, with the key that leads into it.
pub fn search<'a, M: Clone + 'a>(
    ui: &'a Ui,
    id: &'static str,
    placeholder: &str,
    value: &str,
    width: f32,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    let input = field(ui, id, placeholder, value, false, on_input);
    let height = ui.md() * 1.3;
    let y = (ui.size.control - height) / 2.0;
    let input = input.padding(iced::Padding::from([y, 12.0]).left(36.0));
    let glass = container(icon(Icon::Search, 18.0, ui.c.text_quiet))
        .center_y(Fill)
        .padding(iced::Padding::ZERO.left(11));
    let hint = value.is_empty().then(|| {
        container(key(ui, "/"))
            .align_right(Fill)
            .center_y(Fill)
            .padding(iced::Padding::ZERO.right(8))
    });
    container(stack![input, glass, hint]).width(width).into()
}

/// The name of a key.
pub fn key<'a, M: 'a>(ui: &Ui, name: &'a str) -> Element<'a, M> {
    let (raised, line) = (ui.c.raised, ui.c.line);
    let radius = ui.size.radius_small().min(4.0);
    let name = ui
        .sized(name, 11.0)
        .font(ui.fonts.medium)
        .line_height(TIGHT)
        .color(ui.c.hint);
    container(name)
        .center_y(20)
        .padding([0, 7])
        .style(move |_| container::Style {
            background: Some(edged(raised, line, 2.0, 20.0)),
            border: border(line, radius),
            ..container::Style::default()
        })
        .into()
}

/// A few choices next to each other: what each means, how it looks.
pub fn segments<'a, T: Copy + PartialEq + 'a, M: Clone + 'a>(
    ui: &'a Ui,
    choices: impl IntoIterator<Item = (T, Segment<'a>)>,
    chosen: T,
    on_choice: impl Fn(T) -> M,
) -> Element<'a, M> {
    let height = ui.size.control - 6.0;
    let radius = (ui.size.radius - 3.0).max(0.0);
    let c = ui.c;
    let buttons = choices.into_iter().map(|(value, segment)| {
        let on = value == chosen;
        let ink = if on { c.text } else { c.text_muted };
        let (content, tip): (Element<'a, M>, _) = match segment {
            Segment::Word(word) => {
                let word = text(word)
                    .size(ui.sm())
                    .font(ui.fonts.medium)
                    .line_height(TIGHT);
                (word.into(), None)
            }
            Segment::Icon(shape, label) => (icon(shape, 16.0, ink).into(), Some(label)),
        };
        let button = button(container(content).center_y(Fill))
            .height(height)
            .padding([0, 11])
            .on_press(on_choice(value))
            .style(move |_, status| button::Style {
                background: on.then(|| edged(c.hover, c.control, 2.0, height)),
                text_color: match status {
                    button::Status::Hovered | button::Status::Pressed => c.text,
                    _ => ink,
                },
                border: rounded(radius),
                ..button::Style::default()
            });
        match tip {
            Some(label) => super::tip(ui, button, label, iced::widget::tooltip::Position::Top),
            None => button.into(),
        }
    });
    let outer = ui.size.radius;
    container(row(buttons).spacing(2))
        .padding(3)
        .style(move |_| container::Style {
            background: Some(c.sunken.into()),
            border: border(c.line, outer),
            ..container::Style::default()
        })
        .into()
}

pub enum Segment<'a> {
    Word(&'a str),
    /// An icon and its hint.
    Icon(Icon, &'a str),
}

/// One of a list.
pub fn select<'a, T, M>(
    ui: &Ui,
    options: Vec<T>,
    chosen: Option<T>,
    on_choice: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    let c = ui.c;
    let radius = ui.size.radius;
    let height = ui.md() * 1.3;
    let shadow = super::shadow(ui, 8.0);
    pick_list(options, chosen, on_choice)
        .font(ui.fonts.normal)
        .text_size(ui.md())
        .text_line_height(text::LineHeight::Absolute(height.into()))
        .padding([(ui.size.control - height) / 2.0, 12.0])
        .style(move |_, status| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.text_quiet,
            handle_color: c.text_muted,
            background: c.sunken.into(),
            border: match status {
                pick_list::Status::Active => border(c.line_strong, radius),
                pick_list::Status::Hovered => border(c.text_quiet, radius),
                pick_list::Status::Opened { .. } => border(c.focus, radius),
            },
        })
        .menu_style(move |_| iced::widget::overlay::menu::Style {
            background: c.overlay.into(),
            border: border(c.line, radius),
            text_color: c.text,
            selected_text_color: c.text,
            selected_background: c.hover.into(),
            shadow,
        })
        .into()
}

/// On or off, with what it switches next to it.
// The first page with a setting uses it
#[allow(dead_code)]
pub fn switch<'a, M: Clone + 'a>(
    ui: &Ui,
    label: &'a str,
    on: bool,
    on_toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let c = ui.c;
    let round = ui.size.radius_round();
    toggler(on)
        .label(label)
        .size(20)
        .spacing(8)
        .font(ui.fonts.normal)
        .text_size(ui.md())
        .on_toggle(on_toggle)
        .style(move |_, _| toggler::Style {
            background: if on { c.control } else { c.sunken }.into(),
            background_border_width: 1.0,
            background_border_color: if on { c.control } else { c.line_strong },
            foreground: if on { c.on_control } else { c.text_muted }.into(),
            foreground_border_width: 0.0,
            foreground_border_color: iced::Color::TRANSPARENT,
            text_color: Some(c.text),
            border_radius: Some(round.min(10.0).into()),
            padding_ratio: 0.2,
        })
        .into()
}

/// Tabs of a page: what each opens, its name, how many things are in it.
// The page of an instance uses it
#[allow(dead_code)]
pub fn tabs<'a, T: Copy + PartialEq + 'a, M: Clone + 'a>(
    ui: &'a Ui,
    tabs: impl IntoIterator<Item = (T, &'a str, Option<usize>)>,
    chosen: T,
    on_choice: impl Fn(T) -> M,
) -> Element<'a, M> {
    let c = ui.c;
    let height = ui.size.control;
    let tabs = tabs.into_iter().map(|(value, name, count)| {
        let on = value == chosen;
        let name = text(name)
            .size(ui.md())
            .font(ui.fonts.medium)
            .line_height(TIGHT);
        let count = count.map(|n| ui.sized(n.to_string(), 12.0).color(c.text_quiet));
        let button = button(container(row![name, count].spacing(7).align_y(Center)).center_y(Fill))
            .height(height)
            .padding([0, 12])
            .on_press(on_choice(value))
            .style(move |_, status| button::Style {
                text_color: match status {
                    button::Status::Active if !on => c.text_muted,
                    _ => c.text,
                },
                ..button::Style::default()
            });
        let mark = on.then(|| {
            let bar = container(iced::widget::space().width(Fill).height(3))
                .style(move |_| container::background(c.tab));
            container(bar).align_bottom(Fill).padding([0, 12])
        });
        stack![button, mark].into()
    });
    let line = container(super::rule(ui)).align_bottom(height);
    let row = scrollable(row(tabs).spacing(2)).direction(scrollable::Direction::Horizontal(
        scrollable::Scrollbar::hidden(),
    ));
    stack![container(row).width(Fill), line].into()
}

/// A box to tick.
pub fn check<'a, M: 'a>(
    ui: &Ui,
    label: &'a str,
    on: bool,
    on_toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let c = ui.c;
    let radius = ui.size.radius_small().min(4.0);
    let mut check = iced::widget::checkbox(on)
        .on_toggle(on_toggle)
        .size(16)
        .spacing(if label.is_empty() { 0 } else { 8 })
        .style(move |_, status| {
            use iced::widget::checkbox::{Status, Style};
            let checked = match status {
                Status::Active { is_checked }
                | Status::Hovered { is_checked }
                | Status::Disabled { is_checked } => is_checked,
            };
            Style {
                background: if checked { c.accent } else { c.sunken }.into(),
                icon_color: c.bg,
                border: super::border(if checked { c.accent } else { c.line }, radius),
                text_color: Some(c.text),
            }
        });
    if !label.is_empty() {
        check = check.label(label).text_size(ui.md());
    }
    check.into()
}
