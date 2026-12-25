//! Snapshots, rollback and upgrades through the binary. Every run gets its
//! own home directory, and Modrinth is a local server.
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
        let home = Self {
            root: TempDir::new().unwrap(),
            api: None,
        };
        std::fs::create_dir(home.temp()).unwrap();
        home.run(&["instance", "create", "fun", "--version", "1.21.1"], 0);
        home
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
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
            .env("TMPDIR", self.temp())
            .env("TEMP", self.temp())
            .env("TMP", self.temp())
            // Nothing may reach the real service
            .env(
                "RML_MODRINTH_API",
                self.api.as_deref().unwrap_or("http://127.0.0.1:9"),
            )
            .args(args)
            .stdin(Stdio::null());
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    fn json(&self, args: &[&str], code: i32) -> serde_json::Value {
        serde_json::from_slice(&self.run(args, code).stdout).unwrap()
    }

    fn temp(&self) -> PathBuf {
        self.root.path().join("temp")
    }

    fn instance(&self) -> PathBuf {
        self.root.path().join("rml/instances/fun")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn snapshot_list_rollback_and_delete() {
    let home = Home::new();
    let options = home.instance().join("options.txt");
    std::fs::write(&options, "fov:90").unwrap();
    home.run(&["instance", "snapshot", "fun", "-m", "good"], 0);
    let listed = home.json(&["instance", "snapshots", "fun", "-j"], 0);
    assert_eq!(listed[0]["id"], 1);
    assert_eq!(listed[0]["kind"], "manual");
    assert_eq!(listed[0]["message"], "good");
    let plain = text(&home.run(&["instance", "snapshots", "fun"], 0).stdout);
    assert!(plain.contains(" UTC\tmanual\t2 files"), "{plain}");

    std::fs::write(&options, "fov:30").unwrap();
    // Without a terminal the change has to be confirmed by a flag
    let refused = home.run(&["instance", "rollback", "fun"], 1);
    assert!(text(&refused.stderr).contains("--yes"));
    assert_eq!(std::fs::read(&options).unwrap(), b"fov:30");
    home.run(&["instance", "rollback", "fun", "1", "--yes"], 0);
    assert_eq!(std::fs::read(&options).unwrap(), b"fov:90");
    let listed = home.json(&["instance", "snapshots", "fun", "-j"], 0);
    assert_eq!(listed[1]["kind"], "auto");

    home.run(&["instance", "snapshot-delete", "fun", "1"], 0);
    home.run(&["instance", "snapshot-delete", "fun", "1"], 1);
    home.run(&["instance", "rollback", "fun", "1", "--yes"], 1);
    home.run(&["instance", "snapshot", "missing"], 1);
    home.run(&["instance", "rollback", "fun", "x"], 2);
}

#[cfg(all(feature = "modrinth", feature = "resman-worlds"))]
#[test]
fn a_modpack_is_upgraded_and_repaired() {
    use std::io::Write;

    let home = Home::new();
    let pack = |version: &str| {
        let path = home.root.path().join(format!("{version}.mrpack"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", options).unwrap();
        let manifest = serde_json::json!({
            "name": "Fun", "versionId": version, "files": [],
            "dependencies": {"minecraft": "1.21.1"},
        });
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        for name in ["a.txt", "b.txt"] {
            zip.start_file(format!("overrides/config/{name}"), options)
                .unwrap();
            zip.write_all(version.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path.to_str().unwrap().to_string()
    };
    let (one, two) = (pack("1.0"), pack("2.0"));
    home.run(&["instance", "install", &one, "--name", "pack"], 0);
    let dir = home.root.path().join("rml/instances/pack");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    std::fs::write(dir.join("config/a.txt"), "mine").unwrap();
    std::fs::create_dir_all(dir.join("saves/w")).unwrap();
    std::fs::write(dir.join("saves/w/level.dat"), "level").unwrap();

    let upgrade = ["instance", "upgrade", "pack", &two];
    let with = |more: &[&'static str]| [&upgrade[..], more].concat();
    let plan = text(&home.run(&with(&["--check"]), 0).stdout);
    for line in [
        "Fun 1.0 -> Fun 2.0",
        "  replace  config/b.txt",
        "  kept     config/a.txt: changed in the instance",
    ] {
        assert!(plan.contains(line), "{plan}");
    }
    let refused = home.run(&with(&[]), 1);
    assert!(text(&refused.stderr).contains("--yes"));
    assert_eq!(read("config/b.txt"), "1.0");

    let done = home.run(&with(&["--yes"]), 0);
    assert!(text(&done.stdout).contains("replaced 1, added 0, removed 0"));
    assert_eq!(
        (read("config/a.txt"), read("config/b.txt")),
        ("mine".into(), "2.0".into())
    );
    assert!(dir.join("rml-backups/worlds/w").is_dir());
    home.run(&["instance", "rollback", "pack", "1", "--yes"], 0);
    let taken = text(
        &home
            .run(&with(&["--check", "--take", "config/a.txt"]), 0)
            .stdout,
    );
    assert!(
        taken.contains("replace  config/a.txt (yours: changed in the instance)"),
        "{taken}"
    );
    assert!(!taken.contains("config/b.txt (yours"), "{taken}");
    home.run(&with(&["--yes", "--take", "config/a.txt"]), 0);
    assert_eq!(read("config/a.txt"), "2.0");
    let again = home.run(&with(&["--yes"]), 0);
    assert!(text(&again.stdout).contains("'pack' has this version already"));

    std::fs::remove_file(dir.join("config/b.txt")).unwrap();
    let repair = ["instance", "repair", "pack"];
    let lost = home.run(&repair, 1);
    assert!(text(&lost.stdout).contains("missing, needs the .mrpack"));
    assert!(text(&lost.stderr).contains("--pack"));
    home.run(&["instance", "repair", "pack", "--pack", &one, "-y"], 1);
    home.run(&["instance", "repair", "pack", "--pack", &two, "-y"], 0);
    assert_eq!(read("config/b.txt"), "2.0");
    let error = home.run(&["instance", "repair", "fun"], 1);
    assert!(text(&error.stderr).contains("not made from one"));
}

/// Answers with what `answers` has at the address.
#[cfg(feature = "modrinth")]
fn serve(answers: std::collections::HashMap<String, Vec<u8>>, listener: std::net::TcpListener) {
    use std::io::{BufRead, BufReader, Read, Write};

    std::thread::spawn(move || {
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
            let found = answers.get(path);
            let (status, body) = found.map_or((404, &[][..]), |body| (200, body));
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
            let _ = stream.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes());
            let _ = stream.write_all(body);
        }
    });
}

#[cfg(feature = "modrinth")]
#[test]
fn a_modpack_comes_from_modrinth() {
    use rmlib::extra::modrinth::hash;
    use serde_json::json;
    use std::io::{Cursor, Write};

    let pack = |version: &str| {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", options).unwrap();
        let manifest = json!({"name": "Fun", "versionId": version, "files": [],
            "dependencies": {"minecraft": "1.21.1"}});
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    };
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let version = |number: &str, day: u32, minecraft: &str| {
        json!({
            "id": number, "project_id": "P", "version_number": number,
            "version_type": "release", "game_versions": [minecraft], "loaders": ["minecraft"],
            "date_published": format!("2024-01-{day:02}T00:00:00Z"),
            "files": [{
                "filename": format!("Fun-{number}\u{1b}[2J.mrpack"), "primary": true,
                "url": format!("{base}/{number}"),
                "hashes": {"sha512": hash::sha512_bytes(&pack(number))},
            }],
        })
    };
    let sha1 = hash::sha1_bytes(&pack("1.0"));
    let (old, new) = (version("1.0", 1, "1.21.1"), version("2.0", 2, "1.22"));
    let text_of = |value: serde_json::Value| value.to_string().into_bytes();
    let answers = [
        ("/1.0", pack("1.0")),
        ("/2.0", pack("2.0")),
        (
            "/project/fun-pack",
            text_of(
                json!({"id": "P", "slug": "fun-pack", "title": "\u{1b}[2JFun", "project_type": "modpack"}),
            ),
        ),
        (
            "/project/P",
            text_of(
                json!({"id": "P", "slug": "fun-pack", "title": "\u{1b}[2JFun", "project_type": "modpack"}),
            ),
        ),
        ("/project/P/version", text_of(json!([old, new]))),
        ("/version_files", text_of(json!({&sha1: old}))),
        ("/version_files/update", text_of(json!({&sha1: new}))),
    ];
    serve(
        answers
            .into_iter()
            .map(|(at, body)| (at.to_string(), body))
            .collect(),
        listener,
    );
    let mut home = Home::new();
    home.api = Some(base);

    let install = ["instance", "install", "fun-pack", "--name", "pack"];
    let done = home.run(&[&install[..], &["--version", "1.0"]].concat(), 0);
    assert!(text(&done.stderr).contains("downloading Fun-1.0.mrpack"));
    let shown = |home: &Home| home.json(&["instance", "show", "pack", "--json"], 0)["pack"].clone();
    assert_eq!(shown(&home)["version"], "1.0");

    // This server gives the same answer for every Minecraft
    let upgrade = ["instance", "upgrade", "pack", "--yes"];
    let missing = home.run(&[&upgrade[..], &["--version", "3.0"]].concat(), 1);
    assert!(text(&missing.stderr).contains("Fun has no version 3.0"));
    let found = home.run(
        &["instance", "upgrade", "pack", "--check", "--version", "2.0"],
        0,
    );
    assert!(text(&found.stdout).contains("Fun 1.0 -> Fun 2.0"));
    assert_eq!(shown(&home)["version"], "1.0");
    // Without a terminal nobody can agree
    home.run(&["instance", "upgrade", "pack", "--version", "2.0"], 1);
    assert_eq!(std::fs::read_dir(home.temp()).unwrap().count(), 0);
    let note = text(&home.run(&upgrade, 0).stderr);
    assert!(
        note.contains("there is 2.0 for Minecraft 1.22: --version 2.0"),
        "{note}"
    );
    assert_eq!(shown(&home)["version"], "2.0");

    for option in [["--version", "1.0"], ["--channel", "beta"]] {
        let refused = home.run(
            &[&["instance", "install", "a.mrpack"], &option[..]].concat(),
            1,
        );
        assert!(text(&refused.stderr).contains("not for a file"));
    }
    let taken = home.run(&install, 1);
    assert!(text(&taken.stderr).contains("already exists"));
    assert!(!text(&taken.stderr).contains("downloading"));
    let missing = home.run(&["instance", "install", "other"], 1);
    assert!(text(&missing.stderr).contains("no modpack 'other' on Modrinth"));
}

#[cfg(all(feature = "modrinth", feature = "resman-mods", feature = "fabric"))]
mod upgrade {
    use super::*;
    use rmlib::extra::modrinth::hash;
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn version(base: &str, id: &str, day: u32, jar: &str) -> Value {
        json!({
            "id": id, "project_id": "A", "version_number": id, "version_type": "release",
            "date_published": format!("2024-01-{day:02}T00:00:00Z"),
            "game_versions": ["1.21.1"], "loaders": ["fabric", "minecraft", "iris"], "dependencies": [],
            "files": [{
                "filename": jar, "primary": true, "url": format!("{base}/{jar}"),
                "hashes": {
                    "sha1": hash::sha1_bytes(jar.as_bytes()),
                    "sha512": hash::sha512_bytes(jar.as_bytes()),
                },
            }],
        })
    }

    /// Knows a mod and a pack with a newer release; `broken` corrupts the download.
    fn serve(broken: Arc<AtomicBool>) -> String {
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
                let old = hash::sha1_bytes(b"a-1.jar");
                let pack = hash::sha1_bytes(b"a-1.zip");
                let body = match path {
                    "/version_files" => json!({
                        old: version(&url, "a1", 1, "a-1.jar"),
                        pack: version(&url, "a1", 1, "a-1.zip"),
                    })
                    .to_string()
                    .into_bytes(),
                    "/version_files/update" => json!({
                        old: version(&url, "a2", 2, "a-2.jar"),
                        pack: version(&url, "a2", 2, "a-2.zip"),
                    })
                    .to_string()
                    .into_bytes(),
                    "/a-2.jar" if broken.load(Ordering::SeqCst) => b"broken".to_vec(),
                    "/a-2.zip" => b"a-2.zip".to_vec(),
                    _ => b"a-2.jar".to_vec(),
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        base
    }

    #[test]
    fn check_confirm_fail_and_apply() {
        let mut home = Home::new();
        let broken = Arc::new(AtomicBool::new(true));
        home.api = Some(serve(Arc::clone(&broken)));
        home.run(&["instance", "edit", "fun", "--fabric", "0.16.0"], 0);
        let mods = home.instance().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a-1.jar"), "a-1.jar").unwrap();
        std::fs::write(mods.join("own.jar"), "own").unwrap();

        // Which mods to upgrade has to be said
        home.run(&["resman", "mods", "upgrade", "fun"], 2);
        home.run(&["resman", "mods", "upgrade", "fun", "a-1.jar", "--all"], 2);
        let plan = home.json(&["resman", "mods", "upgrade", "fun", "--check", "-j"], 0);
        assert_eq!(plan["upgrades"][0]["new_file"], "a-2.jar");
        assert_eq!(plan["unknown"], json!(["own.jar"]));
        assert_eq!(plan["applied"], false);
        let shown = text(
            &home
                .run(&["resman", "mods", "upgrade", "fun", "--check"], 0)
                .stdout,
        );
        assert!(shown.contains("a-1.jar (a1) -> a-2.jar (a2)"), "{shown}");

        let refused = home.run(&["resman", "mods", "upgrade", "fun", "--all"], 1);
        assert!(text(&refused.stderr).contains("--yes"));
        home.run(&["resman", "mods", "upgrade", "fun", "--all", "--yes"], 1);
        assert_eq!(std::fs::read(mods.join("a-1.jar")).unwrap(), b"a-1.jar");
        assert!(!mods.join("a-2.jar").exists());

        broken.store(false, Ordering::SeqCst);
        let done = home.json(
            &["resman", "mods", "upgrade", "fun", "a-1.jar", "--yes", "-j"],
            0,
        );
        assert_eq!(done["applied"], true);
        assert!(!mods.join("a-1.jar").exists());
        assert_eq!(std::fs::read(mods.join("a-2.jar")).unwrap(), b"a-2.jar");

        let id = done["snapshot"].to_string();
        home.run(&["instance", "rollback", "fun", &id, "--yes"], 0);
        assert!(mods.join("a-1.jar").is_file() && !mods.join("a-2.jar").exists());
    }

    #[test]
    fn mods_that_do_not_fit_each_other_are_shown() {
        let mod_jar = |metadata: Value| {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(metadata.to_string().as_bytes()).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let new = mod_jar(json!({"id": "a", "version": "2.0"}));
        let mut newer = version(&base, "a2", 2, "a-2.jar");
        newer["files"][0]["hashes"] =
            json!({"sha1": hash::sha1_bytes(&new), "sha512": hash::sha512_bytes(&new)});
        let old = hash::sha1_bytes(b"a-1.jar");
        let answer = |version: Value| json!({ &old: version }).to_string().into_bytes();
        let answers = [
            ("/version_files", answer(version(&base, "a1", 1, "a-1.jar"))),
            ("/version_files/update", answer(newer)),
            ("/a-2.jar", new),
        ];
        let answers = answers.map(|(at, body)| (at.to_string(), body));
        super::serve(answers.into_iter().collect(), listener);

        let mut home = Home::new();
        home.api = Some(base);
        home.run(&["instance", "edit", "fun", "--fabric", "0.16.0"], 0);
        let mods = home.instance().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a-1.jar"), "a-1.jar").unwrap();
        let own = json!({"id": "own", "version": "1", "depends": {"a": "1.x"}});
        std::fs::write(mods.join("own.jar"), mod_jar(own)).unwrap();

        let upgrade = ["resman", "mods", "upgrade", "fun", "--all", "--yes"];
        let problem = "own.jar requires a 1.x, not 2.0";
        let refused = text(&home.run(&upgrade, 1).stderr);
        assert!(refused.contains(problem) && refused.contains("--allow-incompatible"));
        let plan = home.json(&[&upgrade[..], &["--json"]].concat(), 1);
        assert_eq!(plan["problems"], json!([problem]));
        assert_eq!(plan["applied"], false);
        assert!(mods.join("a-1.jar").is_file());
        home.run(&[&upgrade[..], &["--allow-incompatible"]].concat(), 0);
        assert!(mods.join("a-2.jar").is_file());
    }

    #[cfg(all(feature = "resman-resourcepacks", feature = "resman-shaders"))]
    #[test]
    fn packs_and_shaders_are_upgraded_like_mods() {
        let mut home = Home::new();
        home.api = Some(serve(Arc::new(AtomicBool::new(false))));
        let options = "resourcePacks:[\"file/a-1.zip\"]\n";
        for (group, folder, settings, content) in [
            ("resourcepacks", "resourcepacks", "options.txt", options),
            (
                "shaders",
                "shaderpacks",
                "config/iris.properties",
                "shaderPack=a-1.zip\n",
            ),
        ] {
            let folder = home.instance().join(folder);
            let settings = home.instance().join(settings);
            for dir in [&folder, settings.parent().unwrap()] {
                std::fs::create_dir_all(dir).unwrap();
            }
            std::fs::write(folder.join("a-1.zip"), "a-1.zip").unwrap();
            std::fs::write(&settings, content).unwrap();

            home.run(&["resman", group, "upgrade", "fun"], 2);
            let plan = home.json(&["resman", group, "upgrade", "fun", "--check", "-j"], 0);
            assert_eq!(plan["upgrades"][0]["new_file"], "a-2.zip");
            assert_eq!(plan["applied"], false);
            let refused = home.run(&["resman", group, "upgrade", "fun", "--all"], 1);
            assert!(text(&refused.stderr).contains("--yes"));
            assert!(folder.join("a-1.zip").exists());

            home.run(&["resman", group, "upgrade", "fun", "--all", "--yes"], 0);
            assert!(!folder.join("a-1.zip").exists());
            assert_eq!(std::fs::read(folder.join("a-2.zip")).unwrap(), b"a-2.zip");
            assert_eq!(
                std::fs::read_to_string(&settings).unwrap(),
                content.replace("a-1", "a-2")
            );
        }
    }
}
