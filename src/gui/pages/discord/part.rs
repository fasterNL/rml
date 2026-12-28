//! The part of Settings about Discord: the switch, and the way to the page.

use std::sync::Arc;
use std::time::Duration;

use iced::widget::column;

use super::super::{Env, blocking};
use super::{LOOK, Loaded, Store};
use crate::gui::effect::{Do, Effect};
use crate::gui::route::Route;
use crate::gui::strings::discord as words;
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::feedback::Kind;
use crate::gui::widgets::input::switch;
use crate::gui::widgets::{Element, data};
use crate::shared::Outcome;
use crate::shared::discord::Change;
use crate::shared::text::clean;

#[derive(Default)]
pub struct Part {
    loaded: Option<Arc<Loaded>>,
    /// Only the answer of the last load counts.
    asked: u64,
    saving: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Loaded>>),
    Switch(bool),
    Saved(Outcome<Arc<Loaded>>),
    Open,
}

impl Part {
    fn is_on(&self) -> bool {
        let loaded = self.loaded.as_ref();
        loaded.is_some_and(|loaded| loaded.draft.settings().enabled)
    }

    pub fn load(&mut self, env: &Env) -> Effect<Message> {
        if self.saving {
            return Effect::none();
        }
        self.asked += 1;
        let asked = self.asked;
        super::load(env, move |loaded| Message::Loaded(asked, loaded))
    }

    pub fn every(&self) -> Option<Duration> {
        self.is_on().then_some(LOOK)
    }

    pub fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(loaded)) => self.loaded = Some(loaded),
            Message::Switch(on) => {
                let Some(loaded) = self.loaded.as_ref().filter(|_| !self.saving) else {
                    return Effect::none();
                };
                let mut switched = Loaded::clone(loaded);
                switched.draft.make(Change::Switch(None, on));
                let (draft, store) = (switched.draft.clone(), Store::of(env));
                self.loaded = Some(Arc::new(switched));
                self.saving = true;
                self.asked += 1;
                return blocking(move || store.save(&draft), Message::Saved);
            }
            Message::Saved(Ok(loaded)) => {
                self.saving = false;
                self.loaded = Some(loaded);
            }
            Message::Saved(Err(e)) => {
                self.saving = false;
                return Effect::toast(Kind::Error, clean(&e)).and_all(self.load(env));
            }
            Message::Loaded(_, Err(e)) => return Effect::toast(Kind::Error, clean(&e)),
            Message::Open => return Do::Go(Route::Discord).into(),
        }
        Effect::none()
    }

    pub fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let on = self.is_on();
        let reasons = self.loaded.iter().filter(|_| on);
        let reasons = reasons.flat_map(|loaded| &loaded.reasons).map(|reason| {
            let text = words::not_shown(reason);
            ui.small(text).color(ui.c.warning.text).into()
        });
        let content = column![
            column![
                switch(ui, words::show(), on, Message::Switch),
                ui.small(words::about()).color(ui.c.text_quiet),
                column(reasons),
            ]
            .spacing(4),
            text_button(ui, words::configure()).on_press(Message::Open),
        ]
        .spacing(12);
        data::section(ui, words::title(), None, None, content)
    }
}

#[cfg(test)]
impl Part {
    pub fn know(&mut self, draft: crate::shared::discord::Draft, reasons: &[&str]) {
        let reasons = reasons.iter().map(ToString::to_string).collect();
        self.loaded = Some(Arc::new(Loaded { draft, reasons }));
    }
}
