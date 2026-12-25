//! What a page asks the application to do. Pages know neither the application nor
//! each other: everything beyond their own state goes through here.

use std::path::PathBuf;

use iced::Task;

use super::games::Spec;
use super::prefs::Change;
use super::route::Route;
use super::tasks::Job;
use super::widgets::dialog::Confirm;
use super::widgets::feedback::{Kind, Toast};
use crate::shared::images::Source;

pub enum Do<M> {
    /// Work in the background that ends in a message to the page.
    Run(Task<M>),
    Go(Route),
    Toast(Toast),
    /// Ask first, and send the page a message on yes.
    Confirm(Confirm<M>),
    /// Put a change into the queue.
    Start(Job),
    /// Prepare and start a game, and show it.
    Play(Spec),
    /// Ask, then end the game with this key.
    StopGame(String),
    Set(Change),
    /// Load a picture for `env.images`.
    Image(Source),
    /// Show a directory in the file manager.
    Open(PathBuf),
    /// Read files of pictures again.
    ForgetImages,
}

#[must_use]
pub struct Effect<M>(pub Vec<Do<M>>);

impl<M> Effect<M> {
    pub fn none() -> Self {
        Self(Vec::new())
    }

    pub fn and(mut self, next: Do<M>) -> Self {
        self.0.push(next);
        self
    }

    pub fn toast(kind: Kind, text: impl Into<String>) -> Self {
        Do::Toast(Toast::new(kind, text)).into()
    }

    pub fn map<N: Send + 'static>(self, f: impl Fn(M) -> N + Clone + Send + 'static) -> Effect<N>
    where
        M: Send + 'static,
    {
        let map = |one: Do<M>| match one {
            Do::Run(task) => Do::Run(task.map(f.clone())),
            Do::Confirm(ask) => Do::Confirm(ask.map(&f)),
            Do::Go(route) => Do::Go(route),
            Do::Toast(toast) => Do::Toast(toast),
            Do::Start(job) => Do::Start(job),
            Do::Play(spec) => Do::Play(spec),
            Do::StopGame(key) => Do::StopGame(key),
            Do::Set(change) => Do::Set(change),
            Do::Image(source) => Do::Image(source),
            Do::Open(path) => Do::Open(path),
            Do::ForgetImages => Do::ForgetImages,
        };
        Effect(self.0.into_iter().map(map).collect())
    }
}

impl<M> From<Do<M>> for Effect<M> {
    fn from(one: Do<M>) -> Self {
        Self(vec![one])
    }
}
