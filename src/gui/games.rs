//! Games started from here. Each is a child `rml run`, as in the terminal
//! interface: it installs what is missing, notes the time played and ends the
//! game when it is asked to.

#[cfg(feature = "discord")]
use std::time::Duration;
use std::time::Instant;

use iced::Task;
use iced::futures::channel::mpsc;
use iced::futures::{FutureExt, StreamExt};
use rmlib::extra::instances::{Instances, Loader, PlayEvent, PlayOptions};
use tokio::sync::watch;

use super::strings;
use super::tasks::{Changed, Job, Progress};
use super::widgets::console::Log;
use crate::shared::command::{Invocation, run};
#[cfg(feature = "discord")]
use crate::shared::discord;
use crate::shared::text::{Masker, clean};
use crate::shared::{Outcome, error};

/// How long the game has until its own card is up in Discord.
#[cfg(feature = "discord")]
const HANDOVER: Duration = Duration::from_secs(3);

/// What to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    /// Tells it from all others; there is one game for each at a time.
    pub key: String,
    pub title: String,
    pub subtitle: String,
    /// Installed and checked first, as an instance.
    instance: Option<String>,
    args: Vec<String>,
}

impl Spec {
    pub fn instance(name: &str, subtitle: String, offline: bool) -> Self {
        let mut args = vec!["run".into(), "--instance-name".into(), name.to_string()];
        if offline {
            args.push("--offline".into());
        }
        Self {
            key: Self::instance_key(name),
            title: clean(name),
            subtitle,
            // Offline nothing is installed
            instance: (!offline).then(|| name.to_string()),
            args,
        }
    }

    pub fn instance_key(name: &str) -> String {
        format!("instance {name}")
    }

    /// `rml run` with choices of the user. `prepare` names an instance to be
    /// installed and checked first.
    pub fn custom(
        key: String,
        title: String,
        subtitle: String,
        prepare: Option<String>,
        args: Vec<String>,
    ) -> Self {
        Self {
            key,
            title,
            subtitle,
            instance: prepare,
            args,
        }
    }

    /// The same with more options of `rml run`.
    pub fn with(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        // Before what ends the options
        let at = self.args.iter().position(|a| a == "--");
        let at = at.unwrap_or(self.args.len());
        self.args.splice(at..at, args.into_iter().map(Into::into));
        self
    }

    /// Nothing is fetched or renewed for this start.
    pub fn go_offline(&mut self) {
        if !self.args.iter().any(|a| a == "--offline") {
            *self = self.clone().with(["--offline"]);
        }
        self.instance = None;
    }

    #[cfg(test)]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// An installed version, played in the usual game directory.
    pub fn version(id: &str) -> Self {
        Self {
            key: Self::version_key(id),
            title: strings::minecraft(&clean(id)),
            subtitle: String::new(),
            instance: None,
            args: vec!["run".into(), "--".into(), id.to_string()],
        }
    }

    pub fn version_key(id: &str) -> String {
        format!("version {id}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The job with this number has to be done first.
    Preparing(u64),
    Running,
    Stopping,
    /// With what went wrong.
    Ended(Outcome<()>),
}

#[derive(Debug)]
pub struct Game {
    pub spec: Spec,
    pub state: State,
    pub log: Log,
    pub since: Option<Instant>,
    /// The last moment it ran.
    pub until: Option<Instant>,
    /// Told from an earlier start of the same thing.
    run: u64,
    stop: Option<watch::Sender<bool>>,
}

impl Game {
    pub fn active(&self) -> bool {
        !matches!(self.state, State::Ended(_))
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Printed(u64, Vec<String>),
    Ended(u64, Outcome<String>),
}

#[derive(Default)]
pub struct Games {
    list: Vec<Game>,
    last: u64,
    /// Started in the place of `rml`.
    #[cfg(test)]
    pub program: Option<(&'static str, Vec<String>)>,
}

impl Games {
    pub fn get(&self, key: &str) -> Option<&Game> {
        self.list.iter().find(|g| g.spec.key == key)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Game> {
        self.list.iter_mut().find(|g| g.spec.key == key)
    }

    /// The game of this start, unless there was another since.
    pub fn key_of(&self, run: u64) -> Option<String> {
        let game = self.list.iter().find(|g| g.run == run)?;
        Some(game.spec.key.clone())
    }

    /// Whether it runs or is about to.
    pub fn is_active(&self, key: &str) -> bool {
        self.get(key).is_some_and(Game::active)
    }

    pub fn active(&self) -> impl Iterator<Item = &Game> {
        self.list.iter().filter(|g| g.active())
    }

    /// Takes up a game that waits for the job `after`, or can start at once.
    pub fn add(&mut self, spec: Spec, after: Option<u64>) {
        self.list.retain(|g| g.spec.key != spec.key);
        self.last += 1;
        self.list.push(Game {
            spec,
            state: after.map_or(State::Running, State::Preparing),
            log: Log::default(),
            since: None,
            until: None,
            run: self.last,
            stop: None,
        });
    }

    /// The games that waited for this job.
    pub fn prepared(&mut self, job: u64, done: &super::tasks::State) -> Vec<String> {
        let mut ready = Vec::new();
        for game in &mut self.list {
            if game.state != State::Preparing(job) {
                continue;
            }
            match done {
                super::tasks::State::Done(_) => ready.push(game.spec.key.clone()),
                super::tasks::State::Failed(e) => game.state = State::Ended(Err(e.clone())),
                _ => game.state = State::Ended(Ok(())),
            }
        }
        ready
    }

    pub fn start(&mut self, key: &str, now: Instant) -> Task<Event> {
        #[cfg(test)]
        let program = self.program.clone();
        let Some(game) = self.get_mut(key) else {
            return Task::none();
        };
        let (stop, stopped) = watch::channel(false);
        game.stop = Some(stop);
        game.state = State::Running;
        game.since = Some(now);
        let run_id = game.run;
        let invocation = Invocation::new(&game.spec.args);
        let events = async move {
            let (sender, events) = mpsc::unbounded();
            tokio::spawn(async move {
                let mut masker = Masker::default();
                let show = |lines: Vec<String>| {
                    let lines = masker.clean(&lines);
                    let _ = sender.unbounded_send(Event::Printed(run_id, lines));
                };
                #[cfg(test)]
                let outcome = match program {
                    Some((name, args)) => {
                        let mut command = tokio::process::Command::new(name);
                        command.args(args);
                        crate::shared::command::run_as(command, &invocation, stopped, show).await
                    }
                    None => run(&invocation, stopped, show).await,
                };
                #[cfg(not(test))]
                let outcome = run(&invocation, stopped, show).await;
                let _ = sender.unbounded_send(Event::Ended(run_id, outcome));
            });
            events
        };
        Task::stream(events.into_stream().flatten())
    }

    /// Notes what a game did, and returns it if that was its end.
    pub fn accept(&mut self, event: Event, now: Instant) -> Option<&Game> {
        let run = match &event {
            Event::Printed(run, _) | Event::Ended(run, _) => *run,
        };
        let game = self.list.iter_mut().find(|g| g.run == run)?;
        match event {
            Event::Printed(_, lines) => {
                game.log.extend(lines);
                None
            }
            Event::Ended(_, outcome) => {
                let asked = game.state == State::Stopping;
                game.state = State::Ended(match outcome {
                    Err(e) if !asked => Err(e),
                    _ => Ok(()),
                });
                game.until = Some(now);
                game.stop = None;
                Some(game)
            }
        }
    }

    /// Asks a running game to end. One that is being prepared is stopped with its
    /// job, whose number is returned.
    pub fn stop(&mut self, key: &str) -> Option<u64> {
        let game = self.get_mut(key)?;
        match game.state {
            State::Preparing(job) => return Some(job),
            State::Running => {
                if let Some(stop) = &game.stop {
                    let _ = stop.send(true);
                }
                game.state = State::Stopping;
            }
            State::Stopping | State::Ended(_) => {}
        }
        None
    }
}

/// What has to be done before the game can start.
pub fn preparation(
    spec: &Spec,
    instances: impl FnOnce() -> Outcome<Instances> + Send + 'static,
    tested: bool,
) -> Option<Job> {
    let name = spec.instance.clone()?;
    let title = strings::preparing(&spec.title);
    #[cfg(not(feature = "discord"))]
    let _ = tested;
    Some(Job::online(
        title,
        Changed::Library,
        move |progress| async move {
            progress.stage(strings::stage_account());
            let instances = tokio::task::spawn_blocking(instances)
                .await
                .map_err(error)??;
            let events = progress.clone();
            let options = PlayOptions::default();
            #[cfg(feature = "discord")]
            let discord = match instances.get(&name) {
                Ok(instance) if !tested => {
                    discord::Game::of_instance(&instance, &options.overrides, false)
                }
                _ => None,
            };
            let prepared = instances.prepare(&name, &options, |event| {
                #[cfg(feature = "discord")]
                if let Some(discord) = &discord {
                    discord.event(&event);
                }
                report(&events, event);
            });
            let prepared = progress.bytes.track(prepared).await;
            #[cfg(feature = "discord")]
            if let Some(discord) = discord {
                discord.close_later(if prepared.is_ok() {
                    HANDOVER
                } else {
                    Duration::ZERO
                });
            }
            prepared.map_err(error)?;
            Ok(String::new())
        },
    ))
}

pub(super) fn report(progress: &Progress, event: PlayEvent) {
    match event {
        PlayEvent::ResolvingLoader(_) => progress.stage(strings::stage_loader_find()),
        PlayEvent::InstallingMinecraft { version } => {
            progress.stage(strings::minecraft(&clean(&version)));
        }
        PlayEvent::InstallingLoader { loader, version } => {
            progress.stage(strings::installing_loader(loader.id(), &clean(&version)));
            // Its installer is a program that would go on without us
            progress.whole(matches!(loader, Loader::NeoForge | Loader::Forge));
        }
        PlayEvent::InstallingJava { major } => {
            // Steps follow each other: the installer of the loader has ended
            progress.whole(false);
            progress.stage(strings::installing_java(major));
        }
        PlayEvent::Install(event) => progress.install(event),
        _ => {}
    }
}
