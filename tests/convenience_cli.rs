//! Export, import, shortcuts, playtime, wrappers and `clean` through the binary.
//! Every run gets its own home directory; nothing starts a real game.
#![cfg(feature = "instances")]

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

struct Home {
    root: TempDir,
    api: Option<String>,
}

impl Home {
    fn new() -> Self {
        Self {
            root: TempDir::new().unwrap(),
            api: None,
        }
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
            // Not the password store of whoever runs the tests
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            // Nothing may reach the real service
            .env(
                "RML_MODRINTH_API",
                self.api.as_deref().unwrap_or("http://127.0.0.1:9"),
            )
            .args(args)
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    fn json(&self, args: &[&str], code: i32) -> serde_json::Value {
        serde_json::from_slice(&self.run(args, code).stdout).unwrap()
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

    /// A version `test` with everything it needs on disk.
    #[cfg(unix)]
    fn install_version(&self) {
        let index = r#"{"objects":{}}"#;
        self.write("rml/assets/indexes/test.json", index);
        self.write(
            "rml/versions/test/test.json",
            r#"{"id":"test","mainClass":"Main","assetIndex":{"id":"test"},
                "libraries":[{"name":"g:kept:1"}],
                "downloads":{"client":{"url":"http://127.0.0.1:9/client"}},
                "javaVersion":{"component":"java-runtime-test","majorVersion":99}}"#,
        );
        self.write("rml/versions/test/test.jar", "client");
        self.write("rml/libs/g/kept/1/kept-1.jar", "library");
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(unix)]
fn script(home: &Home, path: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let file = home.write(path, &format!("#!/bin/sh\n{body}\n"));
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    file.to_str().unwrap().to_string()
}

#[cfg(unix)]
#[test]
fn wrapper_and_variables() {
    let home = Home::new();
    home.install_version();
    let java = script(&home, "java", "echo \"game $GREETING\"; exit 5");
    let wrapper = script(
        &home,
        "my wrapper",
        "echo \"wrapped $1\"; shift; exec \"$@\"",
    );
    let quoted = format!("'{wrapper}' 'a b'");
    home.run(
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            &java,
            "--wrapper",
            &quoted,
            "--env",
            "GREETING=hello there",
        ],
        0,
    );
    let shown = home.json(&["instance", "show", "fun", "-j"], 0);
    assert_eq!(shown["config"]["wrapper"], quoted.as_str());
    assert_eq!(shown["config"]["env"]["GREETING"], "hello there");

    let command = text(
        &home
            .run(&["run", "fun", "--offline", "--just-command"], 0)
            .stdout,
    );
    let start = format!("GREETING=\"hello there\" \"{wrapper}\" \"a b\" ");
    assert!(command.starts_with(&start), "{command}");
    // The printed command does the same when a shell runs it
    let shell = Command::new("sh").args(["-c", &command]).output().unwrap();
    assert_eq!(text(&shell.stdout), "wrapped a b\ngame hello there\n");
    assert_eq!(shell.status.code(), Some(5));

    // The exit status of the game comes through the wrapper
    let played = home.run(&["run", "fun", "--offline"], 5);
    assert_eq!(text(&played.stdout), "wrapped a b\ngame hello there\n");
    let played = home.run(&["run", "fun", "--offline", "--env", "GREETING=bye"], 5);
    assert!(text(&played.stdout).contains("game bye"));
    let played = home.run(&["run", "fun", "--offline", "--wrapper", ""], 5);
    assert_eq!(text(&played.stdout), "game hello there\n");

    let missing = home.run(&["run", "fun", "--offline", "--wrapper", "no-such-tool"], 1);
    assert!(text(&missing.stderr).contains("wrapper \"no-such-tool\" not found"));
    home.run(&["run", "fun", "--env", "1BAD=x"], 2);
    home.run(&["instance", "edit", "fun", "--wrapper", "./relative"], 1);

    // `run` reads them from the instance file and accepts them itself
    let instance = home.path("rml/instances/fun");
    let run = home.run(&["run", "--instance", instance.to_str().unwrap()], 5);
    assert!(text(&run.stdout).contains("game hello there"));
    let run = home.run(
        &["run", "test", "--java", &java, "--env", "GREETING=direct"],
        5,
    );
    assert!(text(&run.stdout).contains("game direct"));
    let command = home.run(
        &["run", "test", "--just-command", "--wrapper", "env -u X"],
        0,
    );
    assert!(text(&command.stdout).starts_with("env -u X "));

    let set = [
        "--window=1280x720",
        "--betafix",
        "--spawn-path=./",
        "--auth-path=~/a",
    ];
    home.run(&[&["instance", "edit", "fun"], &set[..]].concat(), 0);
    let shown = home.json(&["instance", "show", "fun", "-j"], 0);
    assert_eq!(shown["config"]["window"], "1280x720");
    assert_eq!(shown["config"]["betafix"], true);
    assert_eq!(shown["config"]["spawn_path"], "./");
    home.run(&["instance", "edit", "fun", "--window", "0x5"], 2);
    let unset = "window,betafix,spawn-path,auth-path";
    home.run(&["instance", "edit", "fun", "--unset", unset], 0);
    let shown = home.json(&["instance", "show", "fun", "-j"], 0);
    assert!(shown["config"].get("window").is_none() && shown["config"]["betafix"].is_null());
    home.run(&["instance", "edit", "fun", "--unset", "wrapper,env"], 0);
    let shown = home.json(&["instance", "show", "fun", "-j"], 0);
    assert!(shown["config"].get("wrapper").is_none() && shown["config"].get("env").is_none());
}

#[cfg(unix)]
#[test]
fn playtime_is_counted_for_every_session() {
    let home = Home::new();
    home.install_version();
    let java = script(&home, "java", "sleep 2");
    home.run(
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            &java,
        ],
        0,
    );
    assert_eq!(
        text(&home.run(&["instance", "list"], 0).stdout),
        "fun\tMinecraft test\n"
    );
    let before = home.json(&["instance", "playtime", "fun", "-j"], 0);
    assert_eq!(before["launches"], 0);
    assert!(before["last_played"].is_null());

    // Two sessions at once
    let mut games: Vec<_> = (0..2)
        .map(|_| {
            home.command(&["run", "fun", "--offline"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    for game in &mut games {
        assert!(game.wait().unwrap().success());
    }
    let played = home.json(&["instance", "playtime", "-j"], 0);
    assert_eq!(played[0]["name"], "fun");
    assert_eq!(played[0]["launches"], 2);
    let total = played[0]["total_seconds"].as_u64().unwrap();
    assert!((4..=20).contains(&total), "{total}");
    let listed = home.json(&["instance", "list", "-j"], 0);
    assert_eq!(listed[0]["playtime"]["launches"], 2);
    let shown = text(&home.run(&["instance", "show", "fun"], 0).stdout);
    assert!(shown.contains("playtime: ") && shown.contains("last played: "));
    assert!(text(&home.run(&["instance", "list"], 0).stdout).contains("\tplayed "));

    // A killed launcher adds no more than it had saved
    let mut game = home
        .command(&["run", "fun", "--offline"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let sessions = home.path("rml/instances/fun/rml-playtime/sessions");
    // Its files are there a moment before the launch is counted
    let totals = home.path("rml/instances/fun/rml-playtime/total.json");
    let start = std::time::Instant::now();
    while !std::fs::read_to_string(&totals)
        .unwrap()
        .contains(r#""launches":3"#)
    {
        assert!(start.elapsed().as_secs() < 20, "not counted");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    game.kill().unwrap();
    game.wait().unwrap();
    let after = home.json(&["instance", "playtime", "fun", "-j"], 0);
    assert_eq!(after["launches"], 3);
    assert_eq!(after["total_seconds"], total);
    home.run(&["run", "fun", "--offline"], 0);
    assert_eq!(std::fs::read_dir(&sessions).unwrap().count(), 0);

    // A copy starts from nothing
    home.run(&["instance", "clone", "fun", "copy"], 0);
    let copy = home.json(&["instance", "playtime", "copy", "-j"], 0);
    assert_eq!(copy["launches"], 0);
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn shortcuts() {
    let home = Home::new();
    std::fs::create_dir(home.path("Desktop")).unwrap();
    home.run(
        &["instance", "create", "My pack $1", "--version", "1.21.1"],
        0,
    );
    home.run(&["instance", "shortcut", "My pack $1", "--desktop"], 0);
    let file = "rml-instance-My_20pack_20_241.desktop";
    let menu = home.path("data/applications").join(file);
    let desktop = home.path("Desktop").join(file);
    let entry = std::fs::read_to_string(&menu).unwrap();
    assert_eq!(entry, std::fs::read_to_string(&desktop).unwrap());
    let launcher = env!("CARGO_BIN_EXE_rml");
    assert!(
        entry.contains(&format!(
            "Exec={launcher} run --instance-name \"My pack \\\\$1\"\n"
        )),
        "{entry}"
    );
    assert!(entry.contains("Name=My pack $1\n"));

    home.run(&["instance", "shortcut", "My pack $1", "--remove"], 0);
    assert!(!menu.exists() && !desktop.exists());

    // Someone else's file of that name is neither replaced nor removed
    home.write(&format!("data/applications/{file}"), "[Desktop Entry]\n");
    for args in [
        &["instance", "shortcut", "My pack $1"][..],
        &["instance", "shortcut", "My pack $1", "--remove"],
    ] {
        let refused = home.run(args, 1);
        assert!(text(&refused.stderr).contains("not made for this instance"));
    }
    home.run(&["instance", "delete", "My pack $1", "--yes"], 0);
    assert!(menu.exists());

    home.run(&["instance", "create", "fun", "--version", "1.21.1"], 0);
    home.run(&["instance", "shortcut", "fun"], 0);
    home.run(&["instance", "delete", "fun", "--yes"], 0);
    assert!(
        !home
            .path("data/applications/rml-instance-fun.desktop")
            .exists()
    );
}

#[test]
fn prism_instances_are_imported() {
    let home = Home::new();
    home.write(
        "prism/instance.cfg",
        "name=Old pack\nOverrideCommands=true\nPreLaunchCommand=touch /tmp/never\n",
    );
    home.write(
        "prism/mmc-pack.json",
        r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"}]}"#,
    );
    home.write("prism/minecraft/options.txt", "fov:90");
    let done = home.run(&["instance", "import", "prism"], 0);
    assert!(text(&done.stderr).contains("not imported: command PreLaunchCommand"));
    assert!(text(&done.stdout).contains("created 'Old pack'"));
    let shown = home.json(&["instance", "show", "Old pack", "-j"], 0);
    assert!(shown["config"].get("wrapper").is_none());
    home.run(&["instance", "import", "prism"], 1);

    home.write(
        "prism/mmc-pack.json",
        r#"{"components":[{"uid":"net.minecraft","version":"1.12.2"},{"uid":"net.minecraftforge","version":"14.23.5.2859"}]}"#,
    );
    if cfg!(feature = "forge") {
        home.run(&["instance", "import", "prism", "--name", "forge"], 0);
        let shown = home.json(&["instance", "show", "forge", "-j"], 0);
        assert_eq!(shown["config"]["forge"], "14.23.5.2859");
    } else {
        home.run(&["instance", "import", "prism", "--name", "forge"], 1);
    }

    home.write(
        "prism/mmc-pack.json",
        r#"{"components":[{"uid":"net.minecraft","version":"1.12.2"},{"uid":"com.mumfrey.liteloader","version":"1"}]}"#,
    );
    let refused = home.run(&["instance", "import", "prism", "--name", "lite"], 1);
    assert!(text(&refused.stderr).contains("unsupported: "));
}

#[cfg(unix)]
#[test]
fn an_installed_version_still_starts_after_clean() {
    let home = Home::new();
    home.install_version();
    let java = script(&home, "java", "echo started");
    home.run(
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            &java,
        ],
        0,
    );
    let unused = home.write("rml/libs/g/unused/1/unused-1.jar", "old");
    let runtime = home.write("rml/runtime/java-runtime-old/.version", "1");
    home.write("rml/runtime/java-runtime-old/bin/java", "java");
    home.write("rml/runtime/java-runtime-old/.manifest.json", "{}");

    let preview = text(&home.run(&["clean"], 0).stdout);
    assert!(preview.contains("unused-1.jar") && preview.contains("--yes"));
    home.run(&["clean", "--dry-run"], 0);
    assert!(unused.exists() && runtime.exists());
    home.run(&["clean", "--dry-run", "--yes"], 2);

    let done = home.json(&["clean", "--yes", "-j"], 0);
    assert_eq!(done["dry_run"], false);
    assert_eq!(done["items"].as_array().unwrap().len(), 2);
    assert!(!unused.exists() && !runtime.exists());
    let played = home.run(&["run", "fun", "--offline"], 0);
    assert_eq!(text(&played.stdout), "started\n");
    assert!(!text(&played.stderr).contains("incomplete"));
    assert!(text(&home.run(&["clean"], 0).stdout).contains("nothing to remove"));
}

#[test]
fn a_closed_pipe_ends_the_launcher_quietly() {
    let home = Home::new();
    home.run(&["instance", "create", "fun", "--version", "1.21.1"], 0);
    for args in [&["instance", "list"][..], &["--version"], &[]] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = home.command(args).stdout(writer).output().unwrap();
        let errors = text(&output.stderr);
        assert!(!errors.contains("panicked"), "{args:?}: {errors}");
        assert_ne!(output.status.code(), Some(101), "{args:?}");
    }
}

#[cfg(all(feature = "modrinth", feature = "fabric"))]
mod export {
    use super::*;
    use rmlib::extra::modrinth::hash;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::path::Path;

    fn tree(dir: &Path) -> BTreeMap<String, String> {
        fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(root, &path, out);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    out.insert(
                        name.replace('\\', "/"),
                        text(&std::fs::read(&path).unwrap()),
                    );
                }
            }
        }
        let mut out = BTreeMap::new();
        visit(dir, dir, &mut out);
        out
    }

    /// Knows the files `jars`, whose content is their name.
    fn serve(jars: &'static [&'static str]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let url = base.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() <= 2 {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let path = request.split(' ').nth(1).unwrap_or_default();
                let body = if path == "/version_files" {
                    let known: serde_json::Map<String, Value> = jars
                        .iter()
                        .map(|jar| {
                            let sha1 = hash::sha1_bytes(jar.as_bytes());
                            let version = json!({"id": jar, "files": [{
                                "filename": jar, "url": format!("{url}/{jar}"),
                                "hashes": {"sha1": sha1,
                                    "sha512": hash::sha512_bytes(jar.as_bytes())},
                            }]});
                            (sha1, version)
                        })
                        .collect();
                    Value::from(known).to_string()
                } else {
                    path.trim_start_matches('/').to_string()
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        base
    }

    #[test]
    fn an_export_is_imported_with_the_same_content() {
        let mut home = Home::new();
        home.api = Some(serve(&["a.jar", "b.jar"]));
        home.run(
            &[
                "instance",
                "create",
                "fun",
                "--version",
                "1.21.1",
                "--fabric",
                "0.16.0",
                "--ram",
                "3G",
                "--username",
                "SecretName",
            ],
            0,
        );
        let put = |path: &str, content: &str| {
            home.write(&format!("rml/instances/fun/{path}"), content);
        };
        let exported = [
            ("mods/a.jar", "a.jar"),
            ("mods/b.jar.disabled", "b.jar"),
            ("mods/own.jar", "mine"),
            ("config/sub/x.toml", "x=1"),
            ("resourcepacks/r.zip", "pack"),
            ("options.txt", "fov:90\n"),
            ("servers.dat", "servers"),
        ];
        for (path, content) in exported {
            put(path, content);
        }
        let options = "lastServer:secret.example\nfov:90\nsoundDevice:Alex's headset\n";
        put("options.txt", options);
        for private in [
            "saves/w/level.dat",
            "logs/latest.log",
            "screenshots/1.png",
            "rml-backups/worlds/w/1.zip",
            ".rml/snapshots/1",
            "config/usercache.json",
            "config/debug.log",
            "ely-site.json",
        ] {
            put(private, "private");
        }

        for include in [
            "saves",
            "rml.json",
            "../fun",
            "logs",
            "missing",
            "ely-site.json",
        ] {
            home.run(&["instance", "export", "fun", "--include", include], 1);
        }
        assert!(!home.path("fun.mrpack").exists());
        home.run(
            &[
                "instance",
                "export",
                "fun",
                "--version",
                "2.0",
                "--include",
                "servers.dat",
            ],
            0,
        );
        // The default name is not overwritten
        home.run(&["instance", "export", "fun"], 1);

        let file = std::fs::File::open(home.path("fun.mrpack")).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        zip.by_name("modrinth.index.json")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        assert!(!manifest.contains("SecretName"), "{manifest}");
        let manifest: Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(manifest["formatVersion"], 1);
        assert_eq!(manifest["game"], "minecraft");
        assert_eq!(manifest["versionId"], "2.0");
        assert_eq!(
            manifest["dependencies"],
            json!({"minecraft": "1.21.1", "fabric-loader": "0.16.0"})
        );
        let files = manifest["files"].as_array().unwrap();
        let paths: Vec<_> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["mods/a.jar", "mods/b.jar.disabled"]);
        assert_eq!(files[0]["fileSize"], 5);
        assert_eq!(
            files[0]["hashes"]["sha512"],
            hash::sha512_bytes(b"a.jar").as_str()
        );

        // Only the copy in the pack loses the private lines
        let kept = std::fs::read(home.path("rml/instances/fun/options.txt")).unwrap();
        assert_eq!(text(&kept), options);

        home.run(&["instance", "install", "fun.mrpack", "--name", "copy"], 0);
        let mut copy = tree(&home.path("rml/instances/copy"));
        copy.remove("rml.json").unwrap();
        copy.remove("rml-pack.json").unwrap();
        let wanted: BTreeMap<String, String> = exported
            .iter()
            .map(|(path, content)| (path.to_string(), content.to_string()))
            .collect();
        assert_eq!(copy, wanted);
        let shown = home.json(&["instance", "show", "copy", "-j"], 0);
        assert_eq!(shown["config"]["fabric"], "0.16.0");
    }
}

#[cfg(unix)]
#[test]
fn the_default_account_plays_when_no_name_is_given() {
    let home = Home::new();
    home.install_version();
    // With the name of the player on the command line
    let json = std::fs::read_to_string(home.path("rml/versions/test/test.json")).unwrap();
    home.write(
        "rml/versions/test/test.json",
        &json.replacen(
            '{',
            r#"{"minecraftArguments":"--username ${auth_player_name}","#,
            1,
        ),
    );
    let line = |extra: &[&str]| {
        let base = ["run", "test", "--just-command", "--java", "java"];
        let out = home.run(&[&base[..], extra].concat(), 0);
        String::from_utf8(out.stdout).unwrap()
    };
    let before = line(&[]);

    home.run(&["profiles", "set-default", "--offline", "Guest_7"], 0);
    let shown = home.json(&["profiles", "default", "--json"], 0);
    assert_eq!(shown["default"]["username"], "Guest_7");
    assert_eq!(
        home.json(&["profiles", "list", "--offline", "-j"], 0)[0],
        "Guest_7"
    );
    assert_ne!(line(&[]), before);
    assert!(!line(&["--username", "Other"]).contains("Guest_7"));

    home.run(&["profiles", "remove-offline", "Guest_7"], 0);
    assert!(home.json(&["profiles", "default", "-j"], 0)["default"].is_null());
    assert_eq!(line(&[]), before);
    home.run(&["profiles", "remove-offline", "Guest_7"], 1);
    home.run(&["profiles", "set-default", "Nobody"], 1);
    home.run(&["profiles", "add-offline", "Guest_7"], 0);
    home.run(&["profiles", "clear-default"], 0);
}

#[test]
fn config_show_counts_sizes_only_when_asked() {
    let home = Home::new();
    home.write("rml/libs/a/lib.jar", "12345");
    assert!(home.json(&["config", "show"], 0).get("sizes").is_none());
    let shown = home.json(&["config", "show", "--sizes"], 0);
    assert_eq!(shown["sizes"]["libs"]["bytes"], 5);
    assert_eq!(shown["sizes"]["libs"]["files"], 1);
    assert_eq!(shown["sizes"]["versions"]["bytes"], 0);
}

#[cfg(all(unix, not(target_os = "macos"), any(feature = "gui", feature = "tui")))]
#[test]
fn the_menu_entry_is_made_and_removed() {
    let home = Home::new();
    let entry = home.path("data/applications/rml.desktop");
    let icon = home.path("data/icons/hicolor/scalable/apps/rml.svg");
    home.run(&["menu-entry"], 0);
    home.run(&["menu-entry"], 0);
    let text = std::fs::read_to_string(&entry).unwrap();
    assert!(text.contains("X-RML-Launcher=true"), "{text}");
    assert!(text.contains(env!("CARGO_BIN_EXE_rml")), "{text}");
    assert!(icon.is_file());
    home.run(&["menu-entry", "--remove"], 0);
    assert!(!entry.exists() && !icon.exists());
    home.run(&["menu-entry", "--remove"], 0);
    // Of someone else
    let foreign = home.write("data/applications/rml.desktop", "[Desktop Entry]\n");
    home.run(&["menu-entry"], 1);
    home.run(&["menu-entry", "--remove"], 1);
    assert_eq!(
        std::fs::read_to_string(foreign).unwrap(),
        "[Desktop Entry]\n"
    );
}

#[cfg(all(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds"
))]
#[test]
fn files_of_any_kind_are_added() {
    use std::io::Write;
    let home = Home::new();
    let zip = |name: &str, files: &[&str]| {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(home.path(name)).unwrap());
        for file in files {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"{}").unwrap();
        }
        zip.finish().unwrap();
    };
    zip("mod.jar", &["fabric.mod.json"]);
    zip("look.zip", &["pack.mcmeta", "assets/a/b.json"]);
    zip("light.zip", &["shaders/final.fsh"]);
    zip("world.zip", &["nice/level.dat"]);
    zip("data.zip", &["pack.mcmeta", "data/a/b.json"]);
    home.write("notes.txt", "hello");
    let files = ["mod.jar", "look.zip", "light.zip", "world.zip"];
    let add = ["resman", "add", "--game-path", "game"];
    home.run(&[&add[..], &files].concat(), 0);
    for path in [
        "game/mods/mod.jar",
        "game/resourcepacks/look.zip",
        "game/shaderpacks/light.zip",
        "game/saves/nice/level.dat",
    ] {
        assert!(home.path(path).is_file(), "{path}");
    }
    let refused = [&add[..], &["notes.txt", "data.zip", "mod.jar", "--json"]].concat();
    let json = home.json(&refused, 1);
    let errors: Vec<&str> = json["failed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["error"].as_str().unwrap())
        .collect();
    assert!(errors[0].contains("nothing tells"), "{errors:?}");
    assert!(errors[1].contains("--server"), "{errors:?}");
    assert!(errors[2].contains("already"), "{errors:?}");
    // A second world of the name gets a number
    home.run(
        &[
            "resman",
            "worlds",
            "import",
            "world.zip",
            "--game-path",
            "game",
        ],
        0,
    );
    assert!(home.path("game/saves/nice (2)/level.dat").is_file());
    let taken = ["resman", "worlds", "import", "world.zip", "--name", "nice"];
    home.run(&[&taken[..], &["--game-path", "game"]].concat(), 1);
}
