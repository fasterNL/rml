//! What files, game directories and Modrinth say cannot control the terminal. Every
//! run gets its own home directory, and Modrinth is a local server.
#![cfg(all(feature = "instances", feature = "modrinth"))]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use rmlib::extra::modrinth::hash;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Moves the cursor a line up, so that the text covers what is there.
const UP: &str = "\u{1b}[1A";

/// Shows what follows from right to left. Windows has files of such names.
const RTL: char = '\u{202e}';

struct Home {
    root: TempDir,
    api: String,
}

impl Home {
    fn new(answers: Vec<(String, Value)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let answers = answers.into_iter().collect();
        std::thread::spawn(move || serve(&listener, &answers));
        let root = TempDir::new().unwrap();
        Self { root, api }
    }

    fn output(&self, args: &[&str], code: i32) -> Output {
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        for key in [
            "VERSIONS",
            "ASSETS",
            "LIBS",
            "AUTH",
            "RUNTIME",
            "INSTANCES",
            "SERVERS",
        ] {
            command.env_remove(format!("RML_{key}_PATH"));
        }
        let output = command
            .current_dir(root)
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("APPDATA", root.join("config"))
            .env("LOCALAPPDATA", root.join("config"))
            .env("RML_MODRINTH_API", &self.api)
            // Not the password store of whoever runs the tests
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    fn run(&self, args: &[&str], code: i32) -> String {
        let output = self.output(args, code);
        let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        // Not every sequence: `rml` itself prints those of colours
        assert!(!text.contains(UP), "{args:?} {text:?}");
        assert!(!text.contains(RTL), "{args:?} {text:?}");
        text
    }

    fn write(&self, path: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    /// Every command prints its text, and nothing else of what is not safe.
    fn check(&self, runs: &[(&[&str], i32, &str)]) {
        for (args, code, expected) in runs {
            let printed = self.run(args, *code);
            assert!(printed.contains(expected), "{args:?} {printed:?}");
        }
    }

    fn pack(&self, version: &str, files: Value) -> String {
        let path = self.root.path().join(format!("{version}.mrpack"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", options).unwrap();
        let mut dependencies = json!({"minecraft": format!("{UP}1.21.1")});
        if cfg!(feature = "fabric") {
            dependencies["fabric-loader"] = format!("{UP}0.16.0").into();
        }
        let manifest = json!({
            "name": format!("{UP}Fun"), "versionId": format!("{UP}{version}"), "files": files,
            "dependencies": dependencies,
        });
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        zip.start_file("overrides/config/a.txt", options).unwrap();
        zip.write_all(version.as_bytes()).unwrap();
        zip.finish().unwrap();
        path.to_str().unwrap().to_string()
    }
}

fn serve(listener: &TcpListener, answers: &HashMap<String, Value>) {
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut request, mut length) = (String::new(), 0);
        reader.read_line(&mut request).unwrap();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() <= 2 {
                break;
            }
            if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        reader.read_exact(&mut vec![0; length]).unwrap();
        let path = request.split([' ', '?']).nth(1).unwrap();
        let (status, body) = match answers.get(path) {
            Some(answer) => (200, answer.to_string()),
            None => (404, String::new()),
        };
        let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}", body.len());
        let _ = stream.write_all(format!("{head}\r\nConnection: close\r\n\r\n{body}").as_bytes());
    }
}

fn version(number: &str, day: u32, file: &str) -> Value {
    json!({
        "id": format!("v{day}"), "project_id": "P", "name": format!("{UP}Name"),
        "version_number": number, "version_type": "release",
        "game_versions": ["1.21.1"], "loaders": ["fabric"],
        "date_published": format!("2024-01-{day:02}T00:00:00Z"),
        "files": [{
            "filename": file, "primary": true, "url": "http://127.0.0.1:9/file",
            "hashes": {"sha1": "0".repeat(40), "sha512": "0".repeat(128)},
        }],
        "dependencies": [{
            "project_id": format!("{UP}Q"), "version_id": format!("{UP}w1"),
            "dependency_type": format!("{UP}optional"),
        }],
    })
}

#[test]
fn what_modrinth_says() {
    let title = format!("{UP}Fun");
    let lines = format!("{UP}one\n\ntwo");
    let project = json!({
        "id": "P", "slug": format!("{UP}fun"), "title": title, "description": lines,
        "project_type": format!("{UP}mod"), "loaders": [format!("{UP}fabric")],
        "game_versions": [format!("{UP}1.21.1")],
        "license": {"id": format!("{UP}MIT"), "name": format!("{UP}MIT License")},
    });
    let hit = json!({
        "project_id": "P", "slug": "fun", "title": title, "description": lines,
        "project_type": "mod", "author": "me", "categories": [], "versions": [],
        "downloads": 1, "follows": 1, "date_created": "", "date_modified": "",
    });
    let user = json!({"id": "U", "username": "me", "name": format!("{UP}Me"), "bio": lines});
    let members = json!([{"team_id": "T", "user": user, "role": format!("{UP}Owner")}]);
    let mut release = version(&format!("{UP}1.0"), 1, &format!("{UP}fun.jar"));
    release["game_versions"] = json!(["1.21.1", format!("{UP}1.22")]);
    let sha1 = hash::sha1_bytes(b"fun");
    let home = Home::new(
        [
            (
                "/search",
                json!({"hits": [hit], "offset": 0, "limit": 20, "total_hits": 1}),
            ),
            ("/project/fun", project.clone()),
            ("/project/P", project.clone()),
            ("/project/P/version", json!([release])),
            ("/project/P/members", members.clone()),
            ("/team/T/members", members),
            ("/user/me", user),
            ("/user/me/projects", json!([project])),
            ("/version/v1", release.clone()),
            (
                "/tag/category",
                json!([{"name": format!("{UP}magic"), "project_type": format!("{UP}mod")}]),
            ),
            (
                "/tag/loader",
                json!([{"name": format!("{UP}forge"), "supported_project_types": [UP, "mod"]}]),
            ),
            (
                "/tag/game_version",
                json!([{"version": format!("{UP}1.21"), "version_type": format!("{UP}release")}]),
            ),
            ("/tag/project_type", json!([format!("{UP}plugin")])),
            (&format!("/version_file/{sha1}"), release),
        ]
        .map(|(path, answer)| (path.to_string(), answer))
        .into(),
    );
    for (args, expected) in [
        (&["search", "fun"][..], "- Fun (fun) [mod]"),
        (&["search", "fun"], "    one two\n"),
        (&["project", "fun"], " Fun (fun)\n"),
        (&["project", "fun"], " MIT License (MIT)\n"),
        (&["project", "fun"], "description: one two\n"),
        (&["project-by-hash", &sha1], " Fun (fun) "),
        (
            &["versions", "fun"],
            "- 1.0 [release] v1 — mc: 1.21.1,1.22, ",
        ),
        (&["version", "v1"], " Name (1.0)\n"),
        (&["version", "v1"], " fun.jar ("),
        (&["version-by-hash", &sha1], " Name (1.0) "),
        (&["members", "fun"], "- Me — role: Owner\n"),
        (&["team", "T"], "- Me — role: Owner\n"),
        (&["user", "me"], " Me (me)\n"),
        (&["user", "me"], " one two\n"),
        (&["user-projects", "me"], "- Fun (fun) [mod]"),
        (&["project", "fun"], " loaders:     fabric\n"),
        (&["project", "fun"], " game vers:   1.21.1\n"),
        (&["deps", "fun"], "- [optional] project: Q, version: w1\n"),
        (&["tags", "categories"], "- magic [mod]\n"),
        (&["tags", "loaders"], "- forge (, mod)\n"),
        (
            &["tags", "game-versions"],
            "- 1.21 (release, major: false)\n",
        ),
        (&["tags", "project-types"], "- plugin\n"),
    ] {
        let printed = home.run(&[&["modrinth"], args].concat(), 0);
        assert!(printed.contains(expected), "{args:?} {printed:?}");
    }
    let output = home.output(&["modrinth", "--json", "project", "fun"], 0);
    let project: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(project["title"], title);

    #[cfg(feature = "resman-mods")]
    {
        std::fs::write(home.root.path().join("fun.jar"), "fun").unwrap();
        let update = ["resman", "mods", "update", "--file", "fun.jar"];
        let update = [&update[..], &["--game-version", "1.21.1", "--check"]].concat();
        let printed = home.run(&update, 0);
        assert!(printed.contains("installed 1.0, latest 1.0"), "{printed:?}");
    }
}

#[test]
fn a_modpack_and_its_plans() {
    let home = Home::new(Vec::new());
    let one = home.pack("1.0", json!([]));
    let two = home.pack(
        "2.0",
        json!([{
            "path": format!("mods/{UP}b.jar"),
            "downloads": ["http://127.0.0.1:9/b.jar"],
            "hashes": {"sha1": "0".repeat(40)},
        }]),
    );
    for args in [
        &["install", &one, "--name", "pack"][..],
        &["list"],
        &["show", "pack"],
    ] {
        let shown = home.run(&[&["instance"], args].concat(), 0);
        let found = match args[0] {
            "show" => shown.contains("pack: Fun 1.0\n") && shown.contains("version_id: 1.21.1\n"),
            _ => shown.contains("Minecraft 1.21.1"),
        };
        assert!(found, "{shown:?}");
    }
    let plan = home.run(&["instance", "upgrade", "pack", &two, "--check"], 0);
    assert!(plan.contains("  add      mods/b.jar"), "{plan:?}");

    let files = json!([{"path": format!("../{UP}x"), "downloads": [], "hashes": {}}]);
    let bad = home.pack("bad", files);
    let error = home.run(&["instance", "install", &bad, "--name", "bad"], 1);
    assert!(error.contains(": ../x\n"), "{error:?}");

    // Windows has no files of such names, so the snapshot gets one afterwards
    home.run(&["instance", "snapshot", "pack"], 0);
    let instance = home.root.path().join("rml/instances/pack");
    let path = instance.join(".rml/snapshots/1.json");
    let mut snapshot: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let file = snapshot["files"]["config/a.txt"].clone();
    snapshot["files"][format!("config/{UP}b.txt")] = file;
    std::fs::write(&path, snapshot.to_string()).unwrap();
    let plan = home.run(&["instance", "rollback", "pack"], 1);
    assert!(plan.contains("  restore  config/b.txt"), "{plan:?}");
}

#[cfg(all(feature = "fabric", feature = "resman-mods"))]
#[test]
fn a_plan_of_mods() {
    let old = hash::sha1_bytes(b"a-1.jar");
    let name = format!("{UP}a-2.jar");
    let home = Home::new(
        [
            ("/version_files", version("1", 1, "a-1.jar")),
            ("/version_files/update", version("2", 2, &name)),
        ]
        .map(|(path, answer)| (path.to_string(), json!({ &old: answer })))
        .into(),
    );
    let create = ["instance", "create", "fun", "--version", "1.21.1"];
    home.run(&[&create[..], &["--fabric", "0.16.0"]].concat(), 0);
    let mods = home.root.path().join("rml/instances/fun/mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("a-1.jar"), "a-1.jar").unwrap();
    let check = ["resman", "mods", "upgrade", "fun", "--check"];
    let plan = home.run(&check, 0);
    assert!(plan.contains("a-1.jar (1) -> a-2.jar (2)"), "{plan:?}");
    let output = home.output(&[&check[..], &["-j"]].concat(), 0);
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["upgrades"][0]["new_file"], name);
}

#[cfg(any(
    all(feature = "resman-shaders", feature = "resman-screenshots"),
    all(feature = "resman-mods", feature = "resman-resourcepacks")
))]
fn archive(files: &[(&str, String)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn instances_and_their_settings() {
    let home = Home::new(Vec::new());
    let options = zip::write::SimpleFileOptions::default();
    let source = home.root.path().join("prism.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&source).unwrap());
    zip.start_file("instance.cfg", options).unwrap();
    let settings = format!("name={RTL}Old\nOverrideJavaArgs=true\nJvmArgs=-Da={UP}1\n");
    zip.write_all(settings.as_bytes()).unwrap();
    zip.start_file("mmc-pack.json", options).unwrap();
    let game = json!({"uid": "net.minecraft", "version": "1.21"});
    let pack = json!({"components": [game], "formatVersion": 1});
    zip.write_all(pack.to_string().as_bytes()).unwrap();
    zip.add_symlink(format!(".minecraft/{RTL}link"), "x", options)
        .unwrap();
    zip.finish().unwrap();
    let made = home.run(&["instance", "import", "prism.zip"], 0);
    for expected in [
        "JVM arguments: -Da=1\n",
        "special file link\n",
        "created 'Old' (",
    ] {
        assert!(made.contains(expected), "{expected:?} {made:?}");
    }

    home.write(&format!("rml/instances/{RTL}bad/rml.json"), "{");
    let create = ["instance", "create", "fun", "--version", "1.21"];
    let env = format!("A={RTL}1");
    let message = format!("{RTL}before\nupdate");
    let args = "--jvm-args=-Dx=1\n-Dy=2";
    home.run(&[&create[..], &["--env", &env, args]].concat(), 0);
    home.run(&["instance", "snapshot", "fun", "--message", &message], 0);
    home.check(&[
        (&["instance", "list"], 0, "Old\tMinecraft 1.21\n"),
        (&["instance", "list"], 0, "bad\tbroken: "),
        (&["instance", "playtime"], 0, "Old\t0s\tnever played\t"),
        (&["instance", "show", "fun"], 0, "env: {\"A\":\"1\"}\n"),
        (&["instance", "show", "fun"], 0, "jvm_args: -Dx=1 -Dy=2\n"),
        (
            &["instance", "snapshots", "fun"],
            0,
            " MiB\tbefore update\n",
        ),
        (&["clean"], 0, "left alone: an instance cannot be read: "),
    ]);
    let listed = home.output(&["instance", "list", "--json"], 0);
    let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
    let old = format!("{RTL}Old");
    let names = listed.as_array().unwrap().iter().map(|one| &one["name"]);
    assert!(names.into_iter().any(|name| *name == old), "{listed}");
}

#[cfg(feature = "resman-worlds")]
#[test]
fn worlds_and_their_backups() {
    let home = Home::new(Vec::new());
    home.write(&format!("game/saves/{RTL}world/level.dat"), "level");
    let worlds = |args: &[&str]| {
        let all = [&["resman", "worlds"], args, &["--game-path", "game"]].concat();
        home.run(&all, 0)
    };
    assert!(worlds(&["list"]).starts_with("world\t"));
    let made = worlds(&["backup"]);
    assert!(made.contains("backed up 'world' as "), "{made:?}");
    let backups = format!("game/rml-backups/worlds/{RTL}world");
    let backups = home.root.path().join(backups);
    let made = std::fs::read_dir(&backups).unwrap().next().unwrap();
    std::fs::rename(made.unwrap().path(), backups.join(format!("{RTL}one.zip"))).unwrap();
    let listed = worlds(&["backups"]);
    assert!(listed.starts_with("world\tone\t"), "{listed:?}");
    let name = format!("{RTL}world");
    let restored = worlds(&["restore", &name, "--as", "copy"]);
    assert!(
        restored.contains("restored 'copy' from backup one\n"),
        "{restored:?}"
    );
}

/// The settings in the current directory choose the game directory.
#[cfg(all(
    feature = "resman-worlds",
    feature = "resman-servers",
    feature = "resman-screenshots"
))]
#[test]
fn a_chosen_game_directory() {
    let home = Home::new(Vec::new());
    let settings = json!({"game_path": format!("{RTL}empty")});
    home.write("rml.json", settings.to_string());
    for (what, none) in [
        ("worlds", "no worlds in "),
        ("servers", "no servers in "),
        ("screenshots", "no screenshots in "),
    ] {
        let printed = home.run(&["resman", what, "list"], 0);
        assert!(printed.contains(none), "{printed:?}");
        assert!(printed.ends_with("empty\n"), "{printed:?}");
    }
}

#[cfg(feature = "resman-servers")]
#[test]
fn servers_of_the_game() {
    let home = Home::new(Vec::new());
    let servers = ["resman", "servers"];
    let there = ["--game-path", "game"];
    let name = format!("{RTL}Fun");
    let add = [&servers[..], &["add", &name, "localhost"], &there].concat();
    home.output(&add, 0);
    let list = [&servers[..], &["list"], &there].concat();
    let remove = [&servers[..], &["remove", "1", "--yes"], &there].concat();
    home.check(&[
        (&list, 0, "1\tFun\tlocalhost"),
        (&remove, 0, "removed 'Fun' ("),
    ]);
}

#[cfg(all(feature = "resman-shaders", feature = "resman-screenshots"))]
#[test]
fn shaders_and_screenshots() {
    let home = Home::new(Vec::new());
    let empty = archive(&[("shaders/a.txt", String::new())]);
    let shader = home.write(&format!("game/shaderpacks/{RTL}s.zip"), empty);
    home.write(&format!("game/screenshots/{RTL}shot.png"), "png");
    let there = ["--game-path", "game"];
    let shaders = [&["resman", "shaders", "list"][..], &there].concat();
    let shots = [&["resman", "screenshots", "list"][..], &there].concat();
    let shader = shader.to_str().unwrap();
    home.check(&[
        (&shaders, 0, "\ns.zip  "),
        (&shots, 0, "shot.png\t"),
        (
            &["resman", "shaders", "disable", "--file", shader],
            0,
            "s.zip.disabled\n",
        ),
    ]);
}

#[cfg(all(feature = "resman-mods", feature = "resman-resourcepacks"))]
#[test]
fn mods_and_resource_packs() {
    let home = Home::new(Vec::new());
    let about = json!({
        "schemaVersion": 1, "id": "a", "version": format!("{UP}1.0"),
        "name": format!("{UP}Fun"), "description": format!("{UP}one\n{RTL}two"),
    });
    let jar = archive(&[("fabric.mod.json", about.to_string())]);
    let jar = home.write(&format!("game/mods/{RTL}a.jar"), jar);
    let pack = json!({"pack": {"pack_format": 34, "description": format!("{UP}Stone")}});
    let pack = archive(&[("pack.mcmeta", pack.to_string())]);
    let pack = home.write(&format!("game/resourcepacks/{RTL}p.zip"), pack);
    let (jar, pack) = (jar.to_str().unwrap(), pack.to_str().unwrap());
    let there = ["--game-path", "game"];
    let list = |what, format| {
        let format = ["--format", format];
        let list = ["resman", what, "list"];
        [&list[..], &there, &format].concat()
    };
    let disable = [&["resman", "mods", "disable", "a"][..], &there].concat();
    let lock_file = format!("{RTL}lock.json");
    let lock = |what| {
        let lock = ["resman", "mods", "lock", what, "--lock-file", &lock_file];
        [&lock[..], &there].concat()
    };
    let own = ["--priority", "local"];
    let own = [&list("mods", "plain")[..], &own].concat();
    home.check(&[
        (&list("mods", "plain"), 0, "name: Fun\nversion: 1.0\n"),
        (&list("mods", "table"), 0, "| Fun"),
        (&own, 0, "name: Fun\nversion: 1.0\n"),
        (&lock("create"), 0, "Saved 1 mod entries to "),
        (&lock("verify"), 0, "lock.json\n"),
        (
            &["resman", "mods", "info", "--file", jar],
            0,
            "description: one two\n",
        ),
        (&disable, 0, "a.jar.disabled (disabled)\n"),
        (&list("resourcepacks", "plain"), 0, "description: Stone"),
        (&list("resourcepacks", "table"), 0, "\nStone "),
        (
            &["resman", "resourcepacks", "info", "--file", pack],
            0,
            "filename: p.zip\n",
        ),
        (
            &["resman", "resourcepacks", "disable", "--file", pack],
            0,
            "p.zip.disabled\n",
        ),
    ]);
    let jar = format!("{jar}.disabled");
    home.check(&[(
        &["resman", "mods", "remove", "--file", &jar],
        0,
        "a.jar.disabled\n",
    )]);
}

#[test]
fn versions_runtimes_and_accounts() {
    let home = Home::new(Vec::new());
    let library = format!("a/{UP}b.jar");
    let library = json!({"name": "a:b:1", "downloads": {"artifact": {"path": library}}});
    let version = json!({
        "id": "test", "mainClass": "Main", "libraries": [library], "assetIndex": {"id": "test"},
    });
    home.write("rml/versions/test/test.json", version.to_string());
    home.write("rml/versions/test/test.jar", "");
    home.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
    let java = format!("rml/runtime/{RTL}own");
    home.write(&format!("{java}/.version"), "1");
    home.write(
        &format!("{java}/release"),
        format!("JAVA_VERSION=\"{UP}21.0\"\n"),
    );
    for program in ["bin/java", "bin/java.exe"] {
        home.write(&format!("{java}/{program}"), "");
    }
    let profile = json!({"username": format!("{UP}Me"), "access_token": "secret"});
    home.write("rml/auth/profiles/ms/Me.json", profile.to_string());
    home.write(
        &format!("rml/auth/profiles/ms/{RTL}You.json"),
        profile.to_string(),
    );
    home.write(
        "settings.json",
        json!({"java": format!("{UP}none")}).to_string(),
    );
    let run = ["run", "test", "--instance-file", "settings.json"];
    let game = json!({"game_path": format!("{RTL}game")});
    home.write("game.json", game.to_string());
    home.write(&format!("{RTL}game/a.txt"), "");
    let save = ["run", "--instance-file", "game.json", "--instance-output"];
    // Listing encrypts an open profile where the system can
    let accounts = if cfg!(windows) {
        "Me\nYou\n"
    } else {
        "Me\tnot encrypted\nYou\tnot encrypted\n"
    };
    home.check(&[
        (&["verify", "test"], 1, "b.jar\n"),
        (&["java", "list"], 0, "\nown "),
        (&["java", "list"], 0, " 21.0 "),
        (&["doctor"], 0, "Java 21.0 in the runtime directory (own)"),
        (&["profiles", "list"], 0, accounts),
        (&["profiles", "show", "Me"], 0, "username: Me\n"),
        (&run, 1, "none"),
        (&save, 0, "instance saved to game"),
    ]);
}

#[test]
fn a_crash_report() {
    let home = Home::new(Vec::new());
    let log = format!("[stderr] Invalid maximum heap size: -Xmx4GG{RTL} odd\n");
    home.write("game/logs/rml-latest.log", log);
    let crash = ["crash", "--game-path", "game"];
    home.check(&[(&crash, 0, "  evidence: "), (&crash, 0, "-Xmx4GG odd\n")]);
}

/// `rml` itself stands in for the game: it repeats the argument it does not know.
#[test]
fn output_of_the_game() {
    let home = Home::new(Vec::new());
    let version = json!({
        "id": "test", "mainClass": "Main", "libraries": [], "assetIndex": {"id": "test"},
        "downloads": {"client": {"url": "http://127.0.0.1:9/client"}},
        "javaVersion": {"component": "java-runtime-test", "majorVersion": 99},
    });
    home.write("rml/versions/test/test.json", version.to_string());
    home.write("rml/versions/test/test.jar", "client");
    home.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
    let create = ["instance", "create", "fun", "--version", "test"];
    let rml = env!("CARGO_BIN_EXE_rml").replace('\\', "/");
    home.run(&[&create[..], &["--java", &rml]].concat(), 0);
    let wrapper = format!("\"{rml}\" \"--{RTL}odd\"");
    let run = ["run", "fun", "--offline", "--wrapper", &wrapper];
    let printed = home.run(&run, 2);
    assert!(printed.contains("'--odd'"), "{printed:?}");
}

#[cfg(feature = "server")]
#[test]
fn servers() {
    let home = Home::new(Vec::new());
    let there = format!("rml/servers/{RTL}my");
    let config = json!({"version_id": format!("{UP}1.20.4")});
    home.write(&format!("{there}/rml-server.json"), config.to_string());
    let address = format!("server-ip={RTL}localhost\nserver-port=25599\n");
    home.write(&format!("{there}/server.properties"), address);
    home.write(&format!("rml/servers/{RTL}bad/rml-server.json"), "{");
    let custom = json!({"version_id": "1.20.4", "core": "custom", "jar": "own.jar"});
    let own = format!("rml/servers/{RTL}own");
    home.write(&format!("{own}/rml-server.json"), custom.to_string());
    home.write(&format!("{own}/own.jar"), "");
    let quote = if cfg!(windows) { '"' } else { '\'' };
    let loads = format!("`rml server edit {quote}own{quote} --loads");
    home.check(&[
        (&["server", "list"], 0, "my\tMinecraft 1.20.4\t"),
        (&["server", "list"], 0, "bad\tbroken: "),
        (&["server", "status"], 0, "my: "),
        (&["server", "status"], 0, "  Minecraft 1.20.4\n"),
        (&["server", "status"], 0, &loads),
    ]);
}
