//! The terminal and the event loop.

use std::io::{IsTerminal, Stdout, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::{Hide, Show};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use rmlib::extra::instances::Instances;
use tokio::sync::mpsc;

use super::app::{App, Effect, Outcome};
use super::process::{self, beat, hung_up};
use super::tasks::Tasks;
use super::ui::{Theme, draw};

const POLL: Duration = Duration::from_millis(30);
const TICK: Duration = Duration::from_millis(300);

/// Whether the terminal is in our state and has to be restored.
static ACTIVE: AtomicBool = AtomicBool::new(false);

fn enter() -> std::io::Result<()> {
    ACTIVE.store(true, Ordering::SeqCst);
    enable_raw_mode()?;
    execute!(
        std::io::stdout(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        Hide
    )
}

fn restore() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        let _ = execute!(
            std::io::stdout(),
            DisableBracketedPaste,
            LeaveAlternateScreen,
            Show
        );
        let _ = disable_raw_mode();
    }
}

/// Clears the screen and forgets what was drawn, so the next frame is complete.
/// `Terminal::clear` is not used: it waits for the terminal to report the cursor.
fn repaint(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> std::io::Result<()> {
    execute!(std::io::stdout(), Clear(ClearType::All))?;
    terminal.swap_buffers();
    Ok(())
}

/// Restores the terminal however the function that holds it is left.
struct Screen;

impl Drop for Screen {
    fn drop(&mut self) {
        restore();
    }
}

/// A panic of the interface must leave a usable terminal; one in a background
/// task is reported in the status line and must not be written over the screen.
fn hook_panics() {
    let main = std::thread::current().id();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().id() == main {
            restore();
            previous(info);
        }
    }));
}

#[derive(Clone, Default)]
struct Signals {
    /// The signal that asks us to leave, or 0.
    stop: Arc<AtomicI32>,
    interrupt: Arc<AtomicBool>,
}

impl Signals {
    fn watch() -> std::io::Result<Self> {
        let signals = Self::default();
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut interrupts = signal(SignalKind::interrupt())?;
            let interrupt = signals.interrupt.clone();
            tokio::spawn(async move {
                while interrupts.recv().await.is_some() {
                    interrupt.store(true, Ordering::SeqCst);
                }
            });
            for kind in [
                SignalKind::terminate(),
                SignalKind::hangup(),
                SignalKind::quit(),
            ] {
                let mut stream = signal(kind)?;
                let stop = signals.stop.clone();
                tokio::spawn(async move {
                    while stream.recv().await.is_some() {
                        let _ = stop.compare_exchange(
                            0,
                            kind.as_raw_value(),
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        );
                    }
                });
            }
            process::watch_terminal(signals.stop.clone());
        }
        #[cfg(not(unix))]
        {
            let interrupt = signals.interrupt.clone();
            tokio::spawn(async move {
                while tokio::signal::ctrl_c().await.is_ok() {
                    interrupt.store(true, Ordering::SeqCst);
                }
            });
        }
        Ok(signals)
    }

    fn stopped(&self) -> Option<i32> {
        Some(self.stop.load(Ordering::SeqCst)).filter(|&signal| signal != 0)
    }

    /// The status to end with when a signal ends the interface.
    fn status(&self) -> Option<i32> {
        let interrupted = self.interrupt.load(Ordering::SeqCst).then_some(2);
        self.stopped().or(interrupted).map(|signal| 128 + signal)
    }

    fn any(&self) -> bool {
        self.status().is_some()
    }
}

fn discard_input() {
    // A closed terminal is always readable, and reading it never ends
    while !hung_up() && matches!(event::poll(Duration::ZERO), Ok(true)) {
        if event::read().is_err() {
            break;
        }
    }
}

/// Runs `rml play` on the normal screen, then waits for Enter.
/// Returns what to show, and whether to leave.
async fn play(name: &str, offline: bool, signals: &Signals) -> (Outcome<String>, bool) {
    restore();
    let child = std::env::current_exe().and_then(|exe| {
        let mut command = tokio::process::Command::new(exe);
        command.arg("play");
        if offline {
            command.arg("--offline");
        }
        command.arg("--").arg(name).spawn()
    });
    let outcome = match child {
        Ok(mut child) => loop {
            beat();
            if signals.stopped().is_some() {
                process::terminate(&mut child).await;
                return (Ok(String::new()), true);
            }
            // Ctrl+C reaches the game as well: it ends, and we stay
            if let Ok(done) = tokio::time::timeout(POLL, child.wait()).await {
                break match done {
                    Ok(status) if status.success() => Ok(format!("{name} exited")),
                    // 128 + SIGINT: stopped with Ctrl+C
                    Ok(status) if status.code() == Some(130) => Ok(format!("{name} stopped")),
                    Ok(status) => Err(format!("{name}: {status}; see the logs (4), c")),
                    Err(e) => Err(e.to_string()),
                };
            }
        },
        Err(e) => Err(format!("cannot start rml play: {e}")),
    };
    signals.interrupt.store(false, Ordering::SeqCst);
    let leave = wait_for_enter(signals).await;
    (outcome, leave)
}

/// `true` to leave.
async fn wait_for_enter(signals: &Signals) -> bool {
    ACTIVE.store(true, Ordering::SeqCst);
    if enable_raw_mode().is_err() {
        return false;
    }
    // Before the question: an answer to it must not be thrown away
    discard_input();
    let mut out = std::io::stdout();
    let _ = write!(out, "\r\nPress Enter to return to rml (Ctrl+C quits). ");
    let _ = out.flush();
    while !signals.any() && !hung_up() {
        beat();
        match event::poll(Duration::ZERO) {
            Ok(false) => tokio::time::sleep(POLL).await,
            Ok(true) => match event::read() {
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    if key.code == KeyCode::Char('c')
                        && key.modifiers.contains(KeyModifiers::CONTROL)
                    {
                        return true;
                    }
                    if matches!(key.code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q')) {
                        return false;
                    }
                }
                Ok(_) => {}
                Err(_) => return true,
            },
            Err(_) => return true,
        }
    }
    true
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    tasks: &mut Tasks,
    replies: &mut mpsc::UnboundedReceiver<super::app::Reply>,
    signals: &Signals,
) -> std::io::Result<()> {
    let theme = Theme::from_env();
    let mut app = App::default();
    let mut effects = app.start();
    let mut ticked = Instant::now();
    let mut changed = true;
    loop {
        for effect in std::mem::take(&mut effects) {
            match effect {
                Effect::Quit => return Ok(()),
                Effect::Redraw => {
                    repaint(terminal)?;
                    changed = true;
                }
                Effect::FlushInput => discard_input(),
                Effect::Play { name, offline } => {
                    let (outcome, leave) = play(&name, offline, signals).await;
                    if leave {
                        return Ok(());
                    }
                    enter()?;
                    repaint(terminal)?;
                    effects.extend(app.played(outcome));
                    changed = true;
                }
                effect => tasks.run(effect),
            }
        }
        beat();
        if signals.any() || hung_up() {
            return Ok(());
        }
        if !effects.is_empty() {
            continue;
        }
        if changed {
            let size = terminal.size()?;
            app.size = (size.width, size.height);
            terminal.draw(|frame| draw(frame, &app, theme))?;
            changed = false;
        }
        // Only this thread waits here; the tasks run on others
        if event::poll(POLL)? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    effects.extend(app.on_key(key))
                }
                Event::Paste(text) => app.on_paste(&text),
                Event::Resize(width, height) => app.size = (width, height),
                _ => {}
            }
            changed = true;
        }
        while let Ok(reply) = replies.try_recv() {
            effects.extend(app.on_reply(reply));
            changed = true;
        }
        if ticked.elapsed() >= TICK {
            ticked = Instant::now();
            effects.extend(app.tick());
            changed = true;
        }
    }
}

pub async fn run() {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        crate::cli::fail("rml tui needs a terminal on standard input and output");
    }
    let instances = Instances::load().unwrap_or_else(|e| crate::cli::fail(e));
    let signals = Signals::watch().unwrap_or_else(|e| crate::cli::fail(e));
    let (sender, mut replies) = mpsc::unbounded_channel();
    let mut tasks = Tasks::new(instances, sender);
    hook_panics();

    let result = {
        let _screen = Screen;
        match enter().and_then(|()| Terminal::new(CrosstermBackend::new(std::io::stdout()))) {
            Ok(mut terminal) => {
                let result = event_loop(&mut terminal, &mut tasks, &mut replies, &signals).await;
                // Not dropped: on a closed terminal that panics while reporting
                // that the cursor cannot be shown, which `restore` does anyway
                std::mem::forget(terminal);
                result
            }
            Err(e) => Err(e),
        }
    };
    let hung = hung_up();
    let status = |signals: &Signals| signals.status().or(hung.then_some(129));
    // Asked to leave, or nobody left to tell: the wait is bounded
    let deadline = |signals: &Signals| {
        signals.stopped().map(|signal| {
            let seconds = if signal == 1 || hung { 2 } else { 5 };
            Instant::now() + Duration::from_secs(seconds)
        })
    };
    // A change is finished, not cut in half
    if let Some(mut job) = tasks.running_job() {
        // The terminal may be gone: a failed message must not panic
        let _ = writeln!(
            std::io::stderr(),
            "waiting for the running change to finish; Ctrl+C abandons it"
        );
        signals.interrupt.store(false, Ordering::SeqCst);
        let mut until = deadline(&signals);
        loop {
            beat();
            if tokio::time::timeout(POLL, &mut job).await.is_ok() {
                break;
            }
            until = until.or_else(|| deadline(&signals));
            if signals.interrupt.load(Ordering::SeqCst)
                || until.is_some_and(|until| Instant::now() >= until)
            {
                std::process::exit(status(&signals).unwrap_or(130));
            }
        }
    }
    // Not by returning: the runtime would wait for reads still going on
    if let Some(status) = status(&signals) {
        std::process::exit(status);
    }
    if let Err(e) = result {
        let _ = writeln!(std::io::stderr(), "error: terminal: {e}");
        std::process::exit(1);
    }
}
