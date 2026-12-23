//! The terminal and the event loop.

use std::io::{IsTerminal, Stdout, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// The terminal or the system asks us to leave.
    stop: Arc<AtomicBool>,
    interrupt: Arc<AtomicBool>,
}

impl Signals {
    fn watch() -> std::io::Result<Self> {
        let signals = Self::default();
        let interrupt = signals.interrupt.clone();
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            for (kind, flag) in [
                (SignalKind::interrupt(), interrupt),
                (SignalKind::terminate(), signals.stop.clone()),
                (SignalKind::hangup(), signals.stop.clone()),
                (SignalKind::quit(), signals.stop.clone()),
            ] {
                let mut stream = signal(kind)?;
                tokio::spawn(async move {
                    while stream.recv().await.is_some() {
                        flag.store(true, Ordering::SeqCst);
                    }
                });
            }
        }
        #[cfg(not(unix))]
        tokio::spawn(async move {
            while tokio::signal::ctrl_c().await.is_ok() {
                interrupt.store(true, Ordering::SeqCst);
            }
        });
        Ok(signals)
    }

    fn any(&self) -> bool {
        self.stop.load(Ordering::SeqCst) || self.interrupt.load(Ordering::SeqCst)
    }
}

fn discard_input() {
    while matches!(event::poll(Duration::ZERO), Ok(true)) {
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
            if signals.stop.load(Ordering::SeqCst) {
                return (Ok(String::new()), true);
            }
            // Ctrl+C reaches the game as well: it ends, and we stay
            if let Ok(done) = tokio::time::timeout(POLL, child.wait()).await {
                break match done {
                    Ok(status) if status.success() => Ok(format!("{name} exited")),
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
    let mut out = std::io::stdout();
    let _ = write!(out, "\r\nPress Enter to return to rml (Ctrl+C quits). ");
    let _ = out.flush();
    ACTIVE.store(true, Ordering::SeqCst);
    if enable_raw_mode().is_err() {
        return false;
    }
    discard_input();
    while !signals.any() {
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
        if signals.any() {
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
            Ok(mut terminal) => event_loop(&mut terminal, &mut tasks, &mut replies, &signals).await,
            Err(e) => Err(e),
        }
    };
    // A change is finished, not cut in half
    if let Some(mut job) = tasks.running_job() {
        eprintln!("waiting for the running change to finish; Ctrl+C abandons it");
        signals.interrupt.store(false, Ordering::SeqCst);
        loop {
            if tokio::time::timeout(POLL, &mut job).await.is_ok() {
                break;
            }
            if signals.interrupt.load(Ordering::SeqCst) {
                std::process::exit(130);
            }
        }
    }
    if let Err(e) = result {
        crate::cli::fail(format!("terminal: {e}"));
    }
}
