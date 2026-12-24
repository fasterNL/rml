#![cfg(feature = "resman-screenshots")]

//! `rml resman screenshots` in a temporary game directory. No viewer is opened.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn rml(game: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rml"))
        .args(["resman", "screenshots"])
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
fn screenshots_are_listed_and_deleted_only_after_a_yes() {
    let game = std::env::temp_dir().join(format!("rml-screenshots-{}", std::process::id()));
    fs::create_dir_all(game.join("screenshots")).unwrap();
    let shot = game.join("screenshots/a.png");
    fs::write(&shot, b"picture").unwrap();

    let listed = rml(&game, &["list", "--json"]);
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(listed[0]["name"], "a.png");

    assert!(!rml(&game, &["remove", "a.png"]).status.success());
    assert!(
        !rml(&game, &["remove", "--yes", "../a.png"])
            .status
            .success()
    );
    assert!(shot.is_file());
    assert!(rml(&game, &["remove", "--yes", "a.png"]).status.success());
    assert!(!shot.exists());
    fs::remove_dir_all(&game).unwrap();
}
