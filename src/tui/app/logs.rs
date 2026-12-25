//! Logs of the target and the analysis of its last crash.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::input::Input;
use super::list::moved;
use super::*;

#[derive(Debug)]
pub struct Logs {
    pub source: LogSource,
    pub lines: Vec<String>,
    pub top: usize,
    pub left: usize,
    pub follow: bool,
    pub query: Input,
    pub editing: bool,
    /// The line of the current search hit.
    pub found: Option<usize>,
    pub crash: Page,
    pub show_crash: bool,
    pub stamp: Option<Stamp>,
    pub loading: bool,
    pub target: Option<Target>,
}

impl Default for Logs {
    fn default() -> Self {
        Self {
            source: LogSource::default(),
            lines: Vec::new(),
            top: 0,
            left: 0,
            follow: true,
            query: Input::default(),
            editing: false,
            found: None,
            crash: Page::default(),
            show_crash: false,
            stamp: None,
            loading: false,
            target: None,
        }
    }
}

impl Logs {
    /// The line that was found and is shown now; why there is none.
    pub(super) fn find(
        &mut self,
        forward: bool,
        here: bool,
        page: usize,
    ) -> Result<Option<usize>, String> {
        let query = self.query.text().to_lowercase();
        let len = self.lines.len();
        if query.is_empty() || len == 0 {
            return Ok(None);
        }
        let from = self.found.unwrap_or(self.top).min(len - 1);
        let start = usize::from(!here);
        let found = (start..=len)
            .map(|step| {
                let step = step % len;
                if forward {
                    (from + step) % len
                } else {
                    (from + len - step) % len
                }
            })
            .find(|&i| self.lines[i].to_lowercase().contains(&query));
        self.found = found;
        let Some(line) = found else {
            return Err(format!("'{}' not found", self.query.text()));
        };
        self.follow = false;
        self.top = line.saturating_sub(page / 2);
        Ok(found)
    }
}

impl App {
    pub(super) fn load_log(&mut self) -> Vec<Effect> {
        let Some(dir) = self.logs.target.as_ref().map(|t| t.dir.clone()) else {
            return Vec::new();
        };
        self.requests.log = self.next();
        self.logs.loading = true;
        vec![Effect::LoadLog(
            self.requests.log,
            dir,
            self.logs.source,
            self.logs.stamp,
        )]
    }

    /// Reads the logs of the target from the start.
    pub(super) fn open_logs(&mut self) -> Vec<Effect> {
        let target = self.target().cloned();
        if self.logs.target != target {
            self.logs = Logs {
                source: self.logs.source,
                target: target.clone(),
                ..Logs::default()
            };
        }
        self.logs.stamp = None;
        let mut effects = self.load_log();
        if let Some(target) = target {
            self.requests.crash = self.next();
            self.logs.crash = Page::new("Crash analysis of the last run", vec!["reading…".into()]);
            effects.push(Effect::Crash(self.requests.crash, target));
        }
        effects
    }

    /// Moves to the next or previous line with the query; `here` also takes the current one.
    fn find(&mut self, forward: bool, here: bool) {
        let page = self.page();
        match self.logs.find(forward, here, page) {
            Ok(Some(line)) => {
                let text = format!("line {} of {}", line + 1, self.logs.lines.len());
                self.info(text);
            }
            Ok(None) => {}
            Err(text) => self.error(text),
        }
    }

    /// The first line when the end of the log is on screen.
    pub(super) fn bottom(&self) -> usize {
        self.logs.lines.len().saturating_sub(self.page())
    }

    pub(super) fn logs_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        if self.logs.editing {
            match key.code {
                KeyCode::Enter => {
                    self.logs.editing = false;
                    self.find(true, true);
                }
                KeyCode::Esc => {
                    self.logs.editing = false;
                    self.logs.query.clear();
                }
                _ => {
                    self.logs.query.key(key);
                }
            }
            return Vec::new();
        }
        let page = self.page();
        let code = key.code;
        match code {
            KeyCode::Char('c') => {
                self.logs.show_crash = !self.logs.show_crash;
                return Vec::new();
            }
            KeyCode::Char('m') => return self.open_form("crash", &[]),
            KeyCode::Char('R') => return self.open_logs(),
            KeyCode::Esc if self.logs.show_crash => {
                self.logs.show_crash = false;
                return Vec::new();
            }
            _ => {}
        }
        if self.logs.show_crash {
            self.logs.crash.key(code, page);
            return Vec::new();
        }
        let len = self.bottom() + 1;
        if let Some(to) = moved(code, self.logs.top.min(len - 1), page, len) {
            self.logs.top = to;
            self.logs.follow = matches!(code, KeyCode::End | KeyCode::Char('G'));
            self.logs.found = None;
            return Vec::new();
        }
        match code {
            KeyCode::Left | KeyCode::Char('h') => {
                self.logs.left = self.logs.left.saturating_sub(16)
            }
            KeyCode::Right | KeyCode::Char('l') => {
                self.logs.left = self.logs.left.saturating_add(16).min(4096)
            }
            KeyCode::Char('f') => {
                self.logs.follow = !self.logs.follow;
                if self.logs.follow {
                    self.logs.top = self.bottom();
                }
            }
            KeyCode::Char('/') => {
                self.logs.editing = true;
                self.logs.query.clear();
                self.logs.found = None;
            }
            KeyCode::Char('n') => self.find(true, false),
            KeyCode::Char('N') => self.find(false, false),
            KeyCode::Char('s') => {
                self.logs.source = self.logs.source.next();
                self.logs.stamp = None;
                self.logs.lines.clear();
                self.logs.found = None;
                // A report is read from its start
                self.logs.follow = self.logs.source != LogSource::Report;
                self.logs.top = 0;
                return self.load_log();
            }
            code => return self.other_key(code),
        }
        Vec::new()
    }
}
