//! Changes, one after another, with how far each is.
//!
//! Two of them never touch the same files at once, and what failed stays in the
//! list until the user puts it away.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use iced::Task;
use rmlib::core::version::install::{DownloadBytes, InstallEvent, InstallStage};
use tokio::task::AbortHandle;

use super::strings;
use crate::shared::Outcome;

/// What a job changes, so that what shows it is read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// Instances, game folders and installed versions.
    Library,
}

type Work = Pin<Box<dyn Future<Output = Outcome<String>> + Send>>;

/// A change to be made. The text it ends with is shown to the user.
pub struct Job {
    title: String,
    /// The game that must not start while this waits or runs.
    holds: Option<String>,
    changes: Changed,
    can_stop: bool,
    work: Box<dyn FnOnce(Progress) -> Work + Send>,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Job({})", self.title)
    }
}

impl Job {
    /// Short work on files. It cannot be stopped.
    pub fn files(
        title: impl Into<String>,
        changes: Changed,
        work: impl FnOnce() -> Outcome<String> + Send + 'static,
    ) -> Self {
        Self::online(title, changes, move |_| async move {
            let done = tokio::task::spawn_blocking(work).await;
            done.unwrap_or_else(|_| Err(strings::INTERNAL_ERROR.into()))
        })
        .whole()
    }

    /// Work that downloads and tells the [`Progress`] how far it is. When the user
    /// stops it, its future is dropped: what it leaves must be as after the end of
    /// the process, which `rmlib` allows for downloads.
    pub fn online<F: Future<Output = Outcome<String>> + Send + 'static>(
        title: impl Into<String>,
        changes: Changed,
        work: impl FnOnce(Progress) -> F + Send + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            holds: None,
            changes,
            can_stop: true,
            work: Box::new(move |progress| Box::pin(work(progress))),
        }
    }

    /// Keeps the game with this key from being started until the job is done.
    pub fn holds(mut self, game: impl Into<String>) -> Self {
        self.holds = Some(game.into());
        self
    }

    /// Not to be stopped once it runs.
    pub fn whole(mut self) -> Self {
        self.can_stop = false;
        self
    }
}

#[derive(Debug, Default)]
struct Stage {
    text: String,
    files: Option<(usize, usize)>,
    /// Something runs that would go on without us.
    whole: bool,
}

/// Where a job says how far it is; the window looks at it now and then.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    stage: Arc<Mutex<Stage>>,
    /// To be given to `rmlib`: [`DownloadBytes::track`].
    pub bytes: DownloadBytes,
}

impl Progress {
    fn with<T>(&self, change: impl FnOnce(&mut Stage) -> T) -> T {
        change(&mut self.stage.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn stage(&self, text: impl Into<String>) {
        self.with(|stage| {
            stage.text = text.into();
            stage.files = None;
        });
    }

    /// From now on it cannot be stopped, or can again.
    pub fn whole(&self, whole: bool) {
        self.with(|stage| stage.whole = whole);
    }

    /// What an installation of `rmlib` reports.
    pub fn install(&self, event: InstallEvent) {
        match event {
            InstallEvent::Stage { stage } => self.stage(match stage {
                InstallStage::Resolve => strings::STAGE_RESOLVE,
                InstallStage::Client => strings::STAGE_CLIENT,
                InstallStage::Libraries => strings::STAGE_LIBRARIES,
                InstallStage::Natives => strings::STAGE_NATIVES,
                InstallStage::Assets => strings::STAGE_ASSETS,
                InstallStage::Java => strings::STAGE_JAVA,
            }),
            InstallEvent::Progress { done, total, .. } => {
                self.with(|stage| stage.files = Some((done, total)));
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Running,
    Done(String),
    Failed(String),
    Stopped,
}

#[derive(Debug)]
pub struct Entry {
    pub id: u64,
    pub title: String,
    holds: Option<String>,
    pub state: State,
    changes: Changed,
    can_stop: bool,
    progress: Progress,
    /// When how many bytes were there.
    seen: VecDeque<(Instant, u64)>,
    running: Option<AbortHandle>,
}

impl Entry {
    pub fn active(&self) -> bool {
        matches!(self.state, State::Waiting | State::Running)
    }

    pub fn can_stop(&self) -> bool {
        match self.state {
            State::Waiting => true,
            State::Running => self.can_stop && !self.progress.with(|s| s.whole),
            _ => false,
        }
    }

    /// From 0 to 1, by files or else by bytes.
    pub fn share(&self) -> Option<f32> {
        let of = |done: f64, total: f64| (total > 0.0).then(|| (done / total).min(1.0) as f32);
        let files = self.progress.with(|s| s.files);
        let bytes = &self.progress.bytes;
        files
            .and_then(|(done, total)| of(done as f64, total as f64))
            .or_else(|| of(bytes.downloaded() as f64, bytes.total() as f64))
    }

    /// Bytes a second over the last moments.
    fn speed(&self) -> Option<u64> {
        let ((first, before), (last, now)) = (self.seen.front()?, self.seen.back()?);
        let seconds = last.duration_since(*first).as_secs_f64();
        (seconds > 0.0).then(|| (now.saturating_sub(*before) as f64 / seconds) as u64)
    }

    /// How far it is, or how it ended, in words.
    pub fn detail(&self) -> String {
        match &self.state {
            State::Waiting => strings::TASK_WAITING.into(),
            State::Done(text) if text.is_empty() => strings::TASK_DONE.into(),
            State::Done(text) | State::Failed(text) => text.clone(),
            State::Stopped => strings::TASK_STOPPED.into(),
            State::Running => {
                let (stage, files) = self.progress.with(|s| (s.text.clone(), s.files));
                let bytes = &self.progress.bytes;
                strings::progress(
                    &stage,
                    files,
                    (bytes.downloaded(), bytes.total()),
                    self.speed().filter(|speed| *speed > 0),
                )
            }
        }
    }
}

/// How a job ended; `None` if it was stopped.
pub type Ended = (u64, Option<Outcome<String>>);

#[derive(Default)]
pub struct Queue {
    entries: Vec<Entry>,
    waiting: VecDeque<(u64, Job)>,
    /// The one that runs, also while it is being stopped.
    current: Option<u64>,
    last: u64,
}

impl Queue {
    /// The newest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn active(&self) -> usize {
        self.entries.iter().filter(|e| e.active()).count()
    }

    /// Whether a job that is not done yet keeps this game from being started.
    pub fn holds(&self, game: &str) -> bool {
        let mut active = self.entries.iter().filter(|e| e.active());
        active.any(|e| e.holds.as_deref() == Some(game))
    }

    /// Whether nothing runs, not even something that was stopped just now.
    pub fn idle(&self) -> bool {
        self.current.is_none() && self.waiting.is_empty()
    }

    /// Puts it at the end. [`next`](Self::next) starts it when it is its turn.
    pub fn add(&mut self, job: Job) -> u64 {
        self.last += 1;
        self.entries.push(Entry {
            id: self.last,
            title: job.title.clone(),
            holds: job.holds.clone(),
            state: State::Waiting,
            changes: job.changes,
            can_stop: job.can_stop,
            progress: Progress::default(),
            seen: VecDeque::new(),
            running: None,
        });
        self.waiting.push_back((self.last, job));
        self.last
    }

    /// Starts the next job if none runs.
    pub fn next(&mut self) -> Task<Ended> {
        if self.current.is_some() {
            return Task::none();
        }
        let Some((id, job)) = self.waiting.pop_front() else {
            return Task::none();
        };
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return Task::none();
        };
        entry.state = State::Running;
        self.current = Some(id);
        // A task of its own: one that panics must not take the window with it
        let work = tokio::spawn((job.work)(entry.progress.clone()));
        entry.running = Some(work.abort_handle());
        Task::future(async move {
            let outcome = match work.await {
                Ok(outcome) => Some(outcome),
                Err(e) if e.is_cancelled() => None,
                Err(_) => Some(Err(strings::INTERNAL_ERROR.into())),
            };
            (id, outcome)
        })
    }

    /// Notes how a job ended, and returns what it changed.
    pub fn ended(&mut self, (id, outcome): Ended) -> Option<(&Entry, Changed)> {
        self.current.take_if(|current| *current == id);
        let entry = self.entries.iter_mut().find(|e| e.id == id)?;
        entry.running = None;
        entry.state = match outcome {
            Some(Ok(text)) => State::Done(text),
            Some(Err(text)) => State::Failed(text),
            None => State::Stopped,
        };
        Some((&*entry, entry.changes))
    }

    pub fn stop(&mut self, id: u64) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return;
        };
        if !entry.can_stop() {
            return;
        }
        match entry.running.take() {
            Some(running) => running.abort(),
            None => {
                self.waiting.retain(|w| w.0 != id);
                entry.state = State::Stopped;
            }
        }
    }

    /// Stops the downloads. Changes of files that wait are still made: the user
    /// was told that they will be.
    pub fn stop_all(&mut self) {
        let downloads = self.entries.iter().filter(|e| e.can_stop);
        let ids: Vec<u64> = downloads.map(|e| e.id).collect();
        for id in ids {
            self.stop(id);
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id || e.active());
    }

    pub fn clear_ended(&mut self) {
        self.entries.retain(Entry::active);
    }

    /// To be called about twice a second while something runs.
    pub fn look(&mut self, now: Instant) {
        for entry in &mut self.entries {
            if entry.state == State::Running {
                let bytes = entry.progress.bytes.downloaded();
                entry.seen.push_back((now, bytes));
                while entry
                    .seen
                    .front()
                    .is_some_and(|(at, _)| now.duration_since(*at) > Duration::from_secs(4))
                {
                    entry.seen.pop_front();
                }
            }
        }
    }
}
