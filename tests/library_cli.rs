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
