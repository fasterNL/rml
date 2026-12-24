#![cfg(feature = "instances")]

use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

fn command(root: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
    command
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("APPDATA", root.path().join("config"))
        .env("LOCALAPPDATA", root.path().join("config"))
        .env_remove("ELY_COOKIE")
        .stdin(Stdio::null());
    command
}

fn run(root: &TempDir, args: &[&str], code: i32) -> Output {
    let o = command(root).args(args).output().unwrap();
    assert_eq!(o.status.code(), Some(code), "{args:?} {o:?}");
    o
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"))
}

fn write(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// An installed version and an instance `fun` of it.
fn instance(root: &TempDir) -> std::path::PathBuf {
    run(root, &["init"], 0);
    let version = root.path().join("rml/versions/test");
    write(
        &version.join("test.json"),
        r#"{"id":"test","mainClass":"Main","libraries":[],"assetIndex":{"id":"test"}}"#,
    );
    write(&version.join("test.jar"), "");
    write(
        &root.path().join("rml/assets/indexes/test.json"),
        r#"{"objects":{}}"#,
    );
    run(root, &["instance", "create", "fun", "--version", "test"], 0);
    root.path().join("rml/instances/fun")
}

#[test]
fn crash_reports_the_cause_or_says_unknown() {
    let root = TempDir::new().unwrap();
    let dir = instance(&root);
    assert!(err(&run(&root, &["crash", "fun"], 1)).contains("no log or crash report"));
    run(&root, &["crash", "none"], 1);

    write(
        &dir.join("logs/rml-latest.log"),
        "[stderr] Invalid maximum heap size: -Xmx4GG --accessToken 0123456789abcdef0123\n",
    );
    let text = out(&run(&root, &["crash", "fun"], 0));
    assert!(
        text.contains("invalid JVM option (confidence: high)"),
        "{text}"
    );
    assert!(
        text.contains("run: rml instance edit fun --ram 4G"),
        "{text}"
    );
    assert!(!text.contains("0123456789abcdef"), "{text}");
    let value = json(&run(&root, &["crash", "fun", "-j"], 0));
    assert_eq!(value["unknown"], false);
    assert_eq!(value["findings"][0]["cause"], "invalid_jvm_option");
    assert!(!value.to_string().contains("0123456789abcdef"));

    let other = root.path().join("other.log");
    std::fs::write(&other, b"java.lang.IllegalStateException: \xff odd\n").unwrap();
    let text = out(&run(
        &root,
        &["crash", "--file", other.to_str().unwrap()],
        0,
    ));
    assert!(text.contains("the cause is unknown"), "{text}");
    assert!(text.contains("IllegalStateException"), "{text}");

    let text = out(&run(
        &root,
        &["crash", "--game-path", dir.to_str().unwrap()],
        0,
    ));
    assert!(text.contains("invalid JVM option"), "{text}");
    run(&root, &["crash", "fun", "--game-path", "."], 2);
}

#[cfg(feature = "resman-worlds")]
#[test]
fn worlds_are_listed_backed_up_and_restored() {
    let root = TempDir::new().unwrap();
    let dir = instance(&root);
    assert_eq!(
        json(&run(
            &root,
            &["resman", "worlds", "list", "--instance-name", "fun", "-j"],
            0
        )),
        Value::Array(vec![])
    );
    let level = dir.join("saves/My World/level.dat");
    write(&level, "one");

    run(
        &root,
        &["resman", "worlds", "backup", "--instance-name", "fun"],
        0,
    );
    run(
        &root,
        &[
            "resman",
            "worlds",
            "backup",
            "--instance-name",
            "fun",
            "My World",
            "--keep",
            "1",
        ],
        0,
    );
    let backups = json(&run(
        &root,
        &[
            "resman",
            "worlds",
            "backups",
            "--instance-name",
            "fun",
            "-j",
        ],
        0,
    ));
    assert_eq!(backups.as_array().unwrap().len(), 1);
    assert_eq!(backups[0]["world"], "My World");
    let list = json(&run(
        &root,
        &["resman", "worlds", "list", "--instance-name", "fun", "-j"],
        0,
    ));
    assert_eq!(list[0]["backups"], 1);
    assert_eq!(list[0]["in_use"], false);
    run(
        &root,
        &[
            "resman",
            "worlds",
            "backup",
            "--instance-name",
            "fun",
            "../x",
        ],
        1,
    );

    write(&level, "two");
    let o = run(
        &root,
        &[
            "resman",
            "worlds",
            "restore",
            "--instance-name",
            "fun",
            "My World",
        ],
        1,
    );
    assert!(err(&o).contains("--yes"), "{o:?}");
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "two");
    run(
        &root,
        &[
            "resman",
            "worlds",
            "restore",
            "--instance-name",
            "fun",
            "My World",
            "--as",
            "Copy",
        ],
        0,
    );
    assert!(dir.join("saves/Copy/level.dat").is_file());
    run(
        &root,
        &[
            "resman",
            "worlds",
            "restore",
            "--instance-name",
            "fun",
            "My World",
            "nope",
            "--yes",
        ],
        1,
    );
    run(
        &root,
        &[
            "resman",
            "worlds",
            "restore",
            "--instance-name",
            "fun",
            "My World",
            "--yes",
        ],
        0,
    );
    assert_eq!(std::fs::read_to_string(&level).unwrap(), "one");
    let backups = json(&run(
        &root,
        &[
            "resman",
            "worlds",
            "backups",
            "--instance-name",
            "fun",
            "My World",
            "-j",
        ],
        0,
    ));
    assert_eq!(backups[0]["reason"], "restore");

    let complete = |args: &[&str]| {
        let o = command(&root)
            .env("COMPLETE", "fish")
            .args(["--", "rml"])
            .args(args)
            .output()
            .unwrap();
        out(&o)
    };
    assert!(complete(&["resman", "worlds", "list", "--instance-name", ""]).contains("fun"));
    let worlds = complete(&["resman", "worlds", "backup", "--instance-name", "fun", ""]);
    assert!(
        worlds.contains("My World") && worlds.contains("Copy"),
        "{worlds}"
    );
    let id = backups[0]["id"].as_str().unwrap();
    let ids = complete(&[
        "resman",
        "worlds",
        "restore",
        "--instance-name",
        "fun",
        "My World",
        "",
    ]);
    assert!(ids.contains(id), "{ids}");
}

#[cfg(feature = "resman-worlds")]
#[test]
fn the_backup_setting_is_shown_and_removed() {
    let root = TempDir::new().unwrap();
    instance(&root);
    let keep = |root: &TempDir| {
        json(&run(root, &["instance", "show", "fun", "-j"], 0))["config"]["backup_worlds"].clone()
    };
    assert_eq!(keep(&root), Value::Null);
    run(&root, &["instance", "edit", "fun", "--backup-worlds"], 0);
    assert_eq!(keep(&root), 5);
    let o = run(
        &root,
        &["instance", "edit", "fun", "--backup-worlds", "5"],
        0,
    );
    assert!(err(&o).contains("nothing to change"));
    run(
        &root,
        &["instance", "edit", "fun", "--backup-worlds", "0"],
        2,
    );
    run(
        &root,
        &["instance", "edit", "fun", "--unset", "backup-worlds"],
        0,
    );
    assert_eq!(keep(&root), Value::Null);
    run(
        &root,
        &[
            "instance",
            "create",
            "two",
            "--version",
            "test",
            "--backup-worlds",
            "2",
        ],
        0,
    );
    let shown = out(&run(&root, &["instance", "show", "two"], 0));
    assert!(shown.contains("backup_worlds: 2"), "{shown}");
}

// A script stands in for Java: the game is never started
#[cfg(all(unix, feature = "resman-worlds"))]
#[test]
fn play_backs_up_worlds_and_points_to_crash() {
    use std::os::unix::fs::PermissionsExt;
    let root = TempDir::new().unwrap();
    let dir = instance(&root);
    let java = root.path().join("java");
    write(&java, "#!/bin/sh\necho started\nexit 3\n");
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    run(
        &root,
        &[
            "instance",
            "edit",
            "fun",
            "--java",
            java.to_str().unwrap(),
            "--backup-worlds",
            "2",
        ],
        0,
    );
    write(&dir.join("saves/w/level.dat"), "one");
    let count = |root: &TempDir| {
        json(&run(
            root,
            &[
                "resman",
                "worlds",
                "backups",
                "--instance-name",
                "fun",
                "-j",
            ],
            0,
        ))
        .as_array()
        .unwrap()
        .len()
    };
    let play = ["run", "fun", "--offline"];

    let o = run(&root, &play, 3);
    assert_eq!(out(&o), "started\n");
    assert!(err(&o).contains("run: rml crash fun"), "{o:?}");
    assert!(err(&o).contains("world 'w' backed up"), "{o:?}");
    assert_eq!(count(&root), 1);
    // Unchanged: not again
    run(&root, &play, 3);
    assert_eq!(count(&root), 1);
    for text in ["two", "three!", "number four"] {
        write(&dir.join("saves/w/level.dat"), text);
        run(&root, &play, 3);
    }
    assert_eq!(count(&root), 2);

    // A backup that fails stops the launch
    std::fs::remove_dir_all(dir.join("rml-backups")).unwrap();
    write(&dir.join("rml-backups"), "in the way");
    let o = run(&root, &play, 1);
    assert_eq!(out(&o), "");
    assert!(err(&o).contains("the game was not started"), "{o:?}");
    assert!(!err(&o).contains("rml crash"), "{o:?}");
}

#[cfg(feature = "resman-worlds")]
#[test]
fn a_killed_restore_is_cleaned_up_by_the_next_command() {
    let root = TempDir::new().unwrap();
    let dir = instance(&root);
    let aside = dir.join("saves/.rml-old-abc123/w/level.dat");
    write(&aside, "only copy");
    write(
        &dir.join("saves/.rml-restore-abc123/world/level.dat"),
        "new",
    );
    let o = run(
        &root,
        &["resman", "worlds", "list", "--instance-name", "fun", "-j"],
        0,
    );
    assert_eq!(json(&o)[0]["name"], "w");
    assert!(err(&o).contains("world 'w' away: it is back"), "{o:?}");
    assert_eq!(
        std::fs::read_to_string(dir.join("saves/w/level.dat")).unwrap(),
        "only copy"
    );
    assert!(!dir.join("saves/.rml-restore-abc123").exists());
    assert!(
        err(&run(
            &root,
            &["resman", "worlds", "list", "--instance-name", "fun"],
            0
        ))
        .is_empty()
    );
}
