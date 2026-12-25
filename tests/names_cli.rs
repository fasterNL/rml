//! What modpacks and Modrinth say cannot control the terminal. Every run gets its
//! own home directory, and Modrinth is a local server.
#![cfg(all(feature = "instances", feature = "modrinth"))]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};

use rmlib::extra::modrinth::hash;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Moves the cursor a line up, so that the text covers what is there.
const UP: &str = "\u{1b}[1A";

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
        let output = Command::new(env!("CARGO_BIN_EXE_rml"))
            .current_dir(root)
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("APPDATA", root.join("config"))
            .env("LOCALAPPDATA", root.join("config"))
            .env("RML_MODRINTH_API", &self.api)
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
        text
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
    })
}

#[test]
fn what_modrinth_says() {
    let title = format!("{UP}Fun");
    let lines = format!("{UP}one\n\ntwo");
    let project = json!({
        "id": "P", "slug": "fun", "title": title, "description": lines, "project_type": "mod",
        "license": {"id": "MIT", "name": format!("{UP}MIT License")},
    });
    let hit = json!({
        "project_id": "P", "slug": "fun", "title": title, "description": lines,
        "project_type": "mod", "author": "me", "categories": [], "versions": [],
        "downloads": 1, "follows": 1, "date_created": "", "date_modified": "",
    });
    let user = json!({"id": "U", "username": "me", "name": format!("{UP}Me"), "bio": lines});
    let members = json!([{"team_id": "T", "user": user, "role": format!("{UP}Owner")}]);
    let release = version(&format!("{UP}1.0"), 1, &format!("{UP}fun.jar"));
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
        (&["versions", "fun"], "- 1.0 [release] v1"),
        (&["version", "v1"], " Name (1.0)\n"),
        (&["version", "v1"], " fun.jar ("),
        (&["version-by-hash", &sha1], " Name (1.0) "),
        (&["members", "fun"], "- Me — role: Owner\n"),
        (&["team", "T"], "- Me — role: Owner\n"),
        (&["user", "me"], " Me (me)\n"),
        (&["user", "me"], " one two\n"),
        (&["user-projects", "me"], "- Fun (fun) [mod]"),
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
    assert!(error.contains("unsafe mrpack path: ../x"), "{error:?}");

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
