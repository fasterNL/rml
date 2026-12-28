//! Commands over the newer functions of rmlib, through the binary. Every run
//! gets its own home directory and no network.
#![cfg(feature = "instances")]

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

struct Home(TempDir);

impl Home {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.0.path();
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
            .env("RML_MODRINTH_API", "http://127.0.0.1:9")
            .args(args)
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }

    fn out(&self, args: &[&str], code: i32) -> String {
        String::from_utf8_lossy(&self.run(args, code).stdout).into_owned()
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }
}

#[test]
fn rename_moves_an_instance_and_refuses_a_taken_name() {
    let home = Home::new();
    home.run(&["instance", "create", "old", "--version", "1.21"], 0);
    home.run(&["instance", "create", "taken", "--version", "1.21"], 0);
    home.run(&["instance", "rename", "old", "taken"], 1);
    home.run(&["instance", "rename", "old", "new"], 0);
    let listed = home.out(&["instance", "list"], 0);
    assert!(
        listed.contains("new\t") && !listed.contains("old\t"),
        "{listed}"
    );
}

#[cfg(all(feature = "resman-mods", feature = "resman-shaders"))]
#[test]
fn add_copies_files_and_shaders_remove_deletes_one() {
    let home = Home::new();
    home.run(&["instance", "create", "fun", "--version", "1.21"], 0);
    // An empty zip archive
    let mut empty = b"PK\x05\x06".to_vec();
    empty.resize(22, 0);
    for name in ["a.jar", "s.zip"] {
        std::fs::write(home.path(name), &empty).unwrap();
    }
    home.write("broken.jar", "not a zip");

    let added = home.out(
        &[
            "resman",
            "mods",
            "add",
            "a.jar",
            "broken.jar",
            "--instance-name",
            "fun",
            "-j",
        ],
        1,
    );
    let added: serde_json::Value = serde_json::from_str(&added).unwrap();
    assert_eq!(added["added"].as_array().unwrap().len(), 1, "{added}");
    assert_eq!(added["failed"].as_array().unwrap().len(), 1, "{added}");

    home.run(
        &["resman", "shaders", "add", "s.zip", "--game-path", "game"],
        0,
    );
    let shader = home.path("game/shaderpacks/s.zip");
    assert!(shader.is_file());
    home.run(
        &[
            "resman",
            "shaders",
            "remove",
            "--file",
            shader.to_str().unwrap(),
        ],
        0,
    );
    assert!(!shader.exists());
}

#[cfg(all(feature = "modrinth", feature = "resman-mods"))]
#[test]
fn check_upgrades_shows_the_error_beside_the_name() {
    let home = Home::new();
    home.run(&["instance", "create", "plain", "--version", "1.21"], 0);
    let checked = home.out(&["instance", "check-upgrades", "-j"], 0);
    let checked: serde_json::Value = serde_json::from_str(&checked).unwrap();
    assert_eq!(checked[0]["instance"], "plain", "{checked}");
    assert!(checked[0]["error"].is_string(), "{checked}");
    let listed = home.out(&["instance", "check-upgrades"], 0);
    assert!(listed.starts_with("plain: error: "), "{listed}");

    // Unlike a missing loader, this is a failure
    home.write("rml/instances/broken/rml.json", "{,}");
    let checked = home.out(&["instance", "check-upgrades", "-j"], 1);
    let checked: serde_json::Value = serde_json::from_str(&checked).unwrap();
    assert_eq!(checked.as_array().unwrap().len(), 2, "{checked}");
    let listed = home.out(&["instance", "check-upgrades"], 1);
    assert!(listed.contains("broken: error: "), "{listed}");
    assert!(listed.contains("plain: error: "), "{listed}");
}

#[test]
fn preview_of_an_import_writes_nothing() {
    let home = Home::new();
    home.write("prism/instance.cfg", "InstanceType=OneSix\nname=Old\n");
    home.write(
        "prism/mmc-pack.json",
        r#"{"components":[{"uid":"net.minecraft","version":"1.21"}],"formatVersion":1}"#,
    );
    home.write("prism/.minecraft/options.txt", "a:1\n");
    let shown = home.out(&["instance", "import", "prism", "--check", "-j"], 0);
    let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["name"], "Old", "{shown}");
    assert_eq!(shown["minecraft"], "1.21", "{shown}");
    assert_eq!(shown["files"][0]["path"], "options.txt", "{shown}");
    home.run(&["instance", "import", "prism", "-j"], 2);
    assert_eq!(home.out(&["instance", "list", "-j"], 0).trim(), "[]");
}

#[test]
fn versions_remove_and_info_of_an_installed_one() {
    let home = Home::new();
    home.write(
        "versions/old/old.json",
        r#"{"javaVersion":{"majorVersion":17}}"#,
    );
    home.run(&["instance", "create", "fun", "--version", "old"], 0);
    let info = home.out(&["versions", "info", "old", "-d", "versions", "-j"], 0);
    let info: serde_json::Value = serde_json::from_str(&info).unwrap();
    assert_eq!(info["java"], 17, "{info}");
    // Not a terminal: nothing can be asked
    home.run(&["versions", "remove", "old", "-d", "versions"], 1);
    assert!(home.path("versions/old").is_dir());
    let removed = home.out(
        &["versions", "remove", "old", "-d", "versions", "-y", "-j"],
        0,
    );
    let removed: serde_json::Value = serde_json::from_str(&removed).unwrap();
    assert_eq!(removed["used_by"][0], "fun", "{removed}");
    assert!(!home.path("versions/old").exists());
}

#[test]
fn versions_install_counts_the_bytes_for_the_tui() {
    use std::io::{Read, Write};
    let home = Home::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut stream = stream;
            let _ = stream.read(&mut [0; 4096]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nclient",
            );
        }
    });
    let json = format!(
        r#"{{"id":"local","downloads":{{"client":{{"url":"http://{address}/client","size":6,
            "sha1":"d2a04d71301a8915217dd5faf81d12cffd6cd958"}}}}}}"#
    );
    home.write("local.json", &json);
    let output = home
        .command(&[
            "versions",
            "install",
            "-j",
            "local.json",
            "--iclient",
            "-d",
            "v",
        ])
        .env("RML_TUI_PROGRESS", "1")
        .output()
        .unwrap();
    let shown = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{output:?}");
    assert!(shown.contains("downloaded 0.0 of 0.0 MiB"), "{shown}");
}

#[cfg(all(feature = "modrinth", feature = "resman-mods"))]
#[test]
fn modrinth_install_into_an_instance_is_planned() {
    let home = Home::new();
    home.run(&["instance", "create", "fun", "--version", "1.21"], 0);
    // Its own place, so no other one can be named
    home.run(
        &[
            "modrinth",
            "install",
            "x",
            "--instance",
            "fun",
            "--game-path",
            "g",
        ],
        2,
    );
    home.run(&["modrinth", "install", "x", "--yes"], 2);
    let refused = home.run(&["modrinth", "install-hash", "x", "--instance", "fun"], 1);
    let refused = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(refused.contains("--instance is for"), "{refused}");
}

#[test]
fn refresh_of_a_profile_that_is_still_valid_needs_no_network() {
    let home = Home::new();
    home.write(
        "auth/profiles/ms/Steve.json",
        r#"{"username":"Steve","access_token":"secret","expires_at":9999999999}"#,
    );
    let shown = home.out(
        &[
            "login",
            "ms",
            "refresh",
            "--profile",
            "Steve",
            "--auth-path",
            "auth",
            "-j",
        ],
        0,
    );
    assert!(!shown.contains("secret"), "{shown}");
    let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["renewed"], false, "{shown}");
    home.run(
        &[
            "login",
            "ms",
            "refresh",
            "--profile",
            "Alex",
            "--auth-path",
            "auth",
        ],
        1,
    );
}
