//! `rml server` with a stand-in for Java, which is this executable started with
//! `… -jar server.jar nogui`: so the tests work on every system, and have a `main`
//! of their own. Nothing uses the network or the real home.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;

const TESTS: &[(&str, fn())] = &[
    (
        "a_server_from_creation_to_deletion",
        from_creation_to_deletion,
    ),
    ("a_server_survives_who_started_it", survives_who_started_it),
    ("the_console_only_detaches", the_console_only_detaches),
    ("settings_are_edited", settings_are_edited),
    ("a_failed_start_shows_why", a_failed_start_shows_why),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-jar") {
        return java();
    }
    // As the usual test runner, as far as it is needed here
    let filters: Vec<&String> = args.iter().filter(|arg| !arg.starts_with('-')).collect();
    let chosen = TESTS
        .iter()
        .filter(|(name, _)| filters.is_empty() || filters.iter().any(|f| name.contains(*f)));
    if args.iter().any(|arg| arg == "--list") {
        for (name, _) in chosen {
            println!("{name}: test");
        }
        return;
    }
    let running: Vec<_> = chosen
        .map(|(name, test)| (name, std::thread::spawn(test)))
        .collect();
    let mut failed = 0;
    for (name, test) in running {
        let ok = test.join().is_ok();
        failed += usize::from(!ok);
        println!("test {name} ... {}", if ok { "ok" } else { "FAILED" });
    }
    println!("\ntest result: {failed} failed");
    std::process::exit(i32::from(failed > 0));
}

/// Ends when its directory is removed, so that no failed test leaves it behind.
fn java() {
    let say = |text: &str| println!("[12:00:00] [Server thread/INFO]: {text}");
    if Path::new("broken").exists() {
        println!("Error: \u{1b}[31mcould not create the Java Virtual Machine");
        std::process::exit(1);
    }
    say("Done (0.1s)! For help, type \"help\"");
    let (tx, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    let start = Instant::now();
    while Path::new("rml-server.json").exists() && start.elapsed() < Duration::from_secs(120) {
        match lines.recv_timeout(Duration::from_millis(50)).as_deref() {
            Ok("stop") => {
                say("Stopping the server");
                std::fs::create_dir_all("world").unwrap();
                std::fs::write("world/level.dat", "saved").unwrap();
                return;
            }
            Ok("list") => say("There are 0 of a max of 20 players online:"),
            Ok("colors") => say("\u{1b}[2J\u{1b}]0;title\u{7}plain\u{9b}31m"),
            Ok(_) => say("Unknown command"),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

struct Home {
    root: TempDir,
    port: u16,
}

impl Home {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let home = Self { root, port };
        let json = serde_json::json!({
            "id": "1.20.4",
            "javaVersion": {"component": "java-runtime-test", "majorVersion": 99},
            "downloads": {"server": {
                "url": format!("http://{}/server.jar", serve_jar()),
                "sha1": "a9993e364706816aba3e25717850c26c9cd0d89d",
                "size": 3,
            }},
        });
        let version = home.path("rml/versions/1.20.4");
        std::fs::create_dir_all(&version).unwrap();
        std::fs::write(version.join("1.20.4.json"), json.to_string()).unwrap();
        home
    }

    fn path(&self, path: &str) -> PathBuf {
        self.root.path().join(path)
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command
            .current_dir(root)
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("APPDATA", root.join("config"))
            .env("LOCALAPPDATA", root.join("config"))
            // Not the default: the background process has to get it too
            .env("RML_SERVERS_PATH", root.join("own servers"))
            .arg("server")
            .args(args)
            .stdin(Stdio::null());
        command
    }

    #[track_caller]
    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    #[track_caller]
    fn create(&self) {
        let java = std::env::current_exe().unwrap();
        let args = [
            "create",
            "my",
            "--version",
            "1.20.4",
            "--accept-eula",
            "--port",
            &self.port.to_string(),
            "--java",
            java.to_str().unwrap(),
        ];
        self.run(&args, 0);
    }

    #[track_caller]
    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_slice(&self.run(args, 0).stdout).unwrap()
    }

    #[track_caller]
    fn state(&self) -> String {
        let status = self.json(&["status", "my", "--json"]);
        status["status"]["state"].as_str().unwrap().to_string()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.command(&["stop", "my", "--force"]).output();
    }
}

/// Serves `abc` to everybody; the address.
fn serve_jar() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while request.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let head = "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc";
            let _ = stream.write_all(head.as_bytes());
        }
    });
    address
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn from_creation_to_deletion() {
    let home = Home::new();
    let args = ["create", "my", "--version", "1.20.4"];
    let refused = home.run(&args, 1);
    assert!(text(&refused.stderr).contains("https://aka.ms/MinecraftEULA"));
    assert!(!home.path("own servers").exists());

    home.create();
    let dir = home.path("own servers/my");
    assert_eq!(std::fs::read(dir.join("server.jar")).unwrap(), b"abc");
    let again = home.run(&["create", "MY", "--version", "1.20.4", "--accept-eula"], 1);
    assert!(text(&again.stderr).contains("already exists"));
    // Nothing is left of one whose files cannot be had
    let old = home.path("rml/versions/1.1");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("1.1.json"), r#"{"id":"1.1","downloads":{}}"#).unwrap();
    let failed = home.run(&["create", "old", "--version", "1.1", "--accept-eula"], 1);
    assert!(text(&failed.stderr).contains("1.2.5"));

    let list = home.json(&["list", "--json"]);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "my");
    let path = PathBuf::from(list[0]["path"].as_str().unwrap());
    assert_eq!(
        std::path::absolute(path).unwrap(),
        std::path::absolute(&dir).unwrap()
    );
    assert_eq!(list[0]["config"]["version_id"], "1.20.4");
    assert_eq!(list[0]["status"]["state"], "stopped");
    assert_eq!(list[0]["status"]["address"], "localhost");

    home.run(&["start", "my"], 0);
    assert_eq!(home.state(), "running");
    let twice = home.run(&["start", "my"], 1);
    assert!(text(&twice.stderr).contains("already running"));
    home.run(&["delete", "my", "--yes"], 1);
    let answer = home.run(&["send", "my", "list"], 0);
    assert_eq!(
        text(&answer.stdout).replace('\r', ""),
        "[12:00:00] [Server thread/INFO]: There are 0 of a max of 20 players online:\n"
    );
    home.run(&["send", "my", "say a\nstop"], 1);
    let before = home.json(&["status", "my", "--json"]);
    home.run(&["restart", "my"], 0);
    let after = home.json(&["status", "my", "--json"]);
    assert_ne!(before["status"]["pid"], after["status"]["pid"]);

    home.run(&["stop", "my"], 0);
    assert_eq!(home.state(), "stopped");
    assert_eq!(
        std::fs::read_to_string(dir.join("world/level.dat")).unwrap(),
        "saved"
    );
    home.run(&["stop", "my"], 1);
    home.run(&["delete", "my"], 1);
    home.run(&["delete", "my", "--yes"], 0);
    assert!(!dir.exists());
}

fn survives_who_started_it() {
    let home = Home::new();
    home.create();
    let mut start = home.command(&["start", "my"]);
    start.stdout(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut start, 0);
    let mut started = start.spawn().unwrap();
    // The output ends although the server goes on
    let mut output = String::new();
    let mut pipe = started.stdout.take().unwrap();
    pipe.read_to_string(&mut output).unwrap();
    assert!(output.contains("rml server console my"), "{output}");
    // As a closed terminal does, before the process is waited for
    #[cfg(unix)]
    for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGKILL] {
        // SAFETY: no memory is involved; the group of our own child
        unsafe { libc::kill(-(started.id() as libc::pid_t), signal) };
    }
    started.wait().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(home.state(), "running");
    home.run(&["stop", "my"], 0);
    assert!(home.path("own servers/my/world/level.dat").exists());
}

fn the_console_only_detaches() {
    let home = Home::new();
    home.create();
    home.run(&["start", "my"], 0);
    let mut console = home
        .command(&["console", "my"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = console.stdin.take().unwrap();
    let mut lines = BufReader::new(console.stdout.take().unwrap()).lines();
    let mut next = |wanted: &str| {
        let line = lines.next().unwrap().unwrap();
        assert!(line.contains(wanted), "{line:?}");
        line
    };
    // What was before, what comes, and what others type, but not one's own commands
    next("Done (");
    input.write_all(b"colors\n").unwrap();
    let line = next("plain");
    assert!(!line.contains(char::is_control), "{line:?}");
    assert!(line.ends_with("]: plain"), "{line:?}");
    home.run(&["send", "my", "list"], 0);
    next("> list");
    next("There are 0");
    // The last command is still answered after the end of the input
    input.write_all(b"other\n").unwrap();
    drop(input);
    next("Unknown command");
    assert!(console.wait().unwrap().success());
    assert_eq!(home.state(), "running");

    let mut console = home
        .command(&["console", "my"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = console.stdin.take().unwrap();
    input.write_all(b"stop\n").unwrap();
    // It ends with the server, though the input is open
    assert!(console.wait().unwrap().success());
    drop(input);
    assert_eq!(home.state(), "stopped");
    home.run(&["console", "my"], 1);
}

fn settings_are_edited() {
    let home = Home::new();
    home.create();
    let file = home.path("own servers/my/server.properties");
    let read = || std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("# mine\n{}", read())).unwrap();
    let edited = home.run(
        &[
            "edit",
            "my",
            "--address",
            "0.0.0.0",
            "--online-mode",
            "false",
            "--ram",
            "2",
            "--gamemode",
            "creative",
            "--set",
            "pvp=false",
            "--set=motd=a=b",
            "--auto-restart",
        ],
        0,
    );
    assert!(text(&edited.stderr).contains("under any name"));
    let port = home.port;
    assert_eq!(
        read(),
        format!(
            "# mine\nserver-ip=0.0.0.0\nserver-port={port}\nonline-mode=false\n\
             gamemode=creative\npvp=false\nmotd=a\\=b\n"
        )
    );
    let config = home.json(&["status", "my", "--json"])["config"].clone();
    assert_eq!(config["ram"], "2");
    assert_eq!(config["auto_restart"], true);

    let args = ["edit", "my", "--address=localhost", "--unset=ram"];
    let edited = home.run(&[&args[..], &["--unset=pvp", "--unset=motd"]].concat(), 0);
    assert!(edited.stderr.is_empty(), "{edited:?}");
    assert!(read().contains("server-ip=127.0.0.1") && !read().contains("pvp"));
    let before = read();
    home.run(&["edit", "my", "--ram", "much"], 1);
    home.run(&["edit", "my", "--port", "0"], 2);
    home.run(&["edit", "my", "--address", "a:1"], 2);
    home.run(&["edit", "my", "--motd=x", "--set=server-port=x"], 1);
    assert_eq!(read(), before);

    home.run(&["start", "my"], 0);
    let edited = home.run(&["edit", "my", "--motd", "new"], 0);
    assert!(text(&edited.stderr).contains("rml server restart my"));
}

fn a_failed_start_shows_why() {
    let home = Home::new();
    home.create();
    let taken = TcpListener::bind(("127.0.0.1", home.port)).unwrap();
    let failed = home.run(&["start", "my"], 1);
    assert!(text(&failed.stderr).contains("already in use"));
    drop(taken);

    std::fs::write(home.path("own servers/my/broken"), "").unwrap();
    let failed = home.run(&["start", "my"], 1);
    let shown = text(&failed.stderr);
    assert!(shown.contains("Error: could not create"), "{shown}");
    assert!(shown.contains("rml-console.log"), "{shown}");
    let state = home.run(&["status", "my"], 0);
    assert!(text(&state.stdout).contains("crashed"));

    std::fs::write(home.path("own servers/my/eula.txt"), "eula=false").unwrap();
    let failed = home.run(&["start", "my"], 1);
    assert!(text(&failed.stderr).contains("--accept-eula"));
    std::fs::remove_file(home.path("own servers/my/broken")).unwrap();
    home.run(&["start", "my", "--accept-eula"], 0);
}
