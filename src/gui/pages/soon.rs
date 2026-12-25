//! Stands in for pages that are still to come.

use super::{Env, Header, Page};
use crate::gui::effect::Effect;
use crate::gui::icons::Icon;
use crate::gui::route::{Route, Section};
use crate::gui::strings;
use crate::gui::widgets::{Element, feedback, icon};

#[derive(Default)]
pub struct Soon {
    route: Option<Route>,
}

#[derive(Clone, Debug)]
pub enum Message {}

impl Page for Soon {
    type Message = Message;

    fn open(&mut self, route: &Route, _: &Env) -> Effect<Message> {
        self.route = Some(route.clone());
        Effect::none()
    }

    fn update(&mut self, message: Message, _: &Env) -> Effect<Message> {
        match message {}
    }

    fn header<'a>(&'a self, _: &'a Env) -> Header<'a, Message> {
        let title = match &self.route {
            Some(Route::Section(section)) => section.title().to_string(),
            Some(Route::Instance { name, .. }) => crate::shared::text::sanitize(name),
            Some(Route::InstanceNew) => strings::NEW_INSTANCE.into(),
            Some(Route::InstanceImport) => strings::IMPORT.into(),
            Some(Route::Launch(_) | Route::Game(_)) => strings::LAUNCH.into(),
            None => String::new(),
        };
        let inside = !matches!(self.route, Some(Route::Section(_)) | None);
        let library = (
            Section::Library.title().to_string(),
            Route::Section(Section::Library),
        );
        Header {
            crumbs: if inside { vec![library] } else { Vec::new() },
            ..Header::new(title)
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let mark = icon(Icon::Clock, 40.0, ui.c.text_quiet).into();
        feedback::notice(
            ui,
            mark,
            strings::SOON.into(),
            strings::SOON_TEXT.into(),
            Vec::new(),
        )
    }
}
