//! `rml server` with a stand-in for Java, which is this executable started with
//! `… -jar server.jar nogui`: so the tests work on every system, and have a `main`
//! of their own. Nothing uses the network or the real home.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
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
    (
        "players_backups_and_data_packs",
        players_backups_and_data_packs,
    ),
    ("the_version_is_changed", the_version_is_changed),
    ("server_icons_are_chosen", icons_are_chosen),
    ("server_cores_are_chosen", cores_are_chosen),
    ("server_content_is_managed", content_is_managed),
    ("server_crash_is_explained", crash_is_explained),
    ("server_addresses_are_shown", addresses_are_shown),
    ("server_waits_for_a_restart", waits_for_a_restart),
    ("a_server_of_a_jar_of_your_own", a_jar_of_your_own),
    ("a_server_directory_is_adopted", directories_are_adopted),
    (
        "what_a_jar_of_your_own_loads_is_chosen",
        what_a_jar_loads_is_chosen,
    ),
    (
        "a_server_is_renamed_copied_and_given_a_world",
        renamed_copied_and_given_a_world,
    ),
    ("a_server_is_made_of_an_instance", made_of_an_instance),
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
            Ok("save-off") => say("Automatic saving is now disabled"),
            Ok("save-all flush") => say("Saved the game"),
            Ok("save-on") => say("Automatic saving is now enabled"),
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
        let port = free_port();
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
        let mut command = self.rml();
        command.arg("server").args(args);
        command
    }

    /// `rml` itself, without arguments.
    fn rml(&self) -> Command {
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
        self.create_named("my");
    }

    #[track_caller]
    fn create_named(&self, name: &str) {
        let java = std::env::current_exe().unwrap();
        let args = [
            "create",
            name,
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

/// A free port below those that systems give out by themselves (from 32768 on):
/// another test may get such a one at any time.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let first = std::process::id() as u16 % 10_000;
    loop {
        let port = 20_000 + (first + NEXT.fetch_add(1, Ordering::Relaxed)) % 10_000;
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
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
             white-list=false\ngamemode=creative\npvp=false\nmotd=a\\=b\n"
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

fn players_backups_and_data_packs() {
    let home = Home::new();
    home.create();
    let dir = home.path("own servers/my");
    std::fs::write(dir.join("ops.json"), r#"[{"name":"Alex","level":4}]"#).unwrap();
    let players = home.json(&["players", "my", "--json"]);
    assert_eq!(players["ops"][0]["name"], "Alex");
    let added = home.run(&["players", "my", "op", "Steve"], 1);
    assert!(text(&added.stderr).contains("start it first"), "{added:?}");
    home.run(&["players", "my", "deop", "Alex"], 0);
    assert_eq!(
        home.json(&["players", "my", "--json"])["ops"],
        Value::Array(Vec::new())
    );
    home.run(&["backup", "my"], 1);

    home.run(&["start", "my"], 0);
    let forged = home.run(&["players", "my", "ban", "a b"], 1);
    assert!(text(&forged.stderr).contains("player name"), "{forged:?}");
    home.run(
        &["players", "my", "kick", "Steve", "--reason", "x\nstop"],
        1,
    );
    home.run(&["players", "my", "whitelist-add", "Steve"], 0);
    let level = dir.join("world/level.dat");
    std::fs::create_dir_all(dir.join("world")).unwrap();
    std::fs::write(&level, "first").unwrap();
    home.run(&["backup", "my"], 0);
    let log = std::fs::read_to_string(dir.join("logs/rml-console.log")).unwrap();
    let typed: Vec<&str> = log.lines().filter(|l| l.starts_with("> ")).collect();
    assert_eq!(
        typed,
        [
            "> whitelist add Steve",
            "> save-off",
            "> save-all flush",
            "> save-on"
        ]
    );
    let backups = home.json(&["backups", "my", "--json"]);
    let id = backups[0]["id"].as_str().unwrap().to_string();
    let refused = home.run(&["restore", "my", "--yes"], 1);
    assert!(
        text(&refused.stderr).contains("stop it first"),
        "{refused:?}"
    );

    // A data pack from a file
    let pack = home.path("pack.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
    zip.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"{}").unwrap();
    zip.finish().unwrap();
    let added = home.run(&["datapack", "add", "my", pack.to_str().unwrap()], 0);
    assert!(text(&added.stderr).contains("reload"), "{added:?}");
    home.run(&["datapack", "disable", "my", "pack"], 0);
    let packs = home.json(&["datapack", "list", "my", "--json"]);
    assert_eq!(packs[0]["enabled"], false);
    home.run(&["datapack", "enable", "my", "pack", "--reload"], 0);
    home.run(&["datapack", "remove", "my", "pack.zip"], 0);
    assert_eq!(
        std::fs::read_dir(dir.join("world/datapacks"))
            .unwrap()
            .count(),
        0
    );

    home.run(&["stop", "my"], 0);
    home.run(&["restore", "my"], 1);
    home.run(&["restore", "my", &id, "--yes"], 0);
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "first");

    // A password from the input, never shown
    let mut edit = home.command(&["edit", "my", "--set-stdin=rcon.password"]);
    edit.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut edit = edit.spawn().unwrap();
    let mut input = edit.stdin.take().unwrap();
    input.write_all(b"hunter2\n").unwrap();
    drop(input);
    let done = edit.wait_with_output().unwrap();
    assert!(done.status.success(), "{done:?}");
    let shown = text(&done.stdout) + &text(&done.stderr);
    assert!(!shown.contains("hunter2"), "{shown}");
    let properties = std::fs::read_to_string(dir.join("server.properties")).unwrap();
    assert!(properties.contains("rcon.password=hunter2"), "{properties}");

    // Before a start
    home.run(&["edit", "my", "--backup-before-start", "2"], 0);
    std::fs::write(&level, "changed").unwrap();
    let started = home.run(&["start", "my"], 0);
    assert!(
        text(&started.stderr).contains("backed up the world"),
        "{started:?}"
    );
    home.run(&["stop", "my"], 0);
    home.run(&["edit", "my", "--unset=backup-before-start"], 0);
}

fn the_version_is_changed() {
    let home = Home::new();
    home.create();
    let version = |id: &str, time: &str| {
        let json = std::fs::read_to_string(home.path("rml/versions/1.20.4/1.20.4.json")).unwrap();
        let mut json: Value = serde_json::from_str(&json).unwrap();
        json["id"] = id.into();
        json["releaseTime"] = time.into();
        let dir = home.path(&format!("rml/versions/{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{id}.json")), json.to_string()).unwrap();
    };
    version("older", "2020-01-01T00:00:00+00:00");
    version("newer", "2025-01-01T00:00:00+00:00");
    let java = std::env::current_exe().unwrap();
    let args = [
        "create",
        "old",
        "--version",
        "older",
        "--accept-eula",
        "--java",
    ];
    home.run(&[&args[..], &[java.to_str().unwrap()]].concat(), 0);
    let done = home.run(&["edit", "old", "--version", "newer"], 0);
    assert!(
        text(&done.stdout).contains("is now Minecraft newer"),
        "{done:?}"
    );
    let refused = home.run(&["edit", "old", "--version", "older"], 1);
    assert!(
        text(&refused.stderr).contains("--allow-downgrade"),
        "{refused:?}"
    );
    home.run(
        &["edit", "old", "--version", "older", "--allow-downgrade"],
        0,
    );
    let status = home.json(&["status", "old", "--json"]);
    assert_eq!(status["config"]["version_id"], "older");
    home.run(&["edit", "old", "--allow-downgrade"], 2);
}

fn icons_are_chosen() {
    let home = Home::new();
    let init = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(home.root.path())
        .env("HOME", home.root.path())
        .env("USERPROFILE", home.root.path())
        .env("XDG_CONFIG_HOME", home.path("config"))
        .env("APPDATA", home.path("config"))
        .env("LOCALAPPDATA", home.path("config"))
        .arg("init")
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");

    let java = std::env::current_exe().unwrap();
    let mut create = vec!["create", "my", "--version", "1.20.4", "--accept-eula"];
    create.extend(["--java", java.to_str().unwrap(), "--icon"]);
    let failed = home.run(&[&create[..], &["nope"]].concat(), 1);
    assert!(text(&failed.stderr).contains("no icon \"nope\""));
    assert!(!home.path("own servers/my").exists());

    home.run(&[&create[..], &["grass"]].concat(), 0);
    let picture = home.path("own servers/my/server-icon.png");
    assert!(picture.is_file());
    let icon = || home.json(&["status", "my", "--json"])["config"]["icon"].clone();
    assert_eq!(icon(), "grass");
    assert!(text(&home.run(&["status", "my"], 0).stdout).contains("icon: grass"));
    assert_eq!(home.json(&["list", "--json"])[0]["config"]["icon"], "grass");

    home.run(&["edit", "my", "--ram=2", "--icon", "nope"], 1);
    assert!(home.json(&["status", "my", "--json"])["config"]["ram"].is_null());
    home.run(&["edit", "my", "--icon", "sword"], 0);
    assert_eq!(icon(), "sword");

    let edited = home.run(&["edit", "my", "--unset", "icon"], 0);
    assert!(edited.stderr.is_empty(), "{edited:?}");
    assert!(icon().is_null() && !picture.exists());

    std::fs::write(&picture, "mine").unwrap();
    let edited = home.run(&["edit", "my", "--icon", "chest"], 0);
    assert!(text(&edited.stderr).contains("your own file"), "{edited:?}");
    assert_eq!(std::fs::read(&picture).unwrap(), b"mine");
}

/// No core is downloaded: what needs none, and what is refused before.
fn cores_are_chosen() {
    let home = Home::new();
    let create = ["create", "my", "--version", "1.20.4", "--accept-eula"];
    let refused = home.run(&[&create[..], &["--core-version", "1"]].concat(), 2);
    assert!(text(&refused.stderr).contains("--core"), "{refused:?}");
    home.run(&[&create[..], &["--core", "spigot"]].concat(), 2);
    let args = ["--core", "vanilla", "--core-version", "1"];
    let refused = home.run(&[&create[..], &args].concat(), 1);
    assert!(text(&refused.stderr).contains("other than vanilla"));
    assert!(!home.path("own servers").exists());

    home.create();
    let plain = |args: &[&str]| text(&home.run(args, 0).stdout);
    assert!(plain(&["list"]).starts_with("my\tMinecraft 1.20.4\tlocalhost"));
    assert!(!plain(&["status", "my"]).contains("core:"));
    let status = home.json(&["status", "my", "--json"]);
    assert_eq!(status["status"]["core"], "vanilla");
    assert!(status["status"]["build"].is_null());

    assert_eq!(
        plain(&["edit", "my", "--core", "vanilla"]).lines().count(),
        1
    );
    let refused = home.run(&["edit", "my", "--update-core"], 1);
    assert!(text(&refused.stderr).contains("is vanilla"), "{refused:?}");
    home.run(&["edit", "my", "--update-core", "--core", "paper"], 2);
    let refused = home.run(&["edit", "my", "--core-version", "1", "--ram", "2"], 1);
    assert!(
        text(&refused.stderr).contains("no builds to choose"),
        "{refused:?}"
    );
    assert!(home.json(&["status", "my", "--json"])["config"]["ram"].is_null());

    // As one that was changed to a core
    let file = home.path("own servers/my/rml-server.json");
    let mut config: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    config["core"] = "paper".into();
    config["core_version"] = "133".into();
    std::fs::write(&file, config.to_string()).unwrap();
    assert!(plain(&["list"]).contains("Minecraft 1.20.4 (Paper"));
    assert!(plain(&["status", "my"]).contains("core: Paper"));
    assert_eq!(home.json(&["list", "--json"])[0]["status"]["core"], "paper");
    // The present choice again
    for same in [&["--core", "paper"][..], &["--core-version", "133"]] {
        let edited = plain(&[&["edit", "my"][..], same].concat());
        assert_eq!(edited.lines().count(), 1, "{edited}");
    }
    let edited = plain(&["edit", "my", "--core", "vanilla", "--ram", "2"]);
    assert!(
        edited.contains("is now Minecraft 1.20.4, vanilla"),
        "{edited}"
    );
    let status = home.json(&["status", "my", "--json"]);
    assert_eq!(status["status"]["core"], "vanilla");
    assert_eq!(status["config"]["ram"], "2");
    let stored: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(stored["core"].is_null() && stored["core_version"].is_null());

    home.run(&["start", "my"], 0);
    let refused = home.run(&["edit", "my", "--core", "paper"], 1);
    assert!(text(&refused.stderr).contains("already running"));
}

/// Without `--public-ip`, which would use the network.
fn addresses_are_shown() {
    let home = Home::new();
    home.create();
    let status = home.json(&["status", "my", "--json"]);
    assert_eq!(
        status["lan_addresses"],
        serde_json::json!([]),
        "localhost only"
    );
    assert!(status["public_address"].is_null());
    home.run(&["edit", "my", "--address", "192.168.7.9"], 0);
    let status = home.json(&["status", "my", "--json"]);
    let lan = format!("192.168.7.9:{}", home.port);
    assert_eq!(status["lan_addresses"][0], lan.as_str());
    assert_eq!(status["networks"][0]["address"], lan.as_str());
    let shown = text(&home.run(&["status", "my"], 0).stdout);
    assert!(shown.contains(&lan), "{shown}");
}

fn waits_for_a_restart() {
    let home = Home::new();
    home.create();
    assert!(home.json(&["status", "my", "--json"])["pending_restart"].is_null());
    home.run(&["start", "my"], 0);
    let status = home.json(&["status", "my", "--json"]);
    assert_eq!(status["pending_restart"]["settings"], serde_json::json!([]));
    home.run(&["edit", "my", "--ram", "3", "--motd", "new"], 0);
    let status = home.json(&["status", "my", "--json"]);
    assert_eq!(status["pending_restart"]["settings"][0], "ram", "{status}");
    assert_eq!(status["pending_restart"]["properties"][0], "motd");
    let shown = text(&home.run(&["status", "my"], 0).stdout);
    assert!(shown.contains("waits for a restart: ram, motd"), "{shown}");

    let properties = home.path("own servers/my/server.properties");
    std::fs::remove_file(&properties).unwrap();
    std::fs::create_dir(&properties).unwrap();
    let status = home.json(&["status", "my", "--json"]);
    assert!(status["pending_restart"]["error"].is_string(), "{status}");
}

fn crash_is_explained() {
    let home = Home::new();
    home.create();
    let crash = |extra: &[&str], code: i32| {
        let mut command = home.command(&[]);
        let envs: Vec<_> = command
            .get_envs()
            .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
            .collect();
        command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command.current_dir(home.root.path()).envs(envs);
        command.args(["crash", "--server", "my"]).args(extra);
        let output = command.stdin(Stdio::null()).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{extra:?} {output:?}");
        output
    };
    let logs = home.path("own servers/my/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("latest.log"),
        "[12:00:00] [Server thread/WARN]: **** FAILED TO BIND TO PORT!\n",
    )
    .unwrap();
    let out = crash(&["--json"], 0);
    let found: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(found["findings"][0]["cause"], "port_in_use", "{found}");
    assert!(text(&out.stderr).contains("did not crash"));
    assert!(text(&crash(&[], 0).stdout).contains("FAILED TO BIND"));
    crash(&["--file", "x"], 2);
}

/// `rml resman`, `rml modrinth` and `rml server install`, without the network.
fn content_is_managed() {
    let home = Home::new();
    home.create();
    let rml = |args: &[&str], code: i32| {
        let mut command = home.command(&[]);
        let envs: Vec<_> = command
            .get_envs()
            .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
            .collect();
        command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command.current_dir(home.root.path()).envs(envs).args(args);
        let output = command.stdin(Stdio::null()).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        text(&output.stdout) + &text(&output.stderr)
    };
    let refused = rml(&["resman", "plugins", "list", "--server", "my"], 1);
    assert!(refused.contains("choose another core first"), "{refused}");

    let file = home.path("own servers/my/rml-server.json");
    let mut config: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    config["core"] = "paper".into();
    std::fs::write(&file, config.to_string()).unwrap();
    let refused = rml(&["resman", "mods", "list", "--server", "my"], 1);
    assert!(refused.contains("not mods"), "{refused}");

    let plugins = home.path("own servers/my/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("Tool.jar"), "not a zip").unwrap();
    assert!(rml(&["resman", "plugins", "list", "--server", "my"], 0).contains("Tool.jar"));
    rml(
        &["resman", "plugins", "disable", "tool", "--server", "my"],
        0,
    );
    assert!(plugins.join("Tool.jar.disabled").is_file());
    let info = rml(&["resman", "plugins", "info", "Tool", "--server", "my"], 0);
    assert!(info.contains("state: disabled"), "{info}");
    rml(
        &["resman", "plugins", "toggle", "Tool.jar", "--server", "my"],
        0,
    );
    rml(
        &["resman", "plugins", "remove", "Tool", "--server", "my"],
        0,
    );
    assert!(!plugins.join("Tool.jar").exists());

    let clash = [
        "modrinth", "install", "x", "--server", "my", "--loader", "paper",
    ];
    assert!(rml(&clash, 2).contains("--loader"));
    rml(&["modrinth", "install", "x", "--yes"], 2);

    std::fs::write(home.path("bad.mrpack"), "not a zip").unwrap();
    let install = ["server", "install", "bad.mrpack", "--name", "pack"];
    assert!(rml(&install, 1).contains("--accept-eula"));
    rml(&[&install[..], &["--accept-eula"]].concat(), 1);
    assert!(!home.path("own servers/pack").exists());
}

/// Only vanilla: the builds of the other cores come from the network.
#[test]
fn builds_of_vanilla_are_none() {
    let root = tempfile::TempDir::new().unwrap();
    let builds = |extra: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_rml"))
            .env("HOME", root.path())
            .env("USERPROFILE", root.path())
            .env("XDG_CONFIG_HOME", root.path().join("config"))
            .env("APPDATA", root.path().join("config"))
            .env("LOCALAPPDATA", root.path().join("config"))
            .args([
                "server",
                "builds",
                "--core",
                "vanilla",
                "--version",
                "1.21.1",
            ])
            .args(extra)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(builds(&["--json"]).trim(), "[]");
    assert!(builds(&[]).contains("no builds"));
}

/// Beta 1.7.3 with a description of it, so that nothing is looked up.
fn beta(home: &Home) -> String {
    let version = home.path("rml/versions/b1.7.3");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(version.join("b1.7.3.json"), r#"{"id":"b1.7.3"}"#).unwrap();
    std::env::current_exe()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string()
}

fn write_jar(path: &Path) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    zip.start_file("Main.class", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"class").unwrap();
    zip.finish().unwrap();
}

fn a_jar_of_your_own() {
    let home = Home::new();
    let java = beta(&home);
    let create = ["create", "my", "--accept-eula", "--java", &java];
    let with = |args: &[&str], code| home.run(&[&create[..], args].concat(), code);
    let refused = |args: &[&str], code, why: &str| {
        let output = with(args, code);
        assert!(text(&output.stderr).contains(why), "{args:?} {output:?}");
    };
    write_jar(&home.path("beta 1.7.3.jar"));
    write_jar(&home.path("core.jar"));
    let jar = ["--jar", "~/beta 1.7.3.jar"];
    refused(&[], 2, "--version");
    refused(
        &["--version", "1.20.4", "--core", "custom"],
        1,
        "needs --jar",
    );
    refused(&[&jar[..], &["--core", "paper"]].concat(), 1, "--core");
    refused(&[&jar[..], &["--core-version", "1"]].concat(), 2, "--jar");
    refused(&["--jar", "none.jar"], 1, "no such file");
    refused(&["--jar", "core.jar"], 1, "--version");
    assert!(!home.path("own servers").exists());

    with(&[&jar[..], &["--gamemode", "creative"]].concat(), 0);
    let dir = home.path("own servers/my");
    assert!(dir.join("beta 1.7.3.jar").is_file());
    let properties = std::fs::read_to_string(dir.join("server.properties")).unwrap();
    assert!(properties.contains("gamemode=1"), "{properties}");
    let list = text(&home.run(&["list"], 0).stdout);
    assert!(list.contains("b1.7.3 (Custom (beta 1.7.3.jar))"), "{list}");
    let json = home.json(&["list", "--json"]);
    assert_eq!(json[0]["jar"], "beta 1.7.3.jar");

    let refused = home.run(&["edit", "my", "--update-core"], 1);
    assert!(text(&refused.stderr).contains("no builds"), "{refused:?}");
    write_jar(&dir.join("other.jar"));
    home.run(&["edit", "my", "--jar", "other.jar"], 0);
    assert_eq!(home.json(&["list", "--json"])[0]["jar"], "other.jar");
}

fn directories_are_adopted() {
    let home = Home::new();
    let java = beta(&home);
    let dir = home.path("own servers/beta 1.7.3");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.jar"), "not a zip").unwrap();
    std::fs::write(dir.join("server.properties"), "# mine\nmotd=kept\n").unwrap();

    let list = home.run(&["list"], 0);
    assert_eq!(text(&list.stdout), "beta 1.7.3\tnot set up\tb1.7.3\t\n");
    let hint = text(&list.stderr);
    let quote = if cfg!(windows) { '"' } else { '\'' };
    let adopt = format!("rml server adopt {quote}beta 1.7.3{quote}");
    assert!(hint.contains(&adopt), "{hint}");
    assert!(!hint.contains("no servers"), "{hint}");
    let json = home.json(&["list", "--json"]);
    assert_eq!(json[0]["found"], true);
    assert_eq!(json[0]["jars"][0], "a.jar");
    assert_eq!(home.json(&["status", "--json"]), serde_json::json!([]));

    let adopt = ["adopt", "beta 1.7.3", "--java", &java];
    let refused = home.run(&adopt, 1);
    assert!(text(&refused.stderr).contains("--accept-eula"));
    assert!(!dir.join("rml-server.json").exists());

    // Installing fails, and everything stays
    let failed = home.run(&[&adopt[..], &["--accept-eula"]].concat(), 1);
    assert!(
        text(&failed.stderr).contains("rml server start"),
        "{failed:?}"
    );
    assert_eq!(std::fs::read(dir.join("a.jar")).unwrap(), b"not a zip");
    assert_eq!(
        std::fs::read_to_string(dir.join("server.properties")).unwrap(),
        "# mine\nmotd=kept\n"
    );
    assert!(dir.join("rml-server.json").is_file());

    let other = home.path("own servers/two");
    std::fs::create_dir_all(&other).unwrap();
    write_jar(&other.join("a.jar"));
    write_jar(&other.join("b.jar"));
    let adopt = ["adopt", "two", "--java", &java, "--accept-eula"];
    let several = home.run(&adopt, 1);
    assert!(
        text(&several.stderr).contains("a.jar, b.jar"),
        "{several:?}"
    );
    let unknown = home.run(&[&adopt[..], &["--jar", "b.jar"]].concat(), 1);
    assert!(text(&unknown.stderr).contains("--version"), "{unknown:?}");
    let args = ["--jar", "b.jar", "--version", "b1.7.3"];
    home.run(&[&adopt[..], &args].concat(), 0);
    let json = home.json(&["status", "two", "--json"]);
    assert_eq!(json["jar"], "b.jar");
}

#[cfg(all(feature = "resman-mods", feature = "resman-plugins"))]
fn resman(home: &Home, args: &[&str], code: i32) -> Output {
    let output = home.rml().arg("resman").args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
    output
}

fn what_a_jar_loads_is_chosen() {
    let home = Home::new();
    let java = beta(&home);
    write_jar(&home.path("core.jar"));
    let create = ["create", "my", "--accept-eula", "--java", &java];
    let jar = ["--jar", "core.jar", "--version", "b1.7.3"];
    home.run(&[&create[..], &jar].concat(), 0);
    let status = || text(&home.run(&["status", "my"], 0).stdout);
    let loads = || home.json(&["status", "my", "--json"])["loads"].clone();
    assert!(status().contains("loads: nothing known; choose with"));
    assert_eq!(loads(), Value::Null);

    home.run(&["edit", "my", "--loads", "fabric"], 0);
    assert!(status().contains("loads: mods of fabric"), "{}", status());
    assert_eq!(loads(), "fabric");
    home.run(&["edit", "my", "--loads", "forge"], 0);
    assert_eq!(loads(), "forge");
    home.run(&["edit", "my", "--loads", "auto"], 0);
    assert_eq!(loads(), Value::Null);

    let dir = home.path("own servers/my");
    #[cfg(all(feature = "resman-mods", feature = "resman-plugins"))]
    {
        let none = resman(&home, &["mods", "list", "--server", "my"], 1);
        assert!(text(&none.stderr).contains("--loads"), "{none:?}");

        std::fs::create_dir(dir.join("mods")).unwrap();
        std::fs::write(dir.join("mods/one.jar"), "").unwrap();
        assert!(status().contains("loads: mods (loader not known)"));
        let mods = resman(&home, &["mods", "list", "--server", "my"], 0);
        assert!(text(&mods.stdout).contains("items: 1"), "{mods:?}");
        let upgrade = ["mods", "upgrade", "--server", "my", "--all", "--check"];
        let unknown = resman(&home, &upgrade, 1);
        let why = text(&unknown.stderr);
        assert!(
            why.contains("--loads <fabric|quilt|neoforge|forge>"),
            "{why}"
        );

        home.run(&["edit", "my", "--loads", "plugins"], 0);
        std::fs::create_dir(dir.join("plugins")).unwrap();
        std::fs::write(dir.join("plugins/two.jar"), "").unwrap();
        let plugins = resman(&home, &["plugins", "list", "--server", "my"], 0);
        assert!(text(&plugins.stdout).contains("two.jar"), "{plugins:?}");
        let wrong = resman(&home, &["mods", "list", "--server", "my"], 1);
        assert!(text(&wrong.stderr).contains("not mods"), "{wrong:?}");
    }

    let refused = home.run(
        &["create", "other", "--version", "1.20.4", "--loads", "mods"],
        1,
    );
    assert!(text(&refused.stderr).contains("--jar"), "{refused:?}");
    assert!(!home.path("own servers/other").exists());

    home.create_named("plain");
    let args = ["edit", "plain", "--loads", "mods", "--motd", "changed"];
    let refused = home.run(&args, 1);
    assert!(
        text(&refused.stderr).contains("custom server"),
        "{refused:?}"
    );
    let properties = home.path("own servers/plain/server.properties");
    let properties = std::fs::read_to_string(properties).unwrap();
    assert!(!properties.contains("changed"), "{properties}");
    assert!(!dir.join("../plain/mods").exists());

    let found = home.path("own servers/found");
    std::fs::create_dir_all(&found).unwrap();
    std::fs::write(found.join("a.jar"), "not a zip").unwrap();
    let adopt = ["adopt", "found", "--java", &java, "--accept-eula"];
    // Installing fails on a jar that is none; the choice stays
    let args = ["--version", "b1.7.3", "--loads", "paper"];
    home.run(&[&adopt[..], &args].concat(), 1);
    assert_eq!(home.json(&["status", "found", "--json"])["loads"], "paper");
}

fn renamed_copied_and_given_a_world() {
    let home = Home::new();
    home.create();
    let edit = [
        "edit",
        "my",
        "--backup-every",
        "6",
        "--backup-every-keep",
        "3",
    ];
    home.run(&edit, 0);
    let config = |name: &str| home.json(&["status", name, "--json"])["config"].clone();
    assert_eq!(config("my")["backup_every_hours"], 6);
    assert_eq!(config("my")["backup_every_keep"], 3);
    let status = text(&home.run(&["status", "my"], 0).stdout);
    assert!(status.contains("every 6 h") && status.contains("keeping 3"));
    home.run(&["edit", "my", "--backup-every", "off"], 0);
    home.run(&["edit", "my", "--unset", "backup-every-keep"], 0);
    assert_eq!(config("my")["backup_every_hours"], Value::Null);
    assert_eq!(config("my")["backup_every_keep"], Value::Null);
    home.run(&["edit", "my", "--backup-every", "721"], 2);

    // A world from a folder, asked about unless --yes
    let world = home.path("elsewhere/nice");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), "new").unwrap();
    let level = home.path("own servers/my/world/level.dat");
    std::fs::create_dir_all(level.parent().unwrap()).unwrap();
    std::fs::write(&level, "old").unwrap();
    let import = ["world", "import", "my", world.to_str().unwrap()];
    let refused = home.run(&import, 1);
    assert!(text(&refused.stderr).contains("--yes"), "{refused:?}");
    assert_eq!(std::fs::read(&level).unwrap(), b"old");
    let done = home.run(&[&import[..], &["--yes"]].concat(), 0);
    assert!(text(&done.stdout).contains("replaced world is backup"));
    assert_eq!(std::fs::read(&level).unwrap(), b"new");

    home.run(&["rename", "my", "other"], 0);
    assert!(home.path("own servers/other/rml-server.json").is_file());
    assert!(!home.path("own servers/my").exists());
    let copied = text(&home.run(&["clone", "other", "my"], 0).stdout);
    let port = home.json(&["status", "my", "--json"])["status"]["port"]
        .as_u64()
        .unwrap();
    assert_ne!(port, u64::from(home.port));
    assert!(copied.contains(&format!("port {port}")), "{copied}");
    let taken = home.run(&["rename", "my", "other"], 1);
    assert!(text(&taken.stderr).contains("already exists"));

    #[cfg(all(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders",
        feature = "resman-worlds"
    ))]
    {
        // Files are put where they belong in a server
        let pack = home.path("pack.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
        for name in ["pack.mcmeta", "data/a/b.json"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"{}").unwrap();
        }
        zip.finish().unwrap();
        let add = ["add", "pack.zip", "--server", "my"];
        let output = home.rml().arg("resman").args(add).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            home.path("own servers/my/world/datapacks/pack.zip")
                .is_file()
        );
        let add = ["add", world.to_str().unwrap(), "--server", "my"];
        let output = home.rml().arg("resman").args(add).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(text(&output.stderr).contains("server world import"));
    }
}

fn made_of_an_instance() {
    let home = Home::new();
    let rml = |args: &[&str], code: i32| {
        let output = home
            .rml()
            .env("RML_MODRINTH_API", "http://127.0.0.1:9")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    };
    rml(&["instance", "create", "fun", "--version", "1.20.4"], 0);
    let world = home.path("rml/instances/fun/saves/nice");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), "mine").unwrap();
    let java = std::env::current_exe().unwrap();
    let port = home.port.to_string();
    let create = [
        "server",
        "create",
        "my",
        "--from-instance",
        "fun",
        "--world",
        "nice",
        "--accept-eula",
        "--port",
        &port,
        "--java",
        java.to_str().unwrap(),
    ];
    rml(&[&create[..], &["--version", "1.20.4"]].concat(), 2);
    let made = rml(&create, 0);
    assert!(text(&made.stdout).contains("created 'my'"), "{made:?}");
    let dir = home.path("own servers/my");
    assert_eq!(std::fs::read(dir.join("world/level.dat")).unwrap(), b"mine");
    assert_eq!(std::fs::read(dir.join("server.jar")).unwrap(), b"abc");
}
