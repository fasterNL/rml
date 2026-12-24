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
