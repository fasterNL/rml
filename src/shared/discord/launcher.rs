//! The card of an open interface while no game runs.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rmlib::extra::discord::{Presence, idle};
use rmlib::extra::profiles::InstanceConfig;

use super::card::{Action, Card, Facts, card};
use super::game::account;
use super::settings::{Opens, Settings, State};
use super::turn::{Turn, open_interface, since};
use super::{lookup, presence};

const GOODBYE: Duration = Duration::from_millis(500);
/// How soon a game is noticed; both cards are up until then.
const TICK: Duration = Duration::from_secs(1);
/// While a game has the card: its end must leave no gap.
const WAIT: Duration = Duration::from_millis(200);
const LOOK: Duration = Duration::from_secs(5);

struct Signals {
    touched: Option<Instant>,
    changed: bool,
    ended: bool,
}

static SIGNALS: Mutex<Signals> = Mutex::new(Signals {
    touched: None,
    changed: false,
    ended: false,
});
static SIGNAL: Condvar = Condvar::new();

fn signals() -> MutexGuard<'static, Signals> {
    SIGNALS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A key was pressed: on Linux nothing else tells that somebody is there.
pub fn touched() {
    signals().touched = Some(Instant::now());
}

pub(super) fn settings_changed() {
    signals().changed = true;
    SIGNAL.notify_all();
}

/// One at a time.
pub struct Launcher(Option<JoinHandle<()>>);

impl Launcher {
    pub fn start() -> Option<Self> {
        let presence = presence()?;
        since();
        touched();
        signals().ended = false;
        open_interface(true);
        let thread = std::thread::Builder::new().name("discord-launcher".into());
        Some(Self(thread.spawn(move || follow(&presence)).ok()))
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        open_interface(false);
        signals().ended = true;
        SIGNAL.notify_all();
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}

fn follow(presence: &Presence) {
    let mut settings = Settings::read();
    let mut read = Instant::now();
    let mut facts = Facts {
        account: account(&InstanceConfig::default()),
        since: Some(since()),
        ..Facts::default()
    };
    let mut profile = None;
    let mut was_taken = false;
    loop {
        let on = settings.is_on(State::Launcher);
        if on && profile.is_none() && settings.look(State::Launcher).opens(&Opens::Profile) {
            profile = Some(ask_profile(facts.account.clone()));
        }
        let taken = on && Turn::is_taken();
        if std::mem::replace(&mut was_taken, taken) && !taken {
            // Whoever played was there
            touched();
        }
        facts.profile = profile.as_ref().and_then(|found| *found.lock().ok()?);
        facts.action = if away(settings.idle) {
            Action::Away
        } else {
            Action::Playing
        };
        let card = card(&settings, State::Launcher, &facts).filter(|_| !taken);
        presence.set(card.map(Card::activity));

        let pause = match (on, taken) {
            (_, true) => WAIT,
            (true, false) => TICK,
            // Only to see that it was switched on elsewhere
            (false, false) => LOOK,
        };
        let waits = |signals: &mut Signals| !signals.ended && !signals.changed;
        let waited = SIGNAL.wait_timeout_while(signals(), pause, waits);
        let (ended, changed) = {
            let mut signals = waited.unwrap_or_else(PoisonError::into_inner).0;
            (signals.ended, std::mem::take(&mut signals.changed))
        };
        if ended {
            break;
        }
        if changed || read.elapsed() >= LOOK {
            settings = Settings::read();
            read = Instant::now();
            let account = account(&InstanceConfig::default());
            if facts.account != account {
                facts.account = account;
                profile = None;
            }
        }
    }
    presence.close(GOODBYE);
}

/// The site may take long to answer: the card does not wait.
fn ask_profile(account: String) -> std::sync::Arc<Mutex<Option<u64>>> {
    let found = std::sync::Arc::new(Mutex::new(None));
    let answer = std::sync::Arc::clone(&found);
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let Ok(runtime) = runtime else { return };
        let id = runtime.block_on(lookup::profile(None, &account));
        if let Ok(mut answer) = answer.lock() {
            *answer = id;
        }
    });
    found
}

fn away(minutes: u32) -> bool {
    let touched = signals().touched.map(|at| at.elapsed());
    let limit = Duration::from_secs(u64::from(minutes) * 60);
    !limit.is_zero() && idle().or(touched).is_some_and(|idle| idle >= limit)
}
