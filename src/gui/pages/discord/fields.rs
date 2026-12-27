//! The fields of a state, those that all states have, and what they do.

use std::borrow::Cow;

use iced::widget::{column, container, row};
use iced::{Center, Fill};

use super::{Discord, Message, to_end};
use crate::gui::effect::Effect;
use crate::gui::icons::Icon;
use crate::gui::strings::{self, discord as words};
use crate::gui::theme::Ui;
use crate::gui::widgets::button::{icon_button, surface, text_button};
use crate::gui::widgets::data::section;
use crate::gui::widgets::input::{self, labelled_with, select, switch};
use crate::gui::widgets::menu::panel;
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::{Element, dialog, forms};
use crate::shared::discord::{
    Cell, Change, Entry, Field, Form, Look, NONE, Settings, State, VARIABLES,
};

const LINK: &str = "https://";

pub fn id(cell: Cell) -> &'static str {
    match cell {
        Cell::Line(_, Field::Line1) => "discord-line1",
        Cell::Line(..) => "discord-line2",
        Cell::Picture(_, Field::Large) => "discord-large",
        Cell::Picture(..) => "discord-small",
        Cell::Text(_, Field::Button1) => "discord-text1",
        Cell::Text(..) => "discord-text2",
        Cell::Opens(_, Field::Button1) => "discord-opens1",
        Cell::Opens(..) => "discord-opens2",
        Cell::Key(key) => key.name(),
        Cell::Switch(_) | Cell::Time(_) => "",
    }
}

/// A picture or what a button opens, as the settings and as the user call it.
#[derive(Clone, PartialEq)]
struct Choice(String, &'static str);

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.1)
    }
}

pub fn is_wrong(form: &Form, page: usize) -> bool {
    form.pages[page].iter().any(|entry| entry.error.is_some())
}

/// Whether it is anything but its default.
pub fn is_changed(form: &Form, cell: Cell) -> bool {
    let settings = form.draft.settings();
    let changed = match cell.default() {
        Some(Change::Field(state, field, _)) => settings.look(state).own.contains(&field),
        Some(Change::Key(key, _)) => settings.key(key) != Settings::default().key(key),
        _ => return false,
    };
    changed || form.entry(cell).is_some_and(|entry| entry.error.is_some())
}

/// Its default, which may not be among the choices.
fn usual(cell: Cell) -> Option<String> {
    Some(match cell {
        Cell::Picture(state, field) => Look::of(state).picture(field).to_string(),
        Cell::Opens(state, field) => {
            let look = Look::of(state);
            look.button(field)?.opens.name().to_string()
        }
        _ => return None,
    })
}

fn with_value(text: &str, name: &str) -> String {
    let apart = text.is_empty() || text.ends_with([' ', '(', '[', '"', '«', '“']);
    let space = if apart { "" } else { " " };
    format!("{text}{space}{{{name}}}")
}

impl Discord {
    pub(super) fn edit(&mut self, message: Message) -> Effect<Message> {
        let Some(form) = &mut self.form else {
            return Effect::none();
        };
        match message {
            Message::Page(page) => {
                self.menu = None;
                form.page = page.min(form.pages.len() - 1);
            }
            Message::Typed(cell, text) => form.set(cell, text.into()),
            Message::Link(cell) => {
                form.set(cell, LINK.into());
                return to_end(cell);
            }
            Message::Flip(cell) => form.flip(cell),
            Message::Default(cell) => form.put_default(cell),
            Message::Defaults(all) => {
                let pages = if all {
                    &form.pages[..]
                } else {
                    &form.pages[form.page..=form.page]
                };
                let cells: Vec<Cell> = pages.iter().flatten().map(|entry| entry.cell).collect();
                for cell in cells {
                    if is_changed(form, cell) {
                        form.put_default(cell);
                    }
                }
            }
            Message::Insert(cell, name) => {
                self.menu = None;
                let text = form.entry(cell).map_or("", |entry| entry.input.text());
                let text = with_value(text, name);
                form.set(cell, text.into());
                return to_end(cell);
            }
            _ => {}
        }
        Effect::none()
    }

    /// With `pairs` there is room for two side by side.
    pub(super) fn fields<'a>(
        &'a self,
        ui: &'a Ui,
        form: &'a Form,
        pairs: bool,
    ) -> Element<'a, Message> {
        let entries = &form.pages[form.page];
        let changed = entries.iter().any(|entry| is_changed(form, entry.cell));
        let defaults = changed.then(|| {
            text_button(ui, words::defaults())
                .small()
                .ghost()
                .icon(Icon::Undo)
                .on_press(Message::Defaults(false))
                .into()
        });
        let (end, last) = if pairs {
            (defaults, None)
        } else {
            (None, defaults)
        };
        if form.page == 0 {
            let rows = entries.iter().map(|entry| common(ui, form, entry));
            let rows = forms::settings(ui, rows.collect());
            let content = column![rows, last].spacing(16);
            return section(ui, words::general(), None, end, content);
        }
        let state = form.state();
        use Field::{Button1, Button2, Large, Line1, Line2, Small};
        let content = column![
            ui.small(words::when(state)),
            self.line(ui, form, Cell::Line(state, Line1), words::line1(), None),
            self.line(
                ui,
                form,
                Cell::Line(state, Line2),
                words::line2(),
                Some(words::line_help())
            ),
            pair(
                pairs,
                picture(ui, form, Cell::Picture(state, Large), words::large()),
                picture(ui, form, Cell::Picture(state, Small), words::small()),
            ),
            time(ui, form, state),
            button(ui, form, state, Button1, words::button1(), pairs),
            button(ui, form, state, Button2, words::button2(), pairs),
            ui.small(words::buttons_help()).color(ui.c.text_quiet),
            last,
        ]
        .spacing(16);
        section(ui, words::state(state), None, end, content)
    }

    fn line<'a>(
        &self,
        ui: &'a Ui,
        form: &'a Form,
        cell: Cell,
        label: &'a str,
        help: Option<&'a str>,
    ) -> Element<'a, Message> {
        let insert = text_button(ui, words::insert())
            .small()
            .ghost()
            .icon(Icon::Plus)
            .on_press(Message::Menu(Some(cell)));
        let values = (self.menu == Some(cell)).then(|| values(ui, form.state(), cell));
        let insert = popup(insert, values, Place::End, Message::Menu(None));
        let end = row![undo(ui, form, cell), insert].spacing(4);
        let field = typed(ui, form, cell, words::no_line());
        labelled_with(ui, label, Some(end.into()), field, help, wrong(form, cell))
    }
}

/// Side by side, or one below the other.
fn pair<'a>(
    beside: bool,
    one: Element<'a, Message>,
    other: Element<'a, Message>,
) -> Element<'a, Message> {
    if beside {
        row![one, other].spacing(12).into()
    } else {
        column![one, other].spacing(16).into()
    }
}

fn wrong(form: &Form, cell: Cell) -> Option<Cow<'_, str>> {
    let error = form.entry(cell)?.error.as_deref()?;
    Some(words::wrong(error))
}

fn undo<'a>(ui: &'a Ui, form: &Form, cell: Cell) -> Option<Element<'a, Message>> {
    is_changed(form, cell).then(|| {
        let default = strings::instance::default();
        icon_button(ui, Icon::Undo, default, true, Message::Default(cell))
    })
}

fn typed<'a>(ui: &Ui, form: &Form, cell: Cell, hint: &str) -> Element<'a, Message> {
    let entry = form.entry(cell);
    let text = entry.map_or("", |entry| entry.input.text());
    let wrong = entry.is_some_and(|entry| entry.error.is_some());
    // A button that opens nothing has no text
    let takes = match cell {
        Cell::Text(state, field) => {
            let opens = form.entry(Cell::Opens(state, field));
            opens.is_none_or(|entry| entry.input.text() != NONE)
        }
        _ => true,
    };
    let on_input = move |text| Message::Typed(cell, text);
    input::field(ui, id(cell), hint, text, wrong, on_input)
        .on_input_maybe(takes.then_some(on_input))
        .on_submit(Message::Save)
        .into()
}

fn values<'a>(ui: &'a Ui, state: State, cell: Cell) -> Element<'a, Message> {
    let known = VARIABLES.iter().filter(|known| known.2.contains(&state));
    let rows = known.map(|(name, about, _)| {
        let value = ui.sized(format!("{{{name}}}"), ui.sm()).font(ui.fonts.mono);
        let content = row![
            container(value).width(120),
            ui.small(words::value(name, about))
        ]
        .spacing(8)
        .align_y(Center);
        let content = container(content).padding([6, 12]);
        let press = Some(Message::Insert(cell, name));
        surface(ui, content, None, ui.size.radius_small(), press).into()
    });
    panel(ui, 360.0, 320.0, dialog::scroll(ui, column(rows)).into())
}

/// The choices of a cell and a field for a link of one's own, if that is chosen.
fn choices<'a>(
    ui: &Ui,
    form: &Form,
    cell: Cell,
) -> (Element<'a, Message>, Option<Element<'a, Message>>) {
    let text = form.entry(cell).map_or("", |entry| entry.input.text());
    let choice = |name: &str, about| Choice(name.into(), words::choice(cell, name, about));
    let names = cell.names().iter();
    let mut options: Vec<Choice> = names.map(|(name, about)| choice(name, about)).collect();
    if let Some(usual) = usual(cell)
        && options.iter().all(|one| one.0 != usual)
    {
        options.insert(0, choice(&usual, ""));
    }
    let link = Choice(LINK.into(), words::own_link());
    let chosen = options.iter().find(|choice| choice.0 == text).cloned();
    let is_link = chosen.is_none();
    // `none` stays the last
    options.insert(options.len() - 1, link.clone());
    let list = select(ui, options, Some(chosen.unwrap_or(link)), move |choice| {
        match choice.0 {
            name if name != LINK => Message::Typed(cell, name),
            // Chosen already: keep what is typed
            _ if is_link => Message::Menu(None),
            _ => Message::Link(cell),
        }
    });
    let field = is_link.then(|| typed(ui, form, cell, LINK));
    (list, field)
}

fn picture<'a>(ui: &'a Ui, form: &'a Form, cell: Cell, label: &'a str) -> Element<'a, Message> {
    let (list, link) = choices(ui, form, cell);
    let list = container(list).width(Fill);
    let content = column![list, link].spacing(8);
    let end = undo(ui, form, cell);
    let content = labelled_with(ui, label, end, content, None, wrong(form, cell));
    container(content).width(Fill).into()
}

fn button<'a>(
    ui: &'a Ui,
    form: &'a Form,
    state: State,
    field: Field,
    label: &'a str,
    pairs: bool,
) -> Element<'a, Message> {
    let (text, opens) = (Cell::Text(state, field), Cell::Opens(state, field));
    let usual = form.draft.settings().look(state).button(field);
    let usual = usual.map_or("", |button| button.opens.text());
    let (list, link) = choices(ui, form, opens);
    let half = |content| container(content).width(Fill).into();
    let text = typed(ui, form, text, usual);
    let text = labelled_with(ui, label, None, text, None, None);
    let undo = undo(ui, form, opens);
    let list = labelled_with(ui, words::opens(), undo, list, None, None);
    let wrong = wrong(form, opens).map(|wrong| input::refused(ui, wrong));
    column![pair(pairs, half(text), half(list)), link, wrong]
        .spacing(8)
        .into()
}

fn time<'a>(ui: &'a Ui, form: &Form, state: State) -> Element<'a, Message> {
    let cell = Cell::Time(state);
    let on = form.draft.settings().look(state).time;
    let toggle = switch(ui, words::time(), on, move |_| Message::Flip(cell));
    column![
        row![container(toggle).width(Fill), undo(ui, form, cell)].align_y(Center),
        ui.small(words::time_help()).color(ui.c.text_quiet)
    ]
    .spacing(4)
    .into()
}

fn common<'a>(ui: &'a Ui, form: &'a Form, entry: &'a Entry) -> Element<'a, Message> {
    let cell = entry.cell;
    let (name, about) = match cell {
        Cell::Key(key) => words::key(key),
        _ => (words::activity(), words::show()),
    };
    let control: Element<'a, Message> = match cell.switched(form.draft.settings()) {
        Some(on) => {
            let word = if on { strings::on() } else { strings::off() };
            switch(ui, word, on, move |_| Message::Flip(cell))
        }
        None => container(typed(ui, form, cell, "")).width(96).into(),
    };
    let control = row![undo(ui, form, cell), control]
        .spacing(8)
        .align_y(Center);
    let wrong = wrong(form, cell).map(Cow::into_owned);
    forms::setting(ui, name, about, control, wrong)
}

#[cfg(test)]
mod tests {
    use super::with_value;

    #[test]
    fn a_value_is_put_apart_from_the_text_before_it() {
        assert_eq!(with_value("", "world"), "{world}");
        assert_eq!(with_value("At", "world"), "At {world}");
        assert_eq!(with_value("At ", "world"), "At {world}");
        assert_eq!(with_value("World \"", "world"), "World \"{world}");
        assert_eq!(with_value("{version},", "loader"), "{version}, {loader}");
    }
}
