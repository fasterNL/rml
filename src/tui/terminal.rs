//! The terminal and the event loop.

use std::io::{IsTerminal, Stdout, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::{Hide, Show};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind,
};
#[cfg(not(unix))]
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use rmlib::core::config::{get_instances_path, path_overrides};
use tokio::sync::mpsc;

#[cfg(not(unix))]
use super::app::Outcome;
use super::app::{App, Effect, Reply, Start, TargetKind, Wanted};
use super::args::{TuiArgs, absolute};
use super::background::BackgroundEffect;
#[cfg(not(unix))]
use super::form::Invocation;
use super::images::{self, Images, Prepared};
use super::probe;
use super::process::{self, beat, hung_up};
use super::tasks::{Tasks, settings};
use super::ui::{Colors, Theme, background_visible, draw};

const POLL: Duration = Duration::from_millis(30);
const TICK: Duration = Duration::from_millis(300);
const ANIMATION_FRAME: Duration = Duration::from_millis(40);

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

#[cfg(not(unix))]
/// Runs `rml` on the normal screen, then waits for Enter.
/// Returns what to show, and whether to leave.
async fn hand_over(
    invocation: &Invocation,
    name: &str,
    signals: &Signals,
) -> (Outcome<String>, bool) {
    restore();
    let child = process::rml(invocation).and_then(|mut command| {
        if invocation.stdin.is_some() {
            command.stdin(std::process::Stdio::piped());
        }
        command.spawn()
    });
    let outcome = match child {
        Ok(mut child) => {
            if let (Some(mut input), Some(line)) = (child.stdin.take(), &invocation.stdin) {
                use tokio::io::AsyncWriteExt;
                let _ = input.write_all(format!("{line}\n").as_bytes()).await;
            }
            loop {
                beat();
                if signals.stopped().is_some() {
                    process::terminate(&mut child).await;
                    return (Ok(String::new()), true);
                }
                // Ctrl+C reaches the child as well: it ends, and we stay
                if let Ok(done) = tokio::time::timeout(POLL, child.wait()).await {
                    break match done {
                        Ok(status) if status.success() => Ok(format!("{name} exited")),
                        // 128 + SIGINT: stopped with Ctrl+C
                        Ok(status) if status.code() == Some(130) => Ok(format!("{name} stopped")),
                        Ok(status) if invocation.args.first().is_some_and(|a| a == "run") => {
                            Err(format!("{name}: {status}; see the logs (6), c"))
                        }
                        Ok(status) => Err(format!("{name}: {status}")),
                        Err(e) => Err(e.to_string()),
                    };
                }
            }
        }
        Err(e) => Err(format!("cannot start rml: {e}")),
    };
    signals.interrupt.store(false, Ordering::SeqCst);
    let leave = wait_for_enter(signals).await;
    (outcome, leave)
}

/// `true` to leave.
#[cfg(not(unix))]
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

/// Everything the event loop listens to and works with.
struct Session {
    tasks: Tasks,
    replies: mpsc::UnboundedReceiver<Reply>,
    images: Images,
    prepared: mpsc::UnboundedReceiver<Prepared>,
    theme: Theme,
    /// The servers that go on, to say so at the end.
    servers: Vec<String>,
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    session: &mut Session,
    start: Start,
    signals: &Signals,
    theme_index: usize,
    background_effect: BackgroundEffect,
) -> std::io::Result<()> {
    let Session {
        tasks,
        replies,
        images,
        prepared,
        theme,
        servers,
    } = session;
    #[cfg(not(feature = "server"))]
    let _ = servers;
    let mut app = App::default();
    app.theme_index = theme_index;
    app.background_effect = background_effect;
    let size = terminal.size()?;
    app.size = (size.width, size.height);
    let mut effects = app.start(start);
    let mut ticked = Instant::now();
    let mut animated = Instant::now();
    let mut changed = true;
    loop {
        #[cfg(feature = "server")]
        servers.clone_from(&app.running_servers());
        for effect in std::mem::take(&mut effects) {
            match effect {
                Effect::Quit => return Ok(()),
                Effect::Redraw => {
                    images.reset();
                    repaint(terminal)?;
                    changed = true;
                }
                Effect::FlushInput => discard_input(),
                #[cfg(unix)]
                Effect::Terminal(invocation, name) => {
                    let (rows, columns) = app.terminal_size();
                    tasks.terminal(invocation, name, (rows.get(), columns.get()));
                }
                #[cfg(not(unix))]
                Effect::Terminal(invocation, name) => {
                    images.reset();
                    let (outcome, leave) = hand_over(&invocation, &name, signals).await;
                    if leave {
                        return Ok(());
                    }
                    enter()?;
                    repaint(terminal)?;
                    effects.extend(app.returned(outcome));
                    changed = true;
                }
                effect => tasks.run(effect),
            }
        }
        effects.extend(app.suggest());
        beat();
        if signals.any() || hung_up() {
            return Ok(());
        }
        if !effects.is_empty() {
            continue;
        }
        if changed {
            let size = terminal.size()?;
            if app.size != (size.width, size.height) {
                effects.extend(app.resized((size.width, size.height)));
            }
            images.switch(app.images_shown(), app.offline);
            let before = images.begin();
            terminal.draw(|frame| draw(frame, &app, *theme, images))?;
            if images.leftovers(&before) {
                // Text does not replace such pictures; a clear screen does
                repaint(terminal)?;
                images.begin();
                terminal.draw(|frame| draw(frame, &app, *theme, images))?;
            }
            images.request();
            changed = false;
        }
        // Only this thread waits here; the tasks run on others
        if event::poll(POLL)? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    #[cfg(feature = "discord")]
                    crate::shared::discord::touched();
                    effects.extend(app.on_key(key))
                }
                Event::Paste(text) => effects.extend(app.on_paste(&text)),
                Event::Resize(width, height) => {
                    effects.extend(app.resized((width, height)));
                    // The terminal moved or dropped them
                    images.reset();
                }
                _ => {}
            }
            changed = true;
        }
        while let Ok(reply) = replies.try_recv() {
            effects.extend(app.on_reply(reply));
            changed = true;
        }

        while let Ok(done) = prepared.try_recv() {
            images.accept(done);
            changed = true;
        }
        if ticked.elapsed() >= TICK {
            ticked = Instant::now();
            effects.extend(app.tick());
            changed = true;
        }
        if background_visible(&app, *theme) && animated.elapsed() >= ANIMATION_FRAME {
            animated = Instant::now();
            app.animation = app.animation.wrapping_add(1);
            changed = true;
        }
    }
}

/// What the arguments ask for.
fn start(args: &TuiArgs) -> Start {
    let named = |kind, name: &Option<String>| Some(Wanted::Named(kind, name.clone()?));
    let missing = path_overrides()
        .instances
        .and_then(|_| get_instances_path().ok())
        .map(PathBuf::from)
        .filter(|dir| !dir.exists());
    Start {
        screen: args.screen.map(Into::into),
        target: named(TargetKind::Instance, &args.instance_name)
            .or_else(|| named(TargetKind::Version, &args.version_id))
            .or_else(|| Some(Wanted::Directory(absolute(args.game_path.clone()?)))),
        query: args.query.clone(),
        offline: args.offline,
        no_images: args.no_images,
        stored: settings::stored_switches(),
        missing,
    }
}

pub async fn run(args: TuiArgs) {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        crate::cli::fail("rml tui needs a terminal on standard input and output");
    }
    args.apply();
    // Told before the screen changes
    if let Err(e) = get_instances_path() {
        crate::cli::fail(e);
    }
    let start = start(&args);
    let env = |name: &str| std::env::var(name).ok();
    let mut theme = Theme::from_env(env);
    let (theme_index, background_effect) = theme.load_theme_config();
    // Pictures are made of colours, and need all of them
    let picker = (!args.no_images && theme.colors == Colors::True).then(|| {
        let answers = probe::ask();
        let kind = images::protocol(answers.as_ref(), env);
        images::picker(kind, answers.as_ref())
    });
    let (pictures, prepared) = mpsc::unbounded_channel();
    let images = Images::new(picker, start.offline || start.stored.offline, pictures);
    let signals = Signals::watch().unwrap_or_else(|e| crate::cli::fail(e));
    let (sender, replies) = mpsc::unbounded_channel();
    let directories = args.game_path.clone().map(absolute).into_iter().collect();
    let mut session = Session {
        tasks: Tasks::new(directories, sender),
        replies,
        images,
        prepared,
        theme,
        servers: Vec::new(),
    };
    hook_panics();
    #[cfg(feature = "discord")]
    let discord = crate::shared::discord::Launcher::start();

    let result = {
        let _screen = Screen;
        match enter().and_then(|()| Terminal::new(CrosstermBackend::new(std::io::stdout()))) {
            Ok(mut terminal) => {
                let result = event_loop(
                    &mut terminal,
                    &mut session,
                    start,
                    &signals,
                    theme_index,
                    background_effect,
                )
                .await;
                session.images.reset();
                // Not dropped: on a closed terminal that panics while reporting
                // that the cursor cannot be shown, which `restore` does anyway
                std::mem::forget(terminal);
                result
            }
            Err(e) => Err(e),
        }
    };
    #[cfg(feature = "discord")]
    drop(discord);
    if !session.servers.is_empty() {
        let names: Vec<String> = session.servers.iter().map(|n| format!("'{n}'")).collect();
        let (what, keeps) = if names.len() == 1 {
            ("server", "keeps")
        } else {
            ("servers", "keep")
        };
        let names = super::text::sanitize(&names.join(", "));
        // The terminal may be gone
        let _ = writeln!(std::io::stderr(), "{what} {names} {keeps} running");
    }
    let hung = hung_up();
    let status = |signals: &Signals| signals.status().or(hung.then_some(129));
    // Asked to leave, or nobody left to tell: the wait is bounded
    let deadline = |signals: &Signals| {
        signals.stopped().map(|signal| {
            let seconds = if signal == 1 || hung { 2 } else { 5 };
            Instant::now() + Duration::from_secs(seconds)
        })
    };
    // A game goes with us, and saves the time played
    if session.tasks.in_terminal()
        && session.tasks.stop_command()
        && let Some(mut job) = session.tasks.running_job()
    {
        while tokio::time::timeout(POLL, &mut job).await.is_err() {
            beat();
        }
    }
    // A change is finished, not cut in half
    if let Some(mut job) = session.tasks.running_job() {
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
                // A command must not go on without us
                if session.tasks.stop_command() {
                    let _ = job.await;
                }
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
