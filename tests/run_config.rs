//! What `rml run` takes, the directories of one launch and `rml config`. Every run
//! gets its own home directory; nothing starts a real game.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

struct Home(TempDir);

impl Home {
    /// A version `test` with everything it needs on disk.
    fn new() -> Self {
        let home = Self(TempDir::new().unwrap());
        home.write("rml/assets/indexes/test.json", r#"{"objects":{}}"#);
        home.write(
            "rml/versions/test/test.json",
            r#"{"id":"test","mainClass":"Main","libraries":[],"assetIndex":{"id":"test"},
                "minecraftArguments":"--user ${auth_player_name} --uuid ${auth_uuid} --gameDir ${game_directory}"}"#,
        );
        home.write("rml/versions/test/test.jar", "");
        home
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
            .args(args)
            .stdin(Stdio::null());
        for key in ["VERSIONS", "ASSETS", "LIBS", "AUTH", "RUNTIME", "INSTANCES"] {
            command.env_remove(format!("RML_{key}_PATH"));
        }
        command
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.command(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
        output
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\\', "/")
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Output with such paths: Windows separators are escaped in it.
#[cfg(feature = "instances")]
fn command_text(out: &Output) -> String {
    text(&out.stdout).replace("//", "/")
}

#[cfg(feature = "instances")]
fn create(home: &Home, args: &[&str]) {
    let base = ["instance", "create"];
    let rest = ["--version", "test", "--java", "java"];
    home.run(&[&base[..], args, &rest].concat(), 0);
}

#[cfg(feature = "instances")]
#[test]
fn an_installed_version_wins_over_an_instance_of_that_name() {
    let home = Home::new();
    create(&home, &["test"]);
    let instance = slashed(&home.path("rml/instances/test"));

    let out = home.run(&["run", "test", "--just-command", "--java", "java"], 0);
    assert!(!command_text(&out).contains(&instance), "{out:?}");
    assert!(
        text(&out.stderr).contains("--instance-name test"),
        "{out:?}"
    );

    let out = home.run(&["run", "--instance-name", "test", "--just-command"], 0);
    assert!(command_text(&out).contains(&instance), "{out:?}");

    // Elsewhere there is no such version: the name is the instance
    let out = home.run(&["run", "test", "--versions", "none", "--just-command"], 1);
    assert!(!text(&out.stderr).contains("both"), "{out:?}");
    assert!(text(&out.stderr).contains("installing"), "{out:?}");
}

#[cfg(feature = "instances")]
#[test]
fn flags_of_a_launch_apply_and_are_not_saved() {
    let home = Home::new();
    create(&home, &["fun"]);
    let file = home.path("rml/instances/fun/rml.json");
    let before = std::fs::read(&file).unwrap();
    let out = home.run(
        &[
            "run",
            "fun",
            "--just-command",
            "--ram",
            "1234M",
            "-u",
            "Someone",
            "--uuid",
            "11111111-2222-3333-4444-555555555555",
            "--jvm-args=-Done=1",
            "--game-args=--demo",
        ],
        0,
    );
    let command = text(&out.stdout);
    for expected in [
        "-Xmx1234M",
        "Someone",
        "11111111-2222-3333-4444-555555555555",
        "-Done=1",
        "--demo",
    ] {
        assert!(command.contains(expected), "{expected}: {command}");
    }
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[cfg(feature = "instances")]
#[test]
fn an_instance_refuses_the_flags_of_a_version() {
    let home = Home::new();
    create(&home, &["fun"]);
    for flag in ["--game-path", "--instance-output"] {
        let out = home.run(&["run", "fun", flag, "x"], 1);
        assert!(text(&out.stderr).contains(flag), "{out:?}");
        home.run(&["run", "--instance-name", "fun", flag, "x"], 2);
    }
    for flag in ["--instance", "--instance-file"] {
        home.run(&["run", "--instance-name", "fun", flag, "x"], 2);
    }
    home.run(&["run", "test", "--instance-name", "fun"], 2);
    let out = home.run(&["run", "test", "--offline"], 1);
    assert!(text(&out.stderr).contains("--offline"), "{out:?}");
}

#[cfg(feature = "instances")]
#[test]
fn instances_can_be_in_another_directory() {
    let home = Home::new();
    let other = home.path("other");
    let out = home
        .command(&["instance", "create", "away", "--version", "test"])
        .env("RML_INSTANCES_PATH", &other)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(other.join("away/rml.json").is_file());
    home.run(&["run", "--instance-name", "away", "--just-command"], 1);

    let expected = slashed(&other.join("away"));
    for dir in ["other", "~/other"] {
        let out = home.run(
            &[
                "run",
                "away",
                "--instances",
                dir,
                "--just-command",
                "--java",
                "java",
            ],
            0,
        );
        assert!(command_text(&out).contains(&expected), "{dir}: {out:?}");
    }
    // An empty variable is no directory
    let out = home
        .command(&["config", "show"])
        .env("RML_INSTANCES_PATH", "")
        .output()
        .unwrap();
    assert!(command_text(&out).contains("rml/instances"), "{out:?}");

    let complete = |args: &[&str]| {
        let out = home
            .command(&[&["--", "rml"], args].concat())
            .env("COMPLETE", "fish")
            .output()
            .unwrap();
        text(&out.stdout)
    };
    let targets = complete(&["run", "--instances", "other", ""]);
    assert!(
        targets.contains("away") && targets.contains("test"),
        "{targets}"
    );
}

#[test]
fn config_paths_are_set_and_unset() {
    let home = Home::new();
    let show = || -> serde_json::Value {
        serde_json::from_slice(&home.run(&["config", "show"], 0).stdout).unwrap()
    };
    let shown = |key: &str| slashed(Path::new(show()[key].as_str().unwrap()));

    home.run(&["config", "set", "instances", "relative"], 0);
    home.run(&["config", "set", "runtime_path", "~/java"], 0);
    let file = home.run(&["config", "path"], 0);
    let file = String::from_utf8(file.stdout).unwrap();
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file.trim()).unwrap()).unwrap();
    assert_eq!(stored["runtime_path"], "~/java");
    assert!(Path::new(stored["instances_path"].as_str().unwrap()).is_absolute());
    assert_eq!(shown("instances"), slashed(&home.path("relative")));
    assert_eq!(shown("runtime"), slashed(&home.path("java")));

    home.run(&["config", "unset", "instances"], 0);
    assert_eq!(shown("instances"), slashed(&home.path("rml/instances")));

    // The environment is shown, and not stored
    let out = home
        .command(&["config", "show"])
        .env("RML_LIBS_PATH", home.path("elsewhere"))
        .output()
        .unwrap();
    assert!(text(&out.stdout).contains("elsewhere"), "{out:?}");
    assert_eq!(shown("libs"), slashed(&home.path("rml/libs")));

    home.run(&["config", "set", "nothing", "x"], 2);
    home.run(&["config", "set", "libs", ""], 2);
}

#[cfg(feature = "profiles")]
#[test]
fn a_broken_file_is_not_saved_over() {
    let home = Home::new();
    let broken = "{\"ram\": \"6G\",}";
    let file = home.write("pack/rml.json", broken);
    for from in [["--instance", "pack"], ["--instance-file", "pack/rml.json"]] {
        let save = ["--instance-output", "pack/rml.json", "--username", "Steve"];
        let out = home.run(&[&["run"], &from[..], &save].concat(), 1);
        assert!(text(&out.stderr).contains("nothing was saved"), "{out:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    }
    let save = ["--game-path", "pack", "--instance-output"];
    let out = home.run(&[&["run", "1.21"], &save[..]].concat(), 1);
    assert!(text(&out.stderr).contains("nothing was saved"), "{out:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    // Where there is none yet, one is made
    home.run(&["run", "--instance", "new", "--instance-output"], 0);
    assert!(home.path("new/rml.json").is_file());
}

#[cfg(feature = "resman-worlds")]
#[test]
fn worlds_of_a_game_directory() {
    let home = Home::new();
    home.write("game/saves/w/level.dat", "one");
    let args = |command: &'static str| ["resman", "worlds", command, "--game-path", "game"];
    home.run(&args("backup"), 0);
    let list = home.run(&[&args("list")[..], &["-j"]].concat(), 0);
    let list: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list[0]["name"], "w");
    assert_eq!(list[0]["backups"], 1);
    home.write("game/saves/w/level.dat", "two");
    home.run(&[&args("restore")[..], &["w", "--yes"]].concat(), 0);
    assert_eq!(
        std::fs::read_to_string(home.path("game/saves/w/level.dat")).unwrap(),
        "one"
    );

    // Without a flag: the default game directory
    home.write(".minecraft/saves/home/level.dat", "");
    let out = home.run(&["resman", "worlds", "list"], 0);
    assert!(text(&out.stdout).starts_with("home\t"), "{out:?}");

    let out = home
        .command(&[
            "--",
            "rml",
            "resman",
            "worlds",
            "backup",
            "--game-path",
            "game",
            "",
        ])
        .env("COMPLETE", "fish")
        .output()
        .unwrap();
    assert!(text(&out.stdout).lines().any(|l| l == "w"), "{out:?}");
    #[cfg(feature = "instances")]
    home.run(&[&args("list")[..], &["--instance-name", "x"]].concat(), 2);
}

#[test]
fn old_commands_are_gone() {
    let home = Home::new();
    for args in [
        &["play", "fun"][..],
        &["world", "list", "fun"],
        &["mods", "upgrade", "fun"],
    ] {
        home.run(args, 2);
    }
}

/// `./` in `rml.json` is the directory of the file, wherever `rml` is started.
#[cfg(all(unix, feature = "instances"))]
#[test]
fn the_game_starts_in_the_directory_of_its_settings() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let java = home.write("java", "#!/bin/sh\necho x > started-here\n");
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    let java = java.to_str().unwrap();
    home.run(
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "test",
            "--java",
            java,
        ],
        0,
    );
    let settings = serde_json::json!({
        "version_id": "test", "java": java, "game_path": "./", "spawn_path": "./",
    });
    home.write("rml/instances/fun/rml.json", &settings.to_string());
    let mark = home.path("rml/instances/fun/started-here");
    for args in [
        &["run", "fun", "--offline"][..],
        &["run", "--instance", "rml/instances/fun"],
    ] {
        home.run(args, 0);
        assert!(mark.is_file(), "{args:?}");
        assert!(!home.path("started-here").exists(), "{args:?}");
        std::fs::remove_file(&mark).unwrap();
    }
}

/// `--just-command` with these arguments, without quotes, and what was said.
fn command_line(home: &Home, args: &[&str]) -> (String, String) {
    let base = ["run", "--just-command", "--java", "java"];
    let out = home.run(&[&base[..], args].concat(), 0);
    (
        // Paths with backslashes are quoted
        text(&out.stdout)
            .replace("//", "/")
            .replace(['"', '\''], ""),
        text(&out.stderr).replace("//", "/"),
    )
}

#[test]
fn a_launch_takes_a_jar_and_a_version_json_as_files() {
    let home = Home::new();
    home.write("my.jar", "");
    home.write(
        "my.json",
        r#"{"id":"mine","mainClass":"Mine","libraries":[{"name":"a:b:1"}]}"#,
    );
    home.write("patched.jar", "");
    let here = |name: &str| slashed(&home.path(name));
    // The home directory can be reached through a link, as on macOS
    let ends = |line: &str, name: &str| line.contains(&format!("/{name} "));

    let (line, said) = command_line(&home, &["--jar", "my.jar", "--version-json", "my.json"]);
    assert!(ends(&line, "my.jar") && line.contains(" Mine"), "{line}");
    assert!(line.contains("libs/natives/mine"), "{line}");
    assert!(
        said.contains("1 libraries") && said.contains("versions install --version-json"),
        "{said}"
    );

    // The JSON of the version, the JAR in place of its own, once
    let (line, said) = command_line(&home, &["test", "--jar", "patched.jar"]);
    assert!(ends(&line, "patched.jar"), "{line}");
    assert_eq!(line.matches(".jar").count(), 1, "{line}");
    assert!(!said.contains("libraries"), "{said}");

    // Relative and `~` paths, `--json`, and the JAR beside the JSON
    for json in ["my.json", "~/my.json", &here("my.json")] {
        let (line, _) = command_line(&home, &["--json", json]);
        assert!(ends(&line, "my.jar"), "{line}");
        assert!(!line.contains(" my.jar") && !line.contains("~/"), "{line}");
    }
    // The JSON beside the JAR
    let (line, _) = command_line(&home, &["--jar", "my.jar"]);
    assert!(line.contains(" Mine"), "{line}");
}

#[cfg(feature = "fabric")]
#[test]
fn a_loader_is_added_to_a_given_version_json() {
    let home = Home::new();
    home.write(
        "custom.json",
        r#"{"id":"custom","inheritsFrom":"test","mainClass":"Custom"}"#,
    );
    home.write(
        "rml/versions/modloaders/fabric/custom/0.16.0.json",
        r#"{"mainClass":"Fabric","libraries":[]}"#,
    );
    let (line, _) = command_line(
        &home,
        &["--version-json", "custom.json", "--fabric", "0.16.0"],
    );
    assert!(line.contains(" Fabric "), "{line}");
    assert!(line.contains("versions/test/test.jar"), "{line}");
}

#[cfg(feature = "instances")]
#[test]
fn an_instance_takes_files_for_one_launch() {
    let home = Home::new();
    create(&home, &["fun"]);
    home.write("patched.jar", "");
    home.write(
        "my.json",
        r#"{"id":"mine","mainClass":"Mine","libraries":[]}"#,
    );
    let file = home.path("rml/instances/fun/rml.json");
    let before = std::fs::read(&file).unwrap();

    let (line, _) = command_line(&home, &["fun", "--jar", "patched.jar"]);
    assert!(line.contains("/patched.jar "), "{line}");
    assert!(!line.contains("test.jar"), "{line}");
    let (line, _) = command_line(&home, &["fun", "--version-json", "my.json"]);
    assert!(line.trim_end().ends_with(" Mine"), "{line}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn wrong_files_are_named_and_files_are_not_saved() {
    let home = Home::new();
    home.write("alone.jar", "");
    let error = |args: &[&str]| {
        let base = ["run", "--just-command"];
        let out = home.run(&[&base[..], args].concat(), 1);
        assert!(out.stdout.is_empty(), "{out:?}");
        text(&out.stderr)
    };
    assert!(error(&["test", "--jar", "none.jar"]).contains("none.jar"));
    assert!(error(&["--version-json", "none.json"]).contains("none.json"));
    assert!(error(&["test", "--jar", "rml"]).contains("not a file"));
    let said = error(&["--jar", "alone.jar"]);
    assert!(
        said.contains("alone.json") && said.contains("--version-json"),
        "{said}"
    );
    #[cfg(feature = "neoforge")]
    assert!(error(&["test", "--jar", "alone.jar", "--neoforge", "21.0.0"]).contains("NeoForge"));
    #[cfg(feature = "forge")]
    assert!(error(&["test", "--jar", "alone.jar", "--forge", "47.4.32"]).contains("with Forge"));

    #[cfg(feature = "profiles")]
    {
        let out = home.run(
            &[
                "run",
                "test",
                "--jar",
                "alone.jar",
                "--instance-output",
                "saved.json",
            ],
            0,
        );
        assert!(text(&out.stderr).contains("not saved"), "{out:?}");
        let saved = std::fs::read_to_string(home.path("saved.json")).unwrap();
        assert!(!saved.contains("alone"), "{saved}");
    }
}
