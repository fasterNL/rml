//! `rml discord` and the activity of a game, through the binary. Discord and Java are
//! pretended; every run gets its own home directory and its own channel, so that
//! nothing reaches the Discord of whoever runs this.
#![cfg(feature = "discord")]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

struct Home {
    root: TempDir,
    pipe: PathBuf,
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = TempDir::new().unwrap();
        let name = format!(
            "rml-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let pipe = if cfg!(windows) {
            PathBuf::from(format!(r"\\.\pipe\{name}"))
        } else {
            root.path().join(name)
        };
        Self { root, pipe }
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command
            .current_dir(root)
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("APPDATA", root.join("config"))
            .env("LOCALAPPDATA", root.join("config"))
            .env("RML_DISCORD_APP_ID", "42")
            .env("RML_DISCORD_PIPE", &self.pipe)
            .args(args)
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    /// A version `test`, an instance `Fun` of it, and a Java that prints `lines` and
    /// goes on for so many seconds.
    fn game(&self, lines: &[&str], seconds: u32) -> String {
        self.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
        self.write(
            "rml/versions/test/test.json",
            r#"{"id":"test","type":"snapshot","mainClass":"Main","assetIndex":{"id":"test"},
                "libraries":[],
                "downloads":{"client":{"url":"http://127.0.0.1:9/client"}},
                "javaVersion":{"component":"java-runtime-test","majorVersion":99}}"#,
        );
        self.write("rml/versions/test/test.jar", "client");
        let java = self.java(lines, seconds);
        let create = ["instance", "create", "Fun", "--version", "test"];
        self.run(&[&create[..], &["--java", &java]].concat(), 0);
        // Whoever runs the tests may be away
        self.run(&["discord", "set", "idle", "0"], 0);
        java
    }

    #[cfg(windows)]
    fn java(&self, lines: &[&str], seconds: u32) -> String {
        let lines: String = lines.iter().map(|l| format!("echo {l}\r\n")).collect();
        let wait = format!("ping -n {} 127.0.0.1 >nul", seconds + 1);
        let java = self.write("java.bat", &format!("@echo off\r\n{lines}{wait}\r\n"));
        java.to_str().unwrap().to_string()
    }

    #[cfg(unix)]
    fn java(&self, lines: &[&str], seconds: u32) -> String {
        use std::os::unix::fs::PermissionsExt;
        let lines: String = lines.iter().map(|l| format!("echo '{l}'\n")).collect();
        let java = self.write("java", &format!("#!/bin/sh\n{lines}sleep {seconds}\n"));
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        java.to_str().unwrap().to_string()
    }
}

/// One connection to a pretended Discord. The frames it gets, or nothing if it hangs.
struct Discord(Receiver<(u32, Value)>);

impl Discord {
    fn open(home: &Home, answers: bool) -> Self {
        let (sender, frames) = channel();
        let (ready, listening) = channel();
        let pipe = home.pipe.clone();
        std::thread::spawn(move || {
            let mut stream = accept(&pipe, || ready.send(()).unwrap());
            if !answers {
                std::thread::sleep(Duration::from_secs(60));
            }
            while let Some((kind, data)) = read(&mut stream) {
                if kind == 0 {
                    let ready = json!({"cmd": "DISPATCH", "evt": "READY"}).to_string();
                    let mut answer = 1u32.to_le_bytes().to_vec();
                    answer.extend((ready.len() as u32).to_le_bytes());
                    answer.extend(ready.as_bytes());
                    stream.write_all(&answer).unwrap();
                }
                let _ = sender.send((kind, data));
            }
        });
        listening.recv().unwrap();
        Self(frames)
    }

    /// Everything until the connection ends, without the greeting and the pings.
    fn activities(self) -> Vec<Value> {
        let frames = self.0.iter().filter(|(kind, _)| *kind == 1);
        frames
            .map(|(_, mut data)| data["args"]["activity"].take())
            .collect()
    }
}

fn read(stream: &mut impl Read) -> Option<(u32, Value)> {
    let mut number = [0; 4];
    stream.read_exact(&mut number).ok()?;
    let kind = u32::from_le_bytes(number);
    stream.read_exact(&mut number).ok()?;
    let mut data = vec![0; u32::from_le_bytes(number) as usize];
    stream.read_exact(&mut data).ok()?;
    Some((kind, serde_json::from_slice(&data).unwrap()))
}

#[cfg(unix)]
fn accept(pipe: &Path, ready: impl FnOnce()) -> impl Read + Write {
    let listener = std::os::unix::net::UnixListener::bind(pipe).unwrap();
    ready();
    listener.accept().unwrap().0
}

#[cfg(windows)]
fn accept(pipe: &Path, ready: impl FnOnce()) -> impl Read + Write {
    use tokio::net::windows::named_pipe::ServerOptions;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(async {
        let server = ServerOptions::new().create(pipe).unwrap();
        ready();
        server.connect().await.unwrap();
        server
    });
    Pipe { server, runtime }
}

#[cfg(windows)]
struct Pipe {
    server: tokio::net::windows::named_pipe::NamedPipeServer,
    runtime: tokio::runtime::Runtime,
}

#[cfg(windows)]
impl Read for Pipe {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = tokio::io::AsyncReadExt::read(&mut self.server, buffer);
        self.runtime.block_on(read)
    }
}

#[cfg(windows)]
impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let write = tokio::io::AsyncWriteExt::write(&mut self.server, bytes);
        self.runtime.block_on(write)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

const SERVER: &str = "[12:00:01] [Render thread/INFO]: Connecting to play.example.org, 25565";
const WORLD: &str =
    "[12:00:01] [Server thread/INFO]: Starting integrated minecraft server version test";

fn text(output: &[u8]) -> String {
    String::from_utf8(output.to_vec()).unwrap()
}

fn lines(activity: &Value) -> (&str, &str) {
    let line = |key: &str| activity[key].as_str().unwrap_or("-");
    (line("details"), line("state"))
}

#[test]
fn states_are_switched_and_say_what_is_shown_instead() {
    let home = Home::new();
    let run = |args: &[&str]| text(&home.run(&[&["discord"], args].concat(), 0).stdout);
    let show = || -> Value { serde_json::from_str(&run(&["show", "-j"])).unwrap() };
    assert_eq!(show()["enabled"], false);
    assert_eq!(show()["hide_address"], false);
    run(&["enable"]);
    let said = run(&["disable", "multiplayer"]);
    assert!(said.contains("singleplayer is shown instead"), "{said}");
    let said = run(&["disable", "singleplayer"]);
    assert!(said.contains("launcher is shown instead"), "{said}");
    let shown = show();
    assert_eq!(shown["enabled"], true);
    assert_eq!(shown["states"]["multiplayer"]["on"], false);
    assert_eq!(shown["states"]["multiplayer"]["shown_as"], "launcher");
    assert_eq!(shown["states"]["install"]["shown_as"], "install");
    let shown = run(&["show"]);
    let wanted = "multiplayer: off, launcher is shown instead";
    assert!(shown.contains(wanted), "{shown}");
    let drawn = run(&["preview", "multiplayer"]);
    assert!(drawn.contains("play.example.org (3 of 20)"), "{drawn}");
    assert!(drawn.contains("launcher is shown instead"), "{drawn}");
    let said = run(&["disable", "launcher"]);
    assert!(said.contains("nothing is shown instead"), "{said}");
    run(&["disable"]);
    assert_eq!(show()["enabled"], false);
    run(&["enable"]);
    assert_eq!(show()["states"]["launcher"]["shown_as"], Value::Null);
    home.run(&["discord", "enable", "lobby"], 2);
    home.run(&["discord", "on"], 2);
}

#[test]
fn a_state_is_edited_and_put_back() {
    let home = Home::new();
    let edit = |args: &[&str], code| {
        let args = [&["discord", "edit"], args].concat();
        let output = home.run(&args, code);
        text(&[output.stdout, output.stderr].concat())
    };
    let show = || -> Value {
        let shown = home.run(&["discord", "show", "-j"], 0);
        serde_json::from_slice(&shown.stdout).unwrap()
    };
    let site = ["--button1", "Our site", "https://example.org"];
    edit(
        &[&["multiplayer", "--line2", "- {server}"], &site[..]].concat(),
        0,
    );
    edit(&["launcher", "--line2", "none", "--button1", "none"], 0);
    edit(
        &["singleplayer", "--time", "false", "--large", "launcher"],
        0,
    );
    let shown = show();
    let of = |state: &str| shown["states"][state].clone();
    assert_eq!(of("multiplayer")["line2"], "- {server}");
    let button = json!({"text": "Our site", "opens": "https://example.org"});
    assert_eq!(of("multiplayer")["button1"], button);
    assert_eq!(of("launcher")["line2"], Value::Null);
    assert_eq!(of("launcher")["button1"], Value::Null);
    assert_eq!(of("singleplayer")["time"], false);
    assert_eq!(of("singleplayer")["changed"], json!(["large", "time"]));
    let refused = edit(&["singleplayer", "--line1", "{server}"], 1);
    assert!(
        refused.contains("{server} is only for multiplayer"),
        "{refused}"
    );
    let refused = edit(&["launcher"], 1);
    assert!(refused.contains("nothing to change"), "{refused}");
    edit(&["install", "--line1", "Hi", "--large", "biome"], 1);
    assert_eq!(show(), shown);
    edit(&["multiplayer", "--unset", "line2,button1"], 0);
    assert_eq!(show()["states"]["multiplayer"]["changed"], json!([]));
    edit(&["singleplayer", "--unset", "all", "--line1", "Hi"], 0);
    assert_eq!(
        show()["states"]["singleplayer"]["changed"],
        json!(["line1"])
    );
    let set = |args: &[&str], code| home.run(&[&["discord"], args].concat(), code);
    set(&["set", "hide-address", "true"], 0);
    set(&["set", "idle", "0"], 0);
    assert_eq!(show()["hide_address"], true);
    assert_eq!(show()["idle"], 0);
    let drawn = text(&set(&["preview"], 0).stdout);
    assert!(drawn.contains("hidden server"), "{drawn}");
    set(&["unset", "hide-address"], 0);
    assert_eq!(show()["hide_address"], false);
    set(&["set", "idle", "soon"], 1);
}

#[test]
fn it_says_why_nothing_is_to_be_seen() {
    let home = Home::new();
    let run = |id: &str, args: &[&str]| {
        let mut command = home.command(args);
        let output = command.env("RML_DISCORD_APP_ID", id).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        text(&output.stderr)
    };
    let why = run("", &["discord", "show"]);
    for wanted in [
        "rml discord enable",
        "no Discord application",
        "not running",
    ] {
        assert!(why.contains(wanted), "{why}");
    }
    let why = run("rml", &["discord", "enable"]);
    assert!(why.contains("RML_DISCORD_APP_ID"), "{why}");
    let _discord = Discord::open(&home, true);
    assert_eq!(run("42", &["discord", "show"]), "");
}

#[test]
fn a_game_is_shown_from_its_start_to_its_end() {
    let home = Home::new();
    home.game(&[SERVER], 7);
    home.run(&["discord", "enable"], 0);
    let discord = Discord::open(&home, true);
    let before = now();
    let output = home.run(&["run", "Fun", "--offline"], 0);
    let played = text(&output.stdout);
    assert!(played.contains("Connecting to"), "{played}");
    let shown = discord.activities();
    let (last, shown) = shown.split_last().unwrap();
    assert!(last.is_null(), "taken away");
    assert_eq!(lines(&shown[0]), ("Fun, test", "Loading"));
    let picture = &shown[0]["assets"]["large_image"];
    assert_eq!(picture, "minecraft-snapshot");
    let server = shown.last().unwrap();
    assert_eq!(lines(server), ("Fun, test", "play.example.org"));
    let icon = "https://api.mcsrvstat.us/icon/play.example.org";
    assert_eq!(server["assets"]["large_image"], icon);
    let join = "https://apponela.github.io/rml-landing/#address=play.example.org&version=test";
    assert_eq!(
        server["buttons"][1],
        json!({"label": "Join Server", "url": join})
    );
    for activity in shown {
        let start = &activity["timestamps"]["start"];
        assert_eq!(*start, shown[0]["timestamps"]["start"]);
        let start = seconds(start);
        assert!((before..=now()).contains(&start), "{start}");
    }
}

/// Discord takes both seconds and milliseconds.
fn seconds(start: &Value) -> u64 {
    let start = start.as_u64().unwrap();
    if start > 100_000_000_000 {
        start / 1000
    } else {
        start
    }
}

fn now() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs()
}

#[test]
fn the_server_goes_nowhere_when_its_state_is_off_and_the_address_hidden() {
    let home = Home::new();
    home.game(&[SERVER], 7);
    home.run(&["discord", "enable"], 0);
    home.run(&["discord", "disable", "multiplayer"], 0);
    home.run(&["discord", "set", "hide-address", "true"], 0);
    let discord = Discord::open(&home, true);
    home.run(&["run", "Fun", "--offline"], 0);
    let shown = discord.activities();
    assert!(!format!("{shown:?}").contains("play.example"), "{shown:?}");
    let server = &shown[shown.len() - 2];
    assert_eq!(lines(server), ("Fun, test", "World \"Minecraft Server\""));
}

#[test]
fn the_clock_of_the_interface_goes_on_and_gets_its_card_back() {
    let home = Home::new();
    home.game(&["hello"], 8);
    home.run(&["discord", "enable"], 0);
    let lock = home.root.path().join("config/rml/discord.lock");
    let is_taken = || {
        let file = std::fs::File::options().write(true).open(&lock);
        file.is_ok_and(|file| file.try_lock().is_err())
    };
    for (given, is_kept) in [(now() - 5000, true), (now() + 5000, false)] {
        let discord = Discord::open(&home, true);
        let mut game = home.command(&["run", "Fun", "--offline"]);
        game.env("RML_DISCORD_SINCE", given.to_string());
        let mut game = game.stdout(Stdio::null()).spawn().unwrap();
        let next = || loop {
            let (kind, mut data) = discord.0.recv_timeout(Duration::from_secs(20)).unwrap();
            if kind == 1 {
                break data["args"]["activity"].take();
            }
        };
        let start = seconds(&next()["timestamps"]["start"]);
        assert_eq!(start == given, is_kept, "{start} {given}");
        assert!(start <= now(), "{start}");
        // Told once the card is up, and until the end
        let until = Instant::now() + Duration::from_secs(5);
        while !is_taken() {
            assert!(Instant::now() < until, "never taken");
            std::thread::sleep(Duration::from_millis(50));
        }
        while is_taken() {
            assert!(game.try_wait().unwrap().is_none(), "not given back");
            std::thread::sleep(Duration::from_millis(20));
        }
        let free = Instant::now();
        while !next().is_null() {}
        // Time for the interface to put up its own
        let waited = free.elapsed() > Duration::from_millis(500);
        assert_eq!(waited, is_kept);
        assert!(game.wait().unwrap().success());
        #[cfg(unix)]
        std::fs::remove_file(&home.pipe).unwrap();
    }
}

#[test]
fn a_version_is_followed_through_its_log() {
    let home = Home::new();
    let java = home.game(&["hello"], 7);
    home.run(&["discord", "enable"], 0);
    home.write("game/logs/latest.log", &format!("{SERVER}\n"));
    let discord = Discord::open(&home, true);
    let root = home.root.path().to_path_buf();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        std::fs::write(root.join("game/logs/latest.log"), format!("{WORLD}\n")).unwrap();
    });
    let output = home.run(&["run", "test", "--java", &java, "--game-path", "game"], 0);
    writer.join().unwrap();
    let played = text(&output.stdout);
    assert!(played.contains("hello"), "{played}");
    let shown = discord.activities();
    assert_eq!(lines(&shown[0]), ("Minecraft, test", "Loading"));
    assert_eq!(lines(&shown[1]), ("Minecraft, test", "Playing"));
    assert!(shown.last().unwrap().is_null());
}

#[test]
fn a_discord_that_hangs_or_is_absent_changes_nothing() {
    let home = Home::new();
    home.game(&["hello"], 0);
    let time = |home: &Home| {
        let start = Instant::now();
        let output = home.run(&["run", "Fun", "--offline"], 0);
        (start.elapsed(), text(&output.stdout), text(&output.stderr))
    };
    let (without, played, said) = time(&home);
    home.run(&["discord", "enable"], 0);
    let (absent, same, also) = time(&home);
    assert_eq!((&played, &said), (&same, &also));
    let _hangs = Discord::open(&home, false);
    let (hangs, same, also) = time(&home);
    assert_eq!((&played, &said), (&same, &also));
    for (name, took) in [("absent", absent), ("hangs", hangs)] {
        let more = took.saturating_sub(without);
        assert!(more < Duration::from_secs(3), "{name}: {more:?} more");
    }
}

#[test]
fn nothing_is_sent_while_it_is_off_or_only_a_command_is_asked_for() {
    let home = Home::new();
    home.game(&["hello"], 0);
    let discord = Discord::open(&home, true);
    home.run(&["run", "Fun", "--offline"], 0);
    home.run(&["discord", "enable"], 0);
    home.run(&["discord", "preview"], 0);
    home.run(&["run", "Fun", "--offline", "--just-command"], 0);
    let nothing = discord.0.recv_timeout(Duration::from_millis(300));
    assert!(nothing.is_err(), "{nothing:?}");
}
