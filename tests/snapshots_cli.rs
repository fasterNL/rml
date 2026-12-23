//! Snapshots, rollback and mod upgrades through the binary. Every run gets its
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
