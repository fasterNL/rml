//! Commands that ask questions, in a terminal window of their own.

use crate::shared::command::Invocation;
use crate::shared::{Outcome, error, process};

/// Whether it can be handed over: a terminal may drop what is not an argument.
pub fn takes(invocation: &Invocation) -> bool {
    cfg!(any(windows, all(unix, not(target_os = "macos"))))
        && invocation.env.is_empty()
        && invocation.stdin.is_none()
}

/// Terminals and what comes before the command to run in them.
#[cfg(all(unix, not(target_os = "macos")))]
const TERMINALS: [(&str, &[&str]); 11] = [
    ("xdg-terminal-exec", &[]),
    ("kitty", &["-e"]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("ghostty", &["-e"]),
    ("wezterm", &["start", "--"]),
    ("konsole", &["-e"]),
    ("gnome-terminal", &["--"]),
    ("xfce4-terminal", &["-x"]),
    ("x-terminal-emulator", &["-e"]),
    ("xterm", &["-e"]),
];

/// Keeps the window open until what the command said was read.
#[cfg(all(unix, not(target_os = "macos")))]
const SCRIPT: &str = r#""$@"; printf '\nPress Enter to close '; read -r _"#;

#[cfg(all(unix, not(target_os = "macos")))]
fn words(command: &std::process::Command) -> Vec<std::ffi::OsString> {
    let mut words: Vec<std::ffi::OsString> =
        ["sh", "-c", SCRIPT, "sh", "env"].map(Into::into).to_vec();
    // Some terminals run it in a process that does not have our variables
    for (name, value) in command.get_envs() {
        if let Some(value) = value {
            let mut word = name.to_os_string();
            word.push("=");
            word.push(value);
            words.push(word);
        }
    }
    words.push(command.get_program().to_os_string());
    words.extend(command.get_args().map(Into::into));
    words
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn open(invocation: &Invocation) -> Outcome<()> {
    use std::process::{Command, Stdio};
    let mut child = process::rml(invocation).map_err(error)?;
    // Only for output that is read by us
    child.env_remove(crate::cli::commands::versions::install::TUI_PROGRESS);
    let words = words(child.as_std());
    let own = std::env::var("TERMINAL").unwrap_or_default();
    let own = Some(own.trim()).filter(|t| !t.is_empty());
    let known = |name: &str| {
        let base = name.rsplit('/').next().unwrap_or(name);
        let found = TERMINALS.iter().find(|t| t.0 == base);
        found.map_or(&["-e"][..], |t| t.1)
    };
    let own = own.map(|name| (name, known(name)));
    for (name, before) in own.into_iter().chain(TERMINALS) {
        let mut command = Command::new(name);
        command.args(before).args(&words);
        command.stdin(Stdio::null());
        command.stdout(Stdio::null()).stderr(Stdio::null());
        match command.spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(error(e)),
        }
    }
    Err(crate::gui::strings::commands::no_terminal().into())
}

#[cfg(windows)]
pub fn open(invocation: &Invocation) -> Outcome<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let args = ["terminal", "--"].map(Into::into);
    let args = args.into_iter().chain(invocation.args.iter().cloned());
    let mut child = process::rml(&Invocation::new(args)).map_err(error)?;
    child.env_remove(crate::cli::commands::versions::install::TUI_PROGRESS);
    let command = child.as_std_mut().creation_flags(CREATE_NEW_CONSOLE);
    command.stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(drop).map_err(error)
}

/// `rml terminal`, run in the new console. The command is given that console: by
/// itself it would have the input and output of the window. Returns its code.
#[cfg(windows)]
pub fn run(args: &[std::ffi::OsString]) -> std::io::Result<i32> {
    use tokio::signal::windows::{ctrl_break, ctrl_c};
    // Ctrl+C ends the command and not us, or the console would close
    let _heard = (ctrl_c()?, ctrl_break()?);
    let console = |name| std::fs::File::options().read(true).write(true).open(name);
    let mut command = std::process::Command::new(std::env::current_exe()?);
    keep_open(command.args(args), console("CONIN$")?, console("CONOUT$")?)
}

/// Runs the command and waits until what it said was read.
#[cfg(windows)]
fn keep_open(
    command: &mut std::process::Command,
    input: std::fs::File,
    mut output: std::fs::File,
) -> std::io::Result<i32> {
    use std::io::{BufRead, Write};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{GetConsoleMode, SetConsoleMode};
    let mut mode = 0;
    // SAFETY: the handle is open, and `mode` is written before it is used
    let known = unsafe { GetConsoleMode(input.as_raw_handle(), &mut mode) } != 0;
    command.stdin(input.try_clone()?);
    command
        .stdout(output.try_clone()?)
        .stderr(output.try_clone()?);
    let status = command.status()?;
    // Stopped at a password, a command leaves the console without whole lines
    if known {
        // SAFETY: the same handle, still open
        unsafe { SetConsoleMode(input.as_raw_handle(), mode) };
    }
    write!(output, "\nPress Enter to close ")?;
    // As bytes: what is typed there need not be UTF-8
    let (mut input, mut line) = (std::io::BufReader::new(input), Vec::new());
    // Ctrl+C ends a read, but not the line
    while !line.ends_with(b"\n") {
        input.read_until(b'\n', &mut line)?;
    }
    Ok(status.code().unwrap_or(1))
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub fn open(_: &Invocation) -> Outcome<()> {
    Err(crate::gui::strings::commands::needs_terminal().into())
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn the_command_stays_one_word_for_each_argument() {
        let mut command = std::process::Command::new("printf");
        command
            .args(["%s|", "a b", "$(id)", "'"])
            .env("KEPT", "x y");
        let words = words(&command);
        let mut run = std::process::Command::new(&words[0]);
        run.args(&words[1..]).stdin(std::process::Stdio::null());
        let out = run.output().unwrap().stdout;
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("a b|$(id)|'|"), "{out}");
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_console_waits_for_enter_and_keeps_the_code() {
        let root = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = root.path().join(name);
            std::fs::write(&path, text).unwrap();
            let mut options = std::fs::File::options();
            options.read(true).write(true).open(path).unwrap()
        };
        let mut command = std::process::Command::new("cmd");
        command.args(["/c", "echo asked& exit 3"]);
        let (input, output) = (file("input", "\r\n"), file("output", ""));
        assert_eq!(keep_open(&mut command, input, output).unwrap(), 3);
        let said = std::fs::read_to_string(root.path().join("output")).unwrap();
        assert_eq!(said, "asked\r\n\nPress Enter to close ");
    }

    #[test]
    fn the_command_reaches_the_console_whole() {
        use crate::cli::{Cli, commands::Commands};
        let words = ["server", "adopt", "--ram=2G", "--", "-my server"];
        let args = ["rml", "terminal", "--"].into_iter().chain(words);
        let cli = <Cli as clap::Parser>::parse_from(args);
        let Some(Commands::Terminal { command }) = cli.command else {
            panic!("another command");
        };
        assert_eq!(command, words);
    }
}
