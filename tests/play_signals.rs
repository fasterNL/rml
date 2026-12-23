//! Signals to `rml play`: the game ends and the time played is kept. Every run
//! gets its own home directory; nothing starts a real game.
#![cfg(all(target_os = "linux", feature = "instances"))]

use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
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

struct Home(TempDir);

impl Home {
    fn path(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.0.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command
            .current_dir(root)
            .env("HOME", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        default_signals(&mut command);
        command
    }

    /// An instance `fun` whose "Java" runs `game`.
    fn new(game: &str) -> Self {
        let home = Self(TempDir::new().unwrap());
        home.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
        home.write(
            "rml/versions/test/test.json",
            r#"{"id":"test","mainClass":"Main","assetIndex":{"id":"test"},
                "libraries":[],
                "downloads":{"client":{"url":"http://127.0.0.1:9/client"}},
                "javaVersion":{"component":"java-runtime-test","majorVersion":99}}"#,
        );
        home.write("rml/versions/test/test.jar", "client");
        let java = home.write("java", &format!("#!/bin/sh\n{game}\n"));
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        let java = java.to_str().unwrap();
        let args = [
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            java,
        ];
        assert!(home.command(&args).status().unwrap().success());
        home
    }

    /// `rml play` in its own process group, with the game running for over a second.
    fn play(&self) -> (Child, i32) {
        let child = self
            .command(&["play", "fun", "--offline"])
            .process_group(0)
            .spawn()
            .unwrap();
        let start = Instant::now();
        let pid = loop {
            let text = std::fs::read_to_string(self.path("pid")).unwrap_or_default();
            if let Ok(pid) = text.trim().parse() {
                break pid;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "no game");
            std::thread::sleep(Duration::from_millis(20));
        };
        std::thread::sleep(Duration::from_millis(1200));
        (child, pid)
    }

    fn playtime(&self) -> (u64, u64) {
        let output = self
            .command(&["instance", "playtime", "fun", "-j"])
            .stdout(Stdio::piped())
            .output()
            .unwrap();
        let played: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (
            played["launches"].as_u64().unwrap(),
            played["total_seconds"].as_u64().unwrap(),
        )
    }
}

/// A game a failed test left behind must not run for ever.
impl Drop for Home {
    fn drop(&mut self) {
        let pid = std::fs::read_to_string(self.path("pid"));
        if let Some(pid) = pid.ok().and_then(|p| p.trim().parse().ok())
            && alive(pid)
        {
            signal(pid, libc::SIGKILL);
        }
    }
}

fn signal(pid: i32, signal: i32) {
    // SAFETY: no memory is involved
    unsafe { libc::kill(pid, signal) };
}

fn alive(pid: i32) -> bool {
    // A zombie has ended already
    std::fs::read_to_string(Path::new("/proc").join(pid.to_string()).join("stat"))
        .is_ok_and(|stat| !stat.contains(") Z "))
}

fn code(child: &mut Child, limit: Duration) -> Option<i32> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            panic!("rml play did not exit");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

const ENDLESS: &str = "echo $$ > \"$HOME/pid\"\nwhile :; do sleep 0.1; done";

#[test]
fn a_signal_ends_the_game_and_keeps_the_time() {
    for sent in [libc::SIGINT, libc::SIGHUP, libc::SIGTERM] {
        // To the launcher alone, and to its group as a terminal does
        for group in [false, true] {
            let home = Home::new(ENDLESS);
            let (mut child, game) = home.play();
            let pid = child.id() as i32;
            signal(if group { -pid } else { pid }, sent);
            assert_eq!(code(&mut child, Duration::from_secs(10)), Some(128 + sent));
            assert!(!alive(game), "{sent} {group}");
            let (launches, seconds) = home.playtime();
            assert_eq!(launches, 1);
            assert!((1..10).contains(&seconds), "{sent} {group}: {seconds}");
            // Read twice: a session must not be added twice
            let sessions = home.path("rml/instances/fun/rml-playtime/sessions");
            assert_eq!(std::fs::read_dir(sessions).unwrap().count(), 0);
        }
    }
}

#[test]
fn a_game_that_will_not_end_is_waited_for_and_killed_by_a_second_ctrl_c() {
    let home = Home::new(&format!("trap '' INT TERM HUP\n{ENDLESS}"));
    let (mut child, game) = home.play();
    signal(child.id() as i32, libc::SIGINT);
    std::thread::sleep(Duration::from_millis(1000));
    assert!(
        child.try_wait().unwrap().is_none(),
        "did not wait for the game"
    );
    assert!(alive(game));
    signal(child.id() as i32, libc::SIGINT);
    assert_eq!(code(&mut child, Duration::from_secs(3)), Some(130));
    assert!(!alive(game));
    let (launches, seconds) = home.playtime();
    assert_eq!(launches, 1);
    assert!(seconds >= 2, "{seconds}");
}
