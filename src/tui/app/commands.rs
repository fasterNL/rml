//! Every command of the CLI, and the output of the last one.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::form;
use super::super::text::Output;
use super::list::moved;
use super::*;

/// How many lines of output are kept.
pub const KEPT: usize = 5000;

#[derive(Debug, Default)]
pub struct Console {
    pub title: String,
    pub lines: Vec<Output>,
    pub top: usize,
    pub follow: bool,
    /// How it ended.
    pub outcome: Option<Outcome<String>>,
    pub stopping: bool,
}

impl Console {
    pub fn new(title: String) -> Self {
        Self {
            title,
            follow: true,
            ..Self::default()
        }
    }

    pub fn push(&mut self, lines: Vec<Output>) {
        self.lines.extend(lines);
        let extra = self.lines.len().saturating_sub(KEPT);
        self.lines.drain(..extra);
        self.top = self.top.saturating_sub(extra);
    }
}

impl App {
    pub(super) fn open_commands(&mut self) -> Vec<Effect> {
        if self.commands.total() == 0 {
            self.commands.set(form::specs());
        }
        Vec::new()
    }

    pub(super) fn commands_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.page();
        // Enter in the filter opens the first match at once
        if self.commands.editing && key.code == KeyCode::Enter {
            self.commands.editing = false;
        } else if self.commands.key(key, page) {
            return Vec::new();
        }
        match key.code {
            KeyCode::Enter | KeyCode::Char(' ') => match self.commands.current() {
                Some(spec) => {
                    let title = spec.title();
                    self.open_form(&title, &[])
                }
                None => Vec::new(),
            },
            code => self.other_key(code),
        }
    }

    /// Runs the command of the form if clap accepts it and it is confirmed.
    pub(super) fn submit(&mut self, mut form: Box<form::Form>) -> Vec<Effect> {
        let mut before = form.clone();
        let question = form.confirm();
        let invocation = match form.build() {
            Ok(invocation) => invocation,
            Err(error) => {
                let mut form = before;
                form.error = Some(error);
                self.overlay = Overlay::Form(form);
                return Vec::new();
            }
        };
        if self.offline && form.spec.title() == "server status" && form.flag("public_ip") {
            before.error = Some("offline mode is on: api.ipify.org is not asked".into());
            self.overlay = Overlay::Form(before);
            return Vec::new();
        }
        if self.offline && form.spec.title() == "update-check" {
            before.error = Some("offline mode is on: GitHub is not asked".into());
            self.overlay = Overlay::Form(before);
            return Vec::new();
        }
        #[cfg(feature = "ely")]
        if self.lists_skins(&form, &invocation) {
            return self.search_skins(before);
        }
        if form.spec.title() == "instance create" {
            // Selected once it is there
            let name = form.value("name").unwrap_or_default();
            self.wanted = Some(Wanted::Named(TargetKind::Instance, name));
        }
        // The renamed one stays selected
        if form.spec.title() == "instance rename" {
            let name = form.value("new_name").unwrap_or_default();
            self.wanted = Some(Wanted::Named(TargetKind::Instance, name));
        }
        #[cfg(feature = "server")]
        if ["server create", "server adopt"].contains(&form.spec.title().as_str()) {
            self.hosting.wanted = form.value("name");
        }
        // Selected once it is there
        #[cfg(feature = "server")]
        if ["server rename", "server clone"].contains(&form.spec.title().as_str()) {
            self.hosting.wanted = form.value("new_name");
        }
        let name = form.spec.title();
        let effect = if invocation.terminal {
            Effect::Terminal(invocation, name)
        } else {
            Effect::Exec(invocation)
        };
        if !self.free() {
            self.overlay = Overlay::Form(before);
            return Vec::new();
        }
        match question {
            Some(lines) => {
                // Typed again rather than kept behind a question
                before.forget_secrets();
                self.overlay = Overlay::Confirm {
                    lines: Page::new(form.spec.title(), lines),
                    action: Box::new(effect),
                    back: Box::new(Overlay::Form(before)),
                };
                Vec::new()
            }
            None => self.launch("", effect),
        }
    }

    pub(super) fn console_key(&mut self, code: KeyCode) -> Vec<Effect> {
        let page = self.page();
        let running = self.console.outcome.is_none();
        match code {
            KeyCode::Esc if running && !self.console.stopping => {
                self.console.stopping = true;
                self.info("stopping…");
                self.overlay = Overlay::Console;
                return vec![Effect::StopExec];
            }
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') if !running => return Vec::new(),
            // Goes on in the background; ! brings it back
            KeyCode::Char('b') => return Vec::new(),
            _ => {}
        }
        let len = self.console.lines.len().saturating_sub(page) + 1;
        let at = if self.console.follow {
            len - 1
        } else {
            self.console.top.min(len - 1)
        };
        if let Some(to) = moved(code, at, page, len) {
            self.console.top = to;
            self.console.follow = to == len - 1;
        }
        self.overlay = Overlay::Console;
        Vec::new()
    }
}
