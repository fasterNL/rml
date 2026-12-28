//! `rml tui` on a real pseudo-terminal: closing it, signals and playing.
//! Every run gets its own home directory; nothing starts a real game.
#![cfg(all(target_os = "linux", feature = "tui"))]

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::num::NonZeroU16;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// A shell that runs the tests in the background has `SIGINT` ignored, and `rml`
/// leaves an ignored signal alone.
fn default_signals(command: &mut Command) {
    // SAFETY: only async-signal-safe calls between fork and exec
    unsafe {
        command.pre_exec(|| {
            for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
                libc::signal(signal, libc::SIG_DFL);
            }
            Ok(())
        });
    }
}

struct Home {
    root: TempDir,
    api: String,
}

impl Home {
    fn new() -> Self {
        Self {
            root: TempDir::new().unwrap(),
            api: "http://127.0.0.1:9".into(),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    fn script(&self, relative: &str, body: &str) -> String {
        let file = self.write(relative, &format!("#!/bin/sh\n{body}\n"));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file.to_str().unwrap().to_string()
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command
            .current_dir(root)
            .env("HOME", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("TERM", "xterm")
            .env("COLORTERM", "truecolor")
            // Nothing may reach the real service
            .env("RML_MODRINTH_API", &self.api)
            .args(args);
        default_signals(&mut command);
        command
    }

    fn run(&self, args: &[&str]) -> Vec<u8> {
        let output = self.command(args).stdin(Stdio::null()).output().unwrap();
        assert!(output.status.success(), "{args:?} {output:?}");
        output.stdout
    }

    /// An instance `fun` of an installed version, whose "Java" runs `game`.
    fn playable(&self, game: &str, extra: &[&str]) {
        self.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
        self.write(
            "rml/versions/test/test.json",
            r#"{"id":"test","mainClass":"Main","assetIndex":{"id":"test"},
                "libraries":[],
                "downloads":{"client":{"url":"http://127.0.0.1:9/client"}},
                "javaVersion":{"component":"java-runtime-test","majorVersion":99}}"#,
        );
        self.write("rml/versions/test/test.jar", "client");
        let java = self.script("java", game);
        let mut args = vec![
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            &java,
        ];
        args.extend(extra);
        self.run(&args);
    }

    /// A game that says where it runs and ends only when told to.
    fn endless_game(&self) {
        self.playable(
            "trap 'echo asked > \"$HOME/asked\"; exit 143' TERM\n\
             echo $$ > \"$HOME/pid\"\n\
             while :; do sleep 0.1; done",
            &[],
        );
    }

    fn game_pid(&self) -> i32 {
        std::fs::read_to_string(self.path("pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }
}

/// A game a failed test left behind must not run for ever.
impl Drop for Home {
    fn drop(&mut self) {
        let pid = std::fs::read_to_string(self.path("pid"));
        if let Some(pid) = pid.ok().and_then(|p| p.trim().parse::<i32>().ok())
            && alive(pid)
        {
            // SAFETY: no memory is involved
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

struct Tui {
    master: Option<File>,
    child: Child,
    /// The output since the last keys.
    seen: Vec<u8>,
    /// All of the output, as a terminal shows it.
    screen: vt100::Parser,
    /// The text of the screen when the last keys were sent.
    before: String,
}

impl Tui {
    /// Without a controlling terminal no `SIGHUP` tells of a closed one.
    fn start(home: &Home, controlling: bool) -> Self {
        let mut tui = Self::spawn(home, &["tui"], controlling);
        tui.wait_for("Library");
        tui
    }

    /// `rml` with `args` on a new pseudo-terminal.
    fn spawn(home: &Home, args: &[&str], controlling: bool) -> Self {
        let (mut master, mut slave) = (0, 0);
        let size = libc::winsize {
            ws_row: ROWS.get(),
            ws_col: COLUMNS.get(),
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: two descriptors to fill and a valid size
        let made = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                &size,
            )
        };
        assert_eq!(made, 0);
        // SAFETY: both were just opened and are owned from here on
        let (master, slave) = unsafe {
            libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(slave, libc::F_SETFD, libc::FD_CLOEXEC);
            (File::from_raw_fd(master), File::from_raw_fd(slave))
        };
        let mut command = home.command(args);
        command
            .stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave);
        // SAFETY: only async-signal-safe calls between fork and exec
        unsafe {
            command.pre_exec(move || {
                libc::setsid();
                if controlling {
                    libc::ioctl(0, libc::TIOCSCTTY, 0);
                }
                Ok(())
            });
        }
        let child = command.spawn().unwrap();
        Self {
            master: Some(master),
            child,
            seen: Vec::new(),
            screen: vt100::Parser::new(ROWS, COLUMNS, 0),
            before: String::new(),
        }
    }

    fn pump(&mut self) {
        let Some(master) = &mut self.master else {
            return;
        };
        let mut fd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid entry
        if unsafe { libc::poll(&mut fd, 1, 30) } > 0 {
            let mut buffer = [0; 4096];
            match master.read(&mut buffer) {
                Ok(n) => {
                    self.seen.extend(&buffer[..n]);
                    self.screen.process(&buffer[..n]);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    }

    #[cfg(feature = "resman-worlds")]
    fn until(&mut self, what: &str, mut done: impl FnMut(&[u8]) -> bool) {
        let start = Instant::now();
        while !done(&self.seen) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "no {what} in {}",
                String::from_utf8_lossy(&self.seen)
            );
            self.pump();
        }
    }

    fn on_screen(&self) -> String {
        let text = self.screen.screen().contents();
        text.split_whitespace().collect()
    }

    /// Waits until the text appears after the last keys: written at once, or on
    /// the screen, as only the cells that changed are drawn. Unstyled spaces are
    /// skipped by moving the cursor, so none are compared.
    fn wait_for(&mut self, text: &str) {
        let wanted = text.replace(' ', "");
        let start = Instant::now();
        while !shown(&self.seen).contains(&wanted)
            && (self.before.contains(&wanted) || !self.on_screen().contains(&wanted))
        {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "no {text} on\n{}",
                self.screen.screen().contents()
            );
            self.pump();
        }
    }

    /// [`Self::send`], and draws everything again: a frame is only what changed.
    fn press(&mut self, keys: &str) {
        self.send(&format!("{keys}\x0c"));
    }

    fn send(&mut self, keys: &str) {
        let master = self.master.as_mut().unwrap();
        master.write_all(keys.as_bytes()).unwrap();
        self.seen.clear();
        self.before = self.on_screen();
    }

    fn close(&mut self) {
        self.master = None;
    }

    fn signal(&self, signal: i32) {
        // SAFETY: the child is not reaped yet
        unsafe { libc::kill(self.child.id() as i32, signal) };
    }

    fn exit(&mut self, limit: Duration) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(start.elapsed() < limit, "rml tui did not exit");
            self.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The text of the output, without control sequences and spaces.
fn shown(seen: &[u8]) -> String {
    let text = String::from_utf8_lossy(seen);
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.extend(Some(c).filter(|c| *c != ' '));
        } else if chars.next() == Some('[') {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        }
    }
    out
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn alive(pid: i32) -> bool {
    // A zombie has ended already
    std::fs::read_to_string(Path::new("/proc").join(pid.to_string()).join("stat"))
        .is_ok_and(|stat| !stat.contains(") Z "))
}

const ROWS: NonZeroU16 = NonZeroU16::new(24).unwrap();
const COLUMNS: NonZeroU16 = NonZeroU16::new(80).unwrap();
const SOON: Duration = Duration::from_secs(5);

/// Kitty is often run with another `TERM`: what it answers counts.
#[cfg(feature = "resman-worlds")]
#[test]
fn a_terminal_that_says_it_is_kitty_gets_whole_pictures() {
    let home = Home::new();
    home.playable("exit 0", &[]);
    home.write("rml/instances/fun/saves/W/level.dat", "x");
    let icon = image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]));
    icon.save(home.path("rml/instances/fun/saves/W/icon.png"))
        .unwrap();
    let args = ["tui", "content", "--instance-name", "fun"];
    let mut tui = Tui::spawn(&home, &args, true);
    let has = |wanted: &'static str| {
        move |seen: &[u8]| seen.windows(wanted.len()).any(|w| w == wanted.as_bytes())
    };
    tui.until("question", has("\x1b[c"));
    tui.send("\x1bP>|kitty(0.40.0)\x1b\\\x1b[6;40;20t\x1b[?62;52;c");
    tui.wait_for("Mods");
    let before = usize::from(cfg!(feature = "resman-resourcepacks"))
        + usize::from(cfg!(feature = "resman-shaders"));
    tui.send(&"l".repeat(1 + before));
    // The picture itself, then the characters that stand for its parts
    tui.until("picture", has("\x1b_G"));
    tui.until("placeholder", has("\u{10EEEE}"));
    tui.send("q");
    assert_eq!(tui.exit(SOON).code(), Some(0));
}

#[test]
fn a_closed_terminal_ends_it() {
    for controlling in [false, true] {
        let home = Home::new();
        let mut tui = Tui::start(&home, controlling);
        tui.close();
        assert_eq!(tui.exit(SOON).code(), Some(129), "{controlling}");
    }
}

/// A free port below those that systems give out by themselves (from 32768 on):
/// another test may get such a one at any time.
#[cfg(feature = "server")]
fn free_port() -> u16 {
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let first = std::process::id() as u16 % 10_000;
    loop {
        let port = 20_000 + (first + NEXT.fetch_add(1, Ordering::Relaxed)) % 10_000;
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

/// A Modrinth with one mod whose download never ends; the flag tells it began.
fn stalling_modrinth() -> (String, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let downloading = Arc::new(AtomicBool::new(false));
    let (url, flag) = (base.clone(), Arc::clone(&downloading));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (url, flag) = (url.clone(), Arc::clone(&flag));
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() <= 2 {
                        break;
                    }
                    let line = line.to_ascii_lowercase();
                    if let Some(value) = line.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let body = if request.contains(" /search") {
                    r#"{"offset":0,"limit":50,"total_hits":1,"hits":[{"project_id":"AAA",
                    "project_type":"mod","slug":"cool","author":"a","title":"Coolmod",
                    "description":"d","categories":[],"versions":[],"downloads":1,
                    "follows":1,"date_created":"x","date_modified":"x"}]}"#
                        .to_string()
                } else if request.contains(" /project/AAA/version")
                    || request.contains(" /version/v ")
                {
                    let version = format!(
                        r#"{{"id":"v","project_id":"AAA","version_number":"1",
                        "version_type":"release","date_published":"2024",
                        "game_versions":["1.21.1"],"loaders":["fabric"],"files":[
                        {{"filename":"cool.jar","primary":true,"url":"{url}/files/cool.jar",
                        "hashes":{{"sha1":"00","sha512":"00"}}}}]}}"#
                    );
                    if request.contains(" /version/v ") {
                        version
                    } else {
                        format!("[{version}]")
                    }
                } else if request.contains(" /files/") || request.contains("/STALL") {
                    flag.store(true, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_secs(600));
                    return;
                } else {
                    "{}".to_string()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (base, downloading)
}

#[test]
fn a_closed_terminal_ends_it_during_a_change() {
    let mut home = Home::new();
    let (api, downloading) = stalling_modrinth();
    home.api = api;
    // Written, not created: `--fabric` is not in every build
    home.write(
        "rml/instances/fun/rml.json",
        r#"{"version_id":"1.21.1","fabric":"0.16.0"}"#,
    );
    let mut tui = Tui::start(&home, false);
    tui.send("3");
    tui.wait_for("Results");
    tui.send("cool\r");
    tui.wait_for("Coolmod");
    tui.send("i");
    tui.wait_for("install this version");
    tui.send("\r");
    tui.wait_for("cool.jar");
    tui.send("y");
    wait_until("no download", || downloading.load(Ordering::SeqCst));
    tui.close();
    assert_eq!(tui.exit(SOON).code(), Some(129));
}

#[test]
fn a_closed_terminal_ends_it_and_the_game() {
    let home = Home::new();
    home.endless_game();
    let mut tui = Tui::start(&home, false);
    tui.wait_for("never played");
    tui.send("P");
    wait_until("no game", || home.path("pid").is_file());
    std::thread::sleep(Duration::from_millis(200));
    let game = home.game_pid();
    tui.close();
    assert_eq!(tui.exit(Duration::from_secs(10)).code(), Some(129));
    wait_until("the game still runs", || !alive(game));
}

#[test]
fn termination_is_passed_to_the_game_and_the_time_is_kept() {
    let home = Home::new();
    home.endless_game();
    let mut tui = Tui::start(&home, true);
    tui.wait_for("never played");
    tui.send("P");
    wait_until("no game", || home.path("pid").is_file());
    std::thread::sleep(Duration::from_millis(1200));
    let game = home.game_pid();
    tui.signal(libc::SIGTERM);
    assert_eq!(tui.exit(Duration::from_secs(10)).code(), Some(143));
    assert!(!alive(game));
    assert!(
        home.path("asked").is_file(),
        "the game was not asked to end"
    );
    let played = home.run(&["instance", "playtime", "fun", "-j"]);
    let played: serde_json::Value = serde_json::from_slice(&played).unwrap();
    assert_eq!(played["launches"], 1);
    assert!(played["total_seconds"].as_u64() >= Some(1), "{played}");
}

fn playtime(home: &Home) -> (u64, u64) {
    let played = home.run(&["instance", "playtime", "fun", "-j"]);
    let played: serde_json::Value = serde_json::from_slice(&played).unwrap();
    (
        played["launches"].as_u64().unwrap(),
        played["total_seconds"].as_u64().unwrap(),
    )
}

/// Starts the game from `args` and lets it run for over a second.
fn start_game(home: &Home, args: &[&str], controlling: bool) -> (Tui, i32) {
    let mut tui = Tui::spawn(home, args, controlling);
    if args == ["tui"] {
        tui.wait_for("never played");
        tui.send("P");
    }
    wait_until("no game", || home.path("pid").is_file());
    std::thread::sleep(Duration::from_millis(1200));
    (tui, home.game_pid())
}

#[test]
fn closing_the_terminal_keeps_the_time_played() {
    for args in [&["tui"][..], &["run", "fun", "--offline"]] {
        for controlling in [false, true] {
            // Without a controlling terminal nothing tells `run` of it
            if args != ["tui"] && !controlling {
                continue;
            }
            let home = Home::new();
            home.endless_game();
            let (mut tui, game) = start_game(&home, args, controlling);
            tui.close();
            assert_eq!(
                tui.exit(Duration::from_secs(10)).code(),
                Some(129),
                "{args:?}"
            );
            wait_until("the game still runs", || !alive(game));
            let (launches, seconds) = playtime(&home);
            assert_eq!(launches, 1);
            assert!(seconds >= 1, "{args:?} {controlling}");
        }
    }
}

#[test]
fn ctrl_c_during_the_game_keeps_the_time_played() {
    let home = Home::new();
    home.endless_game();
    let (mut tui, game) = start_game(&home, &["tui"], true);
    tui.send("\x03");
    tui.wait_for("fun stopped");
    assert!(!alive(game));
    let (launches, seconds) = playtime(&home);
    assert_eq!(launches, 1);
    assert!(seconds >= 1);
    tui.send("\r");
    tui.send("q");
    assert!(tui.exit(SOON).success());

    std::fs::remove_file(home.path("pid")).unwrap();
    let (mut tui, game) = start_game(&home, &["run", "fun", "--offline"], true);
    tui.send("\x03");
    assert_eq!(tui.exit(SOON).code(), Some(130));
    assert!(!alive(game));
    let (launches, total) = playtime(&home);
    assert_eq!(launches, 2);
    assert!(total > seconds, "{total}");
}

#[test]
fn playing_uses_the_settings_and_counts_the_time() {
    let home = Home::new();
    let wrapper = home.script(
        "wrapper",
        "echo \"wrapped $GREETING\" > \"$HOME/ran\"; exec \"$@\"",
    );
    home.playable(
        "exit 3",
        &["--wrapper", &wrapper, "--env", "GREETING=hello"],
    );
    let mut tui = Tui::start(&home, true);
    tui.wait_for("never played");
    tui.send("P");
    tui.wait_for("failed");
    // Without spaces: the interface moves over them
    let seen = shown(&tui.seen);
    assert!(seen.contains("gameprocessexitedwithstatus:3"), "{seen}");
    tui.send("\r");
    tui.wait_for("launches");
    tui.send("q");
    assert!(tui.exit(SOON).success());
    assert_eq!(
        std::fs::read_to_string(home.path("ran")).unwrap(),
        "wrapped hello\n"
    );
}

#[test]
fn directories_given_as_flags_reach_the_children_and_are_not_saved() {
    let home = Home::new();
    home.write("mc/there/rml.json", r#"{"version_id":"1.21.1"}"#);
    let args = ["tui", "commands", "--instances", "~/mc", "--offline"];
    let mut tui = Tui::spawn(&home, &args, true);
    tui.wait_for("there");
    // A command run from its form sees the same instances
    tui.press("/instance list");
    tui.wait_for("list");
    tui.press("\r");
    tui.wait_for("Command");
    tui.press("\r");
    tui.wait_for("done");
    let seen = shown(&tui.seen);
    assert!(seen.contains("there"), "{seen}");
    tui.press("\x03");
    assert!(tui.exit(SOON).success());
    for file in ["config/rml/paths.json", ".config/rml/paths.json"] {
        let saved = std::fs::read_to_string(home.path(file)).unwrap_or_default();
        assert!(!saved.contains("/mc"), "{saved}");
    }
}

#[test]
fn a_missing_instances_directory_is_made_after_a_yes() {
    let home = Home::new();
    let mut tui = Tui::spawn(&home, &["tui", "--instances", "new"], true);
    tui.wait_for("does not exist");
    assert!(!home.path("new").exists());
    tui.press("y");
    wait_until("no directory", || home.path("new").is_dir());
    tui.press("q");
    assert!(tui.exit(SOON).success());
}

#[test]
fn a_running_command_ends_with_the_interface() {
    let mut home = Home::new();
    let (api, downloading) = stalling_modrinth();
    home.api = api;
    home.write(
        "rml/instances/fun/rml.json",
        r#"{"version_id":"1.21.1","fabric":"0.16.0"}"#,
    );
    let mut tui = Tui::spawn(&home, &["tui", "commands"], false);
    tui.wait_for("completions");
    tui.press("/modrinth install");
    tui.wait_for("/ modrinth install");
    tui.press("\r");
    tui.wait_for("$ rml modrinth install");
    tui.press("STALL\r");
    wait_until("no download", || downloading.load(Ordering::SeqCst));
    tui.close();
    assert_eq!(tui.exit(Duration::from_secs(12)).code(), Some(129));
    let root = home.root.path().to_str().unwrap().as_bytes().to_vec();
    let ours = |entry: std::fs::DirEntry| {
        let env = std::fs::read(entry.path().join("environ")).unwrap_or_default();
        env.windows(root.len()).any(|w| w == root)
    };
    let left = || std::fs::read_dir("/proc").unwrap().flatten().any(ours);
    wait_until("the command still runs", || !left());
}

#[test]
fn directories_and_versions_are_listed_and_settings_saved() {
    let home = Home::new();
    home.write(".minecraft/mods/readme.txt", "x");
    home.write("rml/versions/1.20.4/1.20.4.json", "{}");
    let mut tui = Tui::start(&home, true);
    tui.wait_for("installed version");
    tui.press("7");
    tui.wait_for("Minecraft versions");
    tui.press("e");
    tui.wait_for("Change versions_path");
    tui.press("\x15~/elsewhere\r");
    tui.wait_for("moved");
    tui.press("y");
    // Only this part is new after "save to paths.json"
    tui.wait_for("versions_path = ");
    tui.press("q");
    assert!(tui.exit(SOON).success());
    let shown = home.run(&["config", "show"]);
    assert!(String::from_utf8_lossy(&shown).contains("elsewhere"));
}

#[test]
fn background_effects_are_previewed_and_saved() {
    let home = Home::new();
    let original = r#"{"theme":"Meadow","background_effects":false,"directories":[]}"#;
    let config = home.write("config/rml/tui.json", original);
    let mut tui = Tui::start(&home, true);
    tui.press("7");
    tui.wait_for("Minecraft versions");
    tui.press("G");
    tui.wait_for("Off · Enter to choose");
    tui.press("\r");
    tui.wait_for("Ender rain");
    tui.press("jj");
    tui.wait_for("Ender rain · Enter to choose");
    tui.send("\x1b");
    tui.wait_for("Off · Enter to choose");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
    tui.press("\rjj\r");
    tui.wait_for("background effect saved: Ender rain");
    tui.press("q");
    assert!(tui.exit(SOON).success());

    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
    assert_eq!(saved["background_effect"], "ender-rain");
    assert_eq!(saved["theme"], "Meadow");
    assert_eq!(saved["directories"], serde_json::json!([]));

    let mut tui = Tui::start(&home, true);
    tui.press("7");
    tui.wait_for("Minecraft versions");
    tui.press("G");
    tui.wait_for("Ender rain · Enter to choose");
    tui.press("B");
    tui.wait_for("Off · Enter to choose");
    tui.press("B");
    tui.wait_for("Ender rain · Enter to choose");
    tui.press("\rG\r");
    tui.wait_for("background effect saved: Snow");
    tui.press("q");
    assert!(tui.exit(SOON).success());
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
    assert_eq!(saved["background_effect"], "snow");
}

#[test]
fn an_instance_is_made_with_suggested_settings() {
    let home = Home::new();
    let mut tui = Tui::spawn(&home, &["tui", "--offline"], true);
    tui.wait_for("Library");
    tui.press("n");
    tui.wait_for("New instance");
    tui.press("made\x1b[B1.21.1");
    // To the memory, whatever loaders this build has above it
    let loaders = usize::from(cfg!(feature = "fabric"))
        + usize::from(cfg!(feature = "quilt"))
        + usize::from(cfg!(feature = "neoforge"))
        + usize::from(cfg!(feature = "forge"));
    tui.press(&"\x1b[B".repeat(loaders + 1));
    tui.wait_for("the default");
    tui.press("\t\t\t\r");
    tui.wait_for("created");
    let config = std::fs::read_to_string(home.path("rml/instances/made/rml.json")).unwrap();
    assert!(
        config.contains("\"4G\"") && config.contains("1.21.1"),
        "{config}"
    );
    tui.press("\r");
    tui.press("q");
    assert!(tui.exit(SOON).success());
}

/// A stopped server `my`, all of whose files are there, with a shell script for
/// Java that behaves as the stand-in of `server_cli.rs`.
#[cfg(feature = "server")]
fn own_server(home: &Home) {
    let java = home.script(
        "server-java",
        r#"(n=0; while [ -f rml-server.json ] && [ $n -lt 600 ]; do sleep 0.2; n=$((n+1)); done
kill $$) >/dev/null 2>&1 &
watch=$!
say() { echo "[12:00:00] [Server thread/INFO]: $1"; }
say 'Done (0.1s)! For help, type "help"'
while read -r line; do
  case $line in
    stop) say 'Stopping the server'; kill $watch; exit 0 ;;
    list) say 'There are 0 of a max of 20 players online:' ;;
    *) say 'Unknown command' ;;
  esac
done
kill $watch"#,
    );
    home.write(
        "rml/versions/1.20.4/1.20.4.json",
        r#"{"id":"1.20.4",
            "javaVersion":{"component":"java-runtime-test","majorVersion":99},
            "downloads":{"server":{"url":"http://127.0.0.1:9/server.jar",
                "sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","size":3}}}"#,
    );
    let port = free_port();
    let config = serde_json::json!({"version_id": "1.20.4", "java": java});
    home.write("rml/servers/my/rml-server.json", &config.to_string());
    home.write(
        "rml/servers/my/server.properties",
        &format!("server-ip=127.0.0.1\nserver-port={port}\n"),
    );
    home.write("rml/servers/my/server.jar", "abc");
    // As `create` leaves it: nothing is downloaded
    home.write(
        "rml/servers/my/rml-host/installed.json",
        r#"{"version":"1.20.4","sha1":"a9993e364706816aba3e25717850c26c9cd0d89d",
            "java_component":"java-runtime-test","java_major":99}"#,
    );
}

/// Ends the server, also when the test fails.
#[cfg(feature = "server")]
struct StopsServer<'a>(&'a Home);

#[cfg(feature = "server")]
impl Drop for StopsServer<'_> {
    fn drop(&mut self) {
        let mut stop = self.0.command(&["server", "stop", "my", "--force"]);
        let _ = stop.stdin(Stdio::null()).output();
    }
}

#[cfg(feature = "server")]
#[test]
fn a_server_started_from_the_interface_survives_it_and_its_terminal() {
    let home = Home::new();
    own_server(&home);
    let _stops = StopsServer(&home);
    let running = || {
        let status = home.run(&["server", "status", "my"]);
        String::from_utf8_lossy(&status).starts_with("my: running")
    };

    let mut tui = Tui::spawn(&home, &["tui", "hosting"], true);
    tui.wait_for("stopped");
    tui.press("s");
    tui.wait_for("https://aka.ms/MinecraftEULA");
    tui.press("y");
    tui.wait_for("starting my");
    // At once, while `rml server start` may still be at work
    tui.close();
    assert_eq!(tui.exit(SOON).code(), Some(129));
    wait_until("the server did not survive the terminal", running);

    let mut tui = Tui::spawn(&home, &["tui", "hosting"], true);
    // The line is wrapped after "Done"
    tui.wait_for("(0.1s)!");
    tui.press("\r");
    tui.press("list\r");
    tui.wait_for("0 of a max of 20");
    tui.send("\x1b");
    tui.wait_for("start/stop");
    tui.press("q");
    assert!(tui.exit(SOON).success());
    tui.wait_for("server 'my' keeps running");
    tui.close();
    assert!(running(), "the server ended with the interface");

    let mut tui = Tui::spawn(&home, &["tui", "hosting"], false);
    tui.wait_for("running");
    // Restarted from here, then left with Ctrl+C
    tui.press("r");
    tui.wait_for("my restarted");
    tui.press("\x03");
    assert!(tui.exit(SOON).success());
    tui.close();
    assert!(running(), "the restarted server ended with the interface");

    let mut tui = Tui::spawn(&home, &["tui", "hosting"], true);
    tui.wait_for("running");
    tui.press("s");
    tui.wait_for("my stopped");
    tui.press("q");
    assert!(tui.exit(SOON).success());

    let root = home.root.path().to_str().unwrap().as_bytes().to_vec();
    let ours = |entry: std::fs::DirEntry| {
        let env = std::fs::read(entry.path().join("environ")).unwrap_or_default();
        env.windows(root.len()).any(|w| w == root)
    };
    let left = || std::fs::read_dir("/proc").unwrap().flatten().any(ours);
    wait_until("a process is left behind", || !left());
}
