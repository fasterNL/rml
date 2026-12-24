#![cfg(feature = "resman-servers")]

//! `rml resman servers` in a temporary game directory.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn rml(game: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rml"))
        .args(["resman", "servers"])
        .args(args)
        .arg("--game-path")
        .arg(game)
        .env("HOME", game)
        .current_dir(game)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn servers_are_added_listed_and_removed_only_after_a_yes() {
    let game = std::env::temp_dir().join(format!("rml-servers-{}", std::process::id()));
    fs::create_dir_all(&game).unwrap();
    let listed = || -> serde_json::Value {
        serde_json::from_slice(&rml(&game, &["list", "--json"]).stdout).unwrap()
    };

    assert!(
        rml(&game, &["add", "Friends", "a.example"])
            .status
            .success()
    );
    assert!(!rml(&game, &["add", "Bad", "a b"]).status.success());
    assert!(rml(&game, &["add", "Friends", "b:1"]).status.success());
    assert_eq!(listed()[1]["address"], "b:1");

    assert!(!rml(&game, &["remove", "a.example"]).status.success());
    let both = rml(&game, &["remove", "--yes", "Friends"]);
    assert!(!both.status.success());
    assert!(String::from_utf8_lossy(&both.stderr).contains("b:1"));
    assert!(rml(&game, &["remove", "--yes", "2"]).status.success());
    assert_eq!(listed().as_array().unwrap().len(), 1);
    fs::remove_dir_all(&game).unwrap();
}
