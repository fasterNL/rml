//! What Discord shows: the states, the fields of one and its card.

mod card;
mod fields;
pub mod part;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{Id, column, container, row};
use iced::{Center, Fill, Padding};

use super::{Env, Header, Page, blocking};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::route::{Route, Section};
use crate::gui::strings::{self, discord as words};
use crate::gui::theme::Ui;
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::switch;
use crate::gui::widgets::{Element, dialog, forms, icon, rule};
use crate::shared::Outcome;
use crate::shared::discord::{Cell, Draft, Form, NONE, State, obstacles};
use crate::shared::text::clean;

/// The width of the list of states: the longest name, a mark and a switch.
const STATES: f32 = 216.0;
/// Two fields side by side need this.
const PAIR: f32 = 384.0;
/// Beside what scrolls, for its bar.
const BAR: f32 = 12.0;
const GAP: f32 = 16.0;

/// How often to look whether Discord runs by now.
const LOOK: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct Loaded {
    pub draft: Draft,
    /// Why there is no card, even if the activity is on.
    pub reasons: Vec<String>,
}

struct Store {
    dir: PathBuf,
    tested: bool,
}

impl Store {
    fn of(env: &Env) -> Self {
        Self {
            dir: env.dir.clone(),
            tested: env.fixed.is_some(),
        }
    }

    fn read(&self) -> Loaded {
        let draft = Draft::read(&self.dir);
        let reasons = if self.tested {
            Vec::new()
        } else {
            let mut settings = draft.settings().clone();
            settings.enabled = true;
            obstacles(&settings)
        };
        Loaded { draft, reasons }
    }

    fn save(&self, draft: &Draft) -> Outcome<Arc<Loaded>> {
        draft.save(&self.dir)?;
        Ok(Arc::new(self.read()))
    }
}

fn load<M: Send + 'static>(
    env: &Env,
    done: impl FnOnce(Outcome<Arc<Loaded>>) -> M + Send + 'static,
) -> Effect<M> {
    let store = Store::of(env);
    blocking(move || Ok(Arc::new(store.read())), done)
}

#[derive(Default)]
pub struct Discord {
    loaded: Option<Arc<Loaded>>,
    form: Option<Form>,
    /// Only the answer of the last load counts.
    asked: u64,
    saving: Option<Draft>,
    /// The line whose values are offered.
    menu: Option<Cell>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Loaded>>),
    /// A state, or what all of them have.
    Page(usize),
    Typed(Cell, String),
    /// A link is typed instead.
    Link(Cell),
    Flip(Cell),
    Default(Cell),
    /// Of the page that is shown, or of all.
    Defaults(bool),
    Menu(Option<Cell>),
    Insert(Cell, &'static str),
    Discard,
    Save,
    Saved(Outcome<Arc<Loaded>>),
}

/// A line that is `none` is shown empty.
fn form(draft: &Draft) -> Form {
    let mut form = Form::new(draft.clone());
    for entry in form.pages.iter_mut().flatten() {
        if let Cell::Line(state, field) = entry.cell
            && draft.settings().look(state).line(field) == NONE
        {
            entry.input.clear();
        }
    }
    form
}

fn to_end(cell: Cell) -> Effect<Message> {
    let id = || Id::new(fields::id(cell));
    let focus = iced::widget::operation::focus(id());
    Do::Run(focus.chain(iced::widget::operation::move_cursor_to_end(id()))).into()
}

impl Discord {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        if self.saving.is_some() {
            return Effect::none();
        }
        self.asked += 1;
        let asked = self.asked;
        load(env, move |loaded| Message::Loaded(asked, loaded))
    }

    /// Back to what is stored, on the same page.
    fn show(&mut self) {
        let Some(loaded) = &self.loaded else { return };
        let mut form = form(&loaded.draft);
        if let Some(old) = &self.form {
            form.page = old.page;
        }
        self.form = Some(form);
    }

    fn is_wrong(&self) -> bool {
        let form = self.form.as_ref();
        form.is_some_and(|form| (0..form.pages.len()).any(|page| fields::is_wrong(form, page)))
    }

    fn is_dirty(&self) -> bool {
        let (Some(form), Some(loaded)) = (&self.form, &self.loaded) else {
            return false;
        };
        form.draft.settings() != loaded.draft.settings() || self.is_wrong()
    }

    fn save(&mut self, env: &Env) -> Effect<Message> {
        if self.saving.is_some() || !self.is_dirty() {
            return Effect::none();
        }
        let Some(form) = &mut self.form else {
            return Effect::none();
        };
        if form.find_error() {
            return Effect::toast(Kind::Warning, words::fix_first());
        }
        // A load under way would bring the old settings back
        self.asked += 1;
        let (draft, store) = (form.draft.clone(), Store::of(env));
        self.saving = Some(draft.clone());
        blocking(move || store.save(&draft), Message::Saved)
    }

    fn states<'a>(&self, ui: &Ui, form: &Form) -> Element<'a, Message> {
        let settings = form.draft.settings();
        let entry = |page: usize, name: &'a str, state: Option<State>| {
            let off = state.is_some_and(|state| !settings.is_on(state));
            let ink = if off { ui.c.text_quiet } else { ui.c.text };
            let wrong =
                fields::is_wrong(form, page).then(|| icon(Icon::Error, 16.0, ui.c.error.text));
            // While all is off, a state would switch the activity on and the others off
            let toggle = state.filter(|_| settings.enabled).map(|state| {
                let cell = Cell::Switch(Some(state));
                switch(ui, "", !off, move |_| Message::Flip(cell))
            });
            let name = container(ui.text(name).color(ink)).width(Fill);
            let content = row![name, wrong, toggle].spacing(8).align_y(Center);
            forms::choice_row(ui, content, form.page == page, Message::Page(page))
        };
        let mut rows = vec![entry(0, words::general(), None)];
        for (at, state) in State::ALL.into_iter().enumerate() {
            rows.push(entry(at + 1, words::state(state), Some(state)));
        }
        column(rows).into()
    }

    fn save_bar<'a>(&self, ui: &'a Ui) -> Option<Element<'a, Message>> {
        if !self.is_dirty() {
            return None;
        }
        let wrong = self.is_wrong();
        let about = if wrong {
            words::fix_first()
        } else {
            strings::instance::only_changed()
        };
        let ready = !wrong && self.saving.is_none();
        let buttons = row![
            text_button(ui, strings::instance::discard()).on_press(Message::Discard),
            text_button(ui, strings::instance::save())
                .icon(Icon::Check)
                .primary()
                .on_press_maybe(ready.then_some(Message::Save))
        ]
        .spacing(8);
        let bar = row![container(ui.muted(about)).width(Fill), buttons]
            .spacing(8)
            .align_y(Center);
        Some(column![rule(ui), bar].spacing(8).into())
    }
}

impl Page for Discord {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        self.menu = None;
        self.load(env)
    }

    /// Nothing tells when Discord is opened.
    fn every(&self) -> Option<Duration> {
        Some(LOOK)
    }

    fn poll(&mut self, env: &Env) -> Effect<Message> {
        self.load(env)
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(loaded)) => {
                let old = self.loaded.as_ref().map(|old| old.draft.settings());
                let same = old == Some(loaded.draft.settings());
                // Unsaved changes stay
                let keep = self.form.is_some() && (same || self.is_dirty());
                self.loaded = Some(loaded);
                if !keep {
                    self.show();
                }
            }
            Message::Saved(Ok(loaded)) => {
                let sent = self.saving.take();
                let sent = sent.as_ref().map(Draft::settings);
                let now = self.form.as_ref().map(|form| form.draft.settings());
                let same = sent == now && !self.is_wrong();
                self.loaded = Some(loaded);
                if same {
                    self.show();
                }
                return Effect::toast(Kind::Success, strings::instance::saved());
            }
            Message::Loaded(_, Err(e)) | Message::Saved(Err(e)) => {
                self.saving = None;
                return Effect::toast(Kind::Error, clean(&e));
            }
            Message::Discard => self.show(),
            Message::Save => return self.save(env),
            Message::Menu(menu) => self.menu = menu,
            message => return self.edit(message),
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let section = Route::Section(Section::Settings);
        let changed = self.form.as_ref().is_some_and(|form| {
            let mut entries = form.pages.iter().flatten();
            entries.any(|entry| fields::is_changed(form, entry.cell))
        });
        let defaults = text_button(&env.ui, words::all_defaults())
            .icon(Icon::Undo)
            .on_press_maybe(changed.then_some(Message::Defaults(true)));
        Header {
            subtitle: words::subtitle().into(),
            crumbs: vec![(Section::Settings.title().into(), section)],
            actions: vec![defaults.into()],
            fill: true,
            ..Header::new(words::title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let (Some(form), Some(loaded)) = (&self.form, &self.loaded) else {
            return feedback::loading_tiles(ui, 1, 3);
        };
        let states = self.states(ui, form);
        let fields = |pairs| self.fields(ui, form, pairs);
        let card = card::view(ui, form, &loaded.reasons);
        let scrolled = |content: Element<'a, Message>| {
            let content = container(content).padding(Padding::ZERO.right(BAR).bottom(16));
            dialog::scroll(ui, content).width(Fill).height(Fill)
        };
        let width = ui.page_width();
        // Whether two fields fit side by side next to what is this wide
        let fits = |beside: f32| width - beside - BAR >= PAIR;
        let content: Element<'a, Message> = if fits(STATES + card::WIDTH + 2.0 * GAP) {
            row![
                container(states).width(STATES),
                scrolled(fields(true)),
                container(card).width(card::WIDTH)
            ]
            .spacing(GAP)
            .into()
        } else if width > 700.0 {
            let side = column![states, card].spacing(24).into();
            let side_width = card::WIDTH + BAR;
            row![
                container(scrolled(side)).width(side_width),
                scrolled(fields(fits(side_width + GAP)))
            ]
            .spacing(GAP)
            .into()
        } else {
            let fields = fields(fits(0.0));
            scrolled(column![states, fields, card].spacing(24).into()).into()
        };
        let bar = self.save_bar(ui);
        column![container(content).height(Fill), bar]
            .height(Fill)
            .into()
    }
}

#[cfg(test)]
impl Discord {
    pub fn form(&self) -> &Form {
        self.form.as_ref().unwrap()
    }

    pub fn is_changed(&self, cell: Cell) -> bool {
        fields::is_changed(self.form(), cell)
    }

    pub fn is_unsaved(&self) -> bool {
        self.is_dirty()
    }

    pub fn know(&mut self, draft: Draft, reasons: &[&str]) {
        let reasons = reasons.iter().map(ToString::to_string).collect();
        self.loaded = Some(Arc::new(Loaded { draft, reasons }));
        self.show();
    }

    pub fn forget(&mut self) {
        (self.loaded, self.form) = (None, None);
    }
}
