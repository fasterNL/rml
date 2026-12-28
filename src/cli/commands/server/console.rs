use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::server::{ServerClient, ServerError};

/// How long to look for what a command answers.
const ANSWER_TIME: Duration = Duration::from_secs(2);
/// An answer of several lines comes without longer pauses.
const PAUSE: Duration = Duration::from_millis(300);

#[derive(Args, Debug)]
pub struct SendArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        allow_hyphen_values = true,
        help = "The command, in quotes if it has spaces, e.g. \"say hello\""
    )]
    pub command: String,
}

#[derive(Args, Debug)]
pub struct ConsoleArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        long,
        value_name = "NUMBER",
        default_value_t = 50,
        help = "How many earlier lines to show"
    )]
    pub lines: usize,
}

pub fn send(args: SendArgs) {
    let client = connect(&args.name);
    let cursor = client
        .send(&args.command)
        .unwrap_or_else(|e| super::fail(e));
    let own = format!("> {}", args.command);
    follow_answer(&client, cursor, &|line| line == own);
}

fn connect(name: &str) -> ServerClient {
    super::servers()
        .connect(name)
        .unwrap_or_else(|e| super::fail(e))
}

/// Prints what comes after `cursor` until nothing more does.
pub(super) fn follow_answer(client: &ServerClient, mut cursor: u64, hidden: &dyn Fn(&str) -> bool) {
    let start = Instant::now();
    let mut wait = ANSWER_TIME;
    while start.elapsed() < ANSWER_TIME {
        // The server may have ended: the command was sent all the same
        let Ok(found) = client.lines(cursor, wait) else {
            return;
        };
        cursor = found.next;
        let ended = found.lines.is_empty() || !found.state.is_active();
        for line in found.lines.iter().filter(|line| !hidden(line)) {
            println!("{}", super::shown(line));
            wait = PAUSE;
        }
        if ended {
            return;
        }
    }
}

/// Commands typed here: the terminal showed them already.
#[derive(Default)]
struct Typed(Mutex<Vec<String>>);

impl Typed {
    fn add(&self, line: &str) {
        let mut typed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        typed.push(format!("> {line}"));
    }

    fn take(&self, line: &str) -> bool {
        let mut typed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = typed.iter().position(|own| own == line);
        found.map(|at| typed.remove(at)).is_some()
    }
}

/// `Ctrl+C` and the end of the input only end this process: the server is in
/// another session.
pub fn handle(args: ConsoleArgs) {
    let client = connect(&args.name);
    let mut cursor = show_earlier(&client, args.lines);
    let typed = Arc::new(Typed::default());
    let (closed, sent) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    std::thread::spawn({
        let (client, typed) = (client.clone(), Arc::clone(&typed));
        let (closed, sent) = (Arc::clone(&closed), Arc::clone(&sent));
        move || {
            read_commands(&client, &typed, &sent);
            closed.store(true, Ordering::SeqCst);
        }
    });
    loop {
        if closed.load(Ordering::SeqCst) {
            // What was sent last may still be answered
            if sent.load(Ordering::SeqCst) {
                follow_answer(&client, cursor, &|line| typed.take(line));
            }
            return;
        }
        let found = match client.lines(cursor, Duration::from_millis(500)) {
            Ok(found) => found,
            Err(ServerError::NotRunning(_)) => return ended(&args.name),
            Err(e) => super::fail(e),
        };
        if found.skipped > 0 {
            super::warn(format!("{} lines were too fast to show", found.skipped));
        }
        cursor = found.next;
        for line in found.lines.iter().filter(|line| !typed.take(line)) {
            println!("{}", super::shown(line));
        }
        if found.lines.is_empty() && !found.state.is_active() {
            return ended(&args.name);
        }
    }
}

fn ended(name: &str) {
    let status = super::servers().status(name);
    let state = status.map_or_else(
        |e| super::shown(&e.to_string()),
        |status| super::state_text(&status),
    );
    eprintln!(
        "{}: '{name}' {state}",
        musutils::types::Status::Inf.for_stderr()
    );
}

/// The last lines, and the cursor after them.
fn show_earlier(client: &ServerClient, count: usize) -> u64 {
    let mut lines = Vec::new();
    let mut cursor = 0;
    loop {
        let found = client
            .lines(cursor, Duration::ZERO)
            .unwrap_or_else(|e| super::fail(e));
        cursor = found.next;
        if found.lines.is_empty() {
            break;
        }
        lines.extend(found.lines);
    }
    for line in &lines[lines.len().saturating_sub(count)..] {
        println!("{}", super::shown(line));
    }
    cursor
}

fn read_commands(client: &ServerClient, typed: &Typed, sent: &AtomicBool) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        typed.add(line);
        match client.send(line) {
            Ok(_) => sent.store(true, Ordering::SeqCst),
            Err(e) => {
                typed.take(&format!("> {line}"));
                super::warn(super::shown(&e.to_string()));
            }
        }
    }
}
