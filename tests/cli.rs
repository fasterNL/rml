use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

fn run(root: &TempDir, args: &[&str], code: i32) -> Output {
    let o = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("LOCALAPPDATA", root.path().join("config"))
        // Not the password store of whoever runs the tests
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env_remove("ELY_COOKIE")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(code), "{args:?} {o:?}");
    o
}
#[test]
fn help_init_and_errors() {
    let root = TempDir::new().unwrap();
    let o = run(&root, &[], 0);
    assert!(String::from_utf8(o.stdout).unwrap().contains("Usage:"));
    assert!(run(&root, &["init"], 0).stderr.is_empty());
    run(&root, &["login", "ms", "refresh", "--json"], 1);
    run(
        &root,
        &["versions", "install", "--version-json", "missing"],
        1,
    );
    let o = run(&root, &["versions", "install"], 1);
    assert!(String::from_utf8_lossy(&o.stderr).contains("--version-json"));
    run(&root, &["versions", "fetch-list", "--page", "0"], 2);
    run(&root, &["run", "1", "--jvm-args", "'bad"], 1);
}

#[test]
fn run_creates_the_game_directory() {
    let root = TempDir::new().unwrap();
    let version = root.path().join("rml/versions/test");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(
        version.join("test.json"),
        r#"{"id":"test","mainClass":"Main","libraries":[],"assetIndex":{"id":"test"}}"#,
    )
    .unwrap();
    std::fs::write(version.join("test.jar"), "").unwrap();
    let game = root.path().join(".minecraft");

    run(&root, &["run", "test", "--just-command"], 0);
    assert!(!game.exists());
    let java = root.path().join("missing/java");
    run(&root, &["run", "test", "--java", java.to_str().unwrap()], 1);
    assert!(game.is_dir());

    std::fs::write(root.path().join("file"), "").unwrap();
    let output = run(&root, &["run", "test", "--game-path", "file/game"], 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("could not create game directory"));
}

#[test]
fn java_commands_support_short_json_output() {
    let root = TempDir::new().unwrap();
    let listed = run(&root, &["java", "list", "-j"], 0);
    let listed_json: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert!(listed_json.is_array());
    assert!(!String::from_utf8_lossy(&listed.stdout).contains(":Task"));

    let checked = run(
        &root,
        &["java", "verify", "java-runtime-gamma", "--json"],
        1,
    );
    let checked_json: serde_json::Value = serde_json::from_slice(&checked.stdout).unwrap();
    assert_eq!(checked_json["name"], "java-runtime-gamma");
}

#[test]
fn java_install_accepts_game_version_metadata_sources() {
    let root = TempDir::new().unwrap();
    std::fs::write(root.path().join("local-version.json"), "not json").unwrap();
    let output = run(
        &root,
        &[
            "java",
            "install",
            "b1.7.3",
            "--version-json",
            "local-version.json",
        ],
        1,
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid version JSON"));

    let help = run(&root, &["java", "install", "--help"], 0);
    let help = String::from_utf8_lossy(&help.stdout);
    assert!(help.contains("--fetch"));
    assert!(help.contains("--version-json"));
}
#[cfg(feature = "profiles")]
#[test]
fn instance_and_profiles() {
    let root = TempDir::new().unwrap();
    run(&root, &["run", "1", "--instance-output"], 0);
    assert!(root.path().join(".minecraft/rml.json").is_file());
    assert!(!root.path().join("~").exists());
    run(&root, &["run", "--instance-file", "unknown"], 1);
    run(&root, &["run", "1", "--profile", "missing"], 1);
    let dir = root.path().join("profiles/ms");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Test.json"),
        r#"{"username":"Test","access_token":"PRIVATE"}"#,
    )
    .unwrap();
    let o = run(
        &root,
        &["profiles", "show", "Test", "--auth-path", ".", "--json"],
        0,
    );
    assert!(!String::from_utf8(o.stdout).unwrap().contains("PRIVATE"));
    run(
        &root,
        &["profiles", "delete", "Test", "--auth-path", "."],
        0,
    );
    assert!(!dir.join("Test.json").exists());
}

/// While somebody else is saving a login there, reading does not encrypt the open ones.
#[cfg(feature = "profiles")]
fn hold_logins(dir: &std::path::Path) -> std::fs::File {
    let lock = std::fs::File::create(dir.join("logins.lock")).unwrap();
    lock.lock().unwrap();
    lock
}

const FOREIGN: &str = r#"{"encrypted":"elsewhere","data":"AAAA"}"#;

#[cfg(feature = "profiles")]
#[test]
fn open_profiles_are_marked() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("profiles/ms");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Old.json");
    std::fs::write(&file, r#"{"username":"Old","access_token":"PRIVATE"}"#).unwrap();
    std::fs::write(dir.join("Foreign.json"), FOREIGN).unwrap();
    let list = |more: &[&str]| {
        let args = [&["profiles", "list", "--auth-path", "."][..], more].concat();
        String::from_utf8(run(&root, &args, 0).stdout).unwrap()
    };
    let json = || serde_json::from_str::<serde_json::Value>(&list(&["--json"])).unwrap();
    let rows = |old: bool| {
        serde_json::json!([
            {"username":"Foreign","encrypted":true},
            {"username":"Old","encrypted":old},
        ])
    };

    let lock = hold_logins(&dir);
    assert_eq!(list(&[]), "Foreign\nOld\tnot encrypted\n");
    assert_eq!(json(), rows(false));
    drop(lock);
    if cfg!(windows) {
        assert_eq!(list(&[]), "Foreign\nOld\n");
        assert_eq!(json(), rows(true));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("PRIVATE"));
        run(&root, &["profiles", "show", "Old", "--auth-path", "."], 0);
    }

    let show = ["profiles", "show", "Foreign", "--auth-path", "."];
    let error = String::from_utf8(run(&root, &show, 1).stderr).unwrap();
    assert!(error.contains("sign in again"), "{error}");
    let delete = ["profiles", "delete", "Foreign", "--auth-path", "."];
    run(&root, &delete, 0);
    assert!(!dir.join("Foreign.json").exists());

    // The name of a file can turn the text around
    std::fs::rename(&file, dir.join("\u{202e}Old.json")).unwrap();
    assert!(list(&[]).starts_with("Old"));
}

#[cfg(feature = "profiles")]
#[test]
fn a_launch_needs_its_profile_and_reports_an_open_one() {
    let root = TempDir::new().unwrap();
    let version = root.path().join("rml/versions/test");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(
        version.join("test.json"),
        r#"{"id":"test","mainClass":"Main","libraries":[],"assetIndex":{"id":"test"},
            "minecraftArguments":"--username ${auth_player_name}"}"#,
    )
    .unwrap();
    std::fs::write(version.join("test.jar"), "").unwrap();
    let dir = root.path().join("rml/auth/profiles/ms");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Steve.json"),
        r#"{"username":"Steve","access_token":"token","expires_at":4102444800}"#,
    )
    .unwrap();
    std::fs::write(dir.join("Foreign.json"), FOREIGN).unwrap();
    std::fs::write(dir.join("Damaged.json"), "not json").unwrap();
    let launch = |name: &str, code| {
        let profile = format!("--profile={name}");
        let output = run(&root, &["run", "test", "--just-command", &profile], code);
        (
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };

    let lock = hold_logins(&dir);
    let (command, warning) = launch("Steve", 0);
    assert!(command.contains("Steve"), "{command}");
    assert!(warning.contains("Steve is not encrypted"), "{warning}");
    drop(lock);
    if cfg!(windows) {
        let (_, warning) = launch("Steve", 0);
        assert!(!warning.contains("encrypted"), "{warning}");
    }
    let (command, warning) = launch("Damaged", 0);
    assert!(command.contains("Damaged"), "{command}");
    assert!(warning.contains("failed to load profile"), "{warning}");
    let (command, error) = launch("Foreign", 1);
    assert_eq!(command, "");
    let advice = "sign in again with `rml login ms login --save`";
    assert!(error.contains(advice), "{error}");

    #[cfg(feature = "ely")]
    {
        let ely = root.path().join("rml/auth/profiles/ely");
        std::fs::create_dir_all(&ely).unwrap();
        std::fs::write(ely.join("Foreign.json"), FOREIGN).unwrap();
        let args = [
            "run",
            "test",
            "--just-command",
            "--ely",
            "--profile=Foreign",
        ];
        let error = String::from_utf8(run(&root, &args, 1).stderr).unwrap();
        let advice = "sign in again with `rml login ely --ask --save`";
        assert!(error.contains(advice), "{error}");
    }
    #[cfg(feature = "instances")]
    {
        run(
            &root,
            &["instance", "create", "fun", "--version", "test"],
            0,
        );
        let instance = "--instance-name=fun";
        let args = [
            "run",
            instance,
            "--offline",
            "--just-command",
            "--profile=Foreign",
        ];
        let error = String::from_utf8(run(&root, &args, 1).stderr).unwrap();
        assert!(error.contains(advice), "{error}");
        assert_eq!(error.matches("cannot be decrypted").count(), 1, "{error}");
    }
}

#[test]
fn signing_out_works_with_unreadable_logins() {
    let root = TempDir::new().unwrap();
    for text in [FOREIGN, "not json"] {
        let tokens = root.path().join("ms.json");
        std::fs::write(&tokens, text).unwrap();
        run(&root, &["login", "ms", "--auth-path", ".", "refresh"], 1);
        assert_eq!(std::fs::read_to_string(&tokens).unwrap(), text);
        run(&root, &["login", "ms", "--auth-path", ".", "logout"], 0);
        assert!(!tokens.exists());
        #[cfg(feature = "ely")]
        {
            let session = root.path().join("ely-site.json");
            std::fs::write(&session, text).unwrap();
            let logout = ["ely", "session", "logout", "--auth-path", "."];
            let output = run(&root, &logout, 0);
            assert_eq!(output.stdout, b"session removed\n");
            assert!(!session.exists());
        }
    }
}
#[cfg(feature = "resman-mods")]
#[test]
fn mods_empty() {
    let root = TempDir::new().unwrap();
    for args in [
        vec!["--json"],
        vec!["--format", "json", "--priority", "local"],
    ] {
        let o = run(
            &root,
            &[&["resman", "mods", "list", "--dir", "."][..], &args].concat(),
            0,
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap(),
            serde_json::json!([])
        );
    }
    run(
        &root,
        &["resman", "mods", "toggle", "--file", "missing.jar"],
        1,
    );
}

#[cfg(feature = "resman-mods")]
#[test]
fn mod_lock_create_and_verify_detects_changes() {
    let root = TempDir::new().unwrap();
    let mods = root.path().join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    let jar = mods.join("sample.jar");
    std::fs::write(&jar, b"first").unwrap();
    run(
        &root,
        &["resman", "mods", "lock", "create", "--dir", "mods"],
        0,
    );
    let good = run(
        &root,
        &[
            "resman", "mods", "lock", "verify", "--dir", "mods", "--json",
        ],
        0,
    );
    let report: serde_json::Value = serde_json::from_slice(&good.stdout).unwrap();
    assert_eq!(
        report,
        serde_json::json!({"missing":[],"changed":[],"extra":[]})
    );
    std::fs::write(&jar, b"second").unwrap();
    let bad = run(
        &root,
        &[
            "resman", "mods", "lock", "verify", "--dir", "mods", "--json",
        ],
        1,
    );
    let report: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
    assert_eq!(report["changed"], serde_json::json!(["sample.jar"]));
}
#[cfg(feature = "resman-resourcepacks")]
#[test]
fn packs() {
    let root = TempDir::new().unwrap();
    let o = run(
        &root,
        &["resman", "resourcepacks", "list", "--json", "--dir", "."],
        0,
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap(),
        serde_json::json!([])
    );
    std::fs::write(root.path().join("pack.zip"), b"data").unwrap();
    run(
        &root,
        &["resman", "resourcepacks", "disable", "--file", "pack.zip"],
        0,
    );
    run(
        &root,
        &[
            "resman",
            "resourcepacks",
            "toggle",
            "--file",
            "pack.zip.disabled",
        ],
        0,
    );
    assert_eq!(
        std::fs::read(root.path().join("pack.zip")).unwrap(),
        b"data"
    );
}
#[cfg(feature = "ely")]
#[test]
fn conflicting_patch() {
    let root = TempDir::new().unwrap();
    run(&root, &["login", "ely", "--patch", "--login", "Test"], 2);
    run(
        &root,
        &["login", "ely", "--login", "Test", "--passwd-stdin"],
        1,
    );
}
#[cfg(feature = "ely")]
#[test]
fn ely_session_errors_never_print_the_key() {
    let root = TempDir::new().unwrap();
    let o = run(&root, &["ely", "whoami"], 1);
    assert!(String::from_utf8_lossy(&o.stderr).contains("ELY_COOKIE"));
    let o = run(&root, &["ely", "session", "set", "my secret"], 1);
    assert!(!String::from_utf8_lossy(&o.stderr).contains("secret"));
    run(&root, &["ely", "session", "set"], 2);
    run(&root, &["ely", "session", "set", "key", "--stdin"], 2);
    run(&root, &["ely", "session", "import"], 1);
    run(&root, &["ely", "session", "import", "--profile", "x"], 1);

    let dir = root.path().join("auth");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("ely-site.json"), r#"{"identity":"k"}"#).unwrap();
    for removed in [true, false] {
        let args = ["ely", "session", "logout", "--json", "--auth-path", "auth"];
        let o = run(&root, &args, 0);
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["removed"], removed);
    }
}
#[cfg(feature = "ely")]
#[test]
fn ely_skins_arguments_and_upload_dry_run() {
    let root = TempDir::new().unwrap();
    run(&root, &["ely", "skins", "list", "--kind", "nope"], 2);
    run(&root, &["ely", "skins", "list", "--page", "0"], 2);
    run(&root, &["ely", "skins", "apply", "0"], 2);
    // The category is accepted in any case, so this fails later, on the missing session.
    run(&root, &["ely", "skins", "mine", "--kind", "fantasy"], 1);

    let png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x40\0\0\0\x40";
    std::fs::write(root.path().join("a.png"), png).unwrap();
    std::fs::write(root.path().join("b.png"), "text").unwrap();
    // Needs neither a session nor the network.
    let o = run(&root, &["ely", "skins", "upload", "a.png", "--json"], 0);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["dry_run"], true);
    assert_eq!(v["data"]["size"], "64x64");
    run(&root, &["ely", "skins", "upload", "b.png"], 1);
    run(&root, &["ely", "skins", "upload", "a.png", "--yes"], 1);
}
#[cfg(feature = "modrinth")]
#[test]
fn modrinth_errors() {
    let root = TempDir::new().unwrap();
    run(&root, &["modrinth", "search", "--type", "invalid"], 2);
    run(
        &root,
        &["modrinth", "install-datapack", "test", "--world", "a"],
        1,
    );
}
#[cfg(feature = "resman-mods")]
#[test]
fn removal_deletes_the_file() {
    let root = TempDir::new().unwrap();
    std::fs::write(root.path().join("keep.jar"), "").unwrap();
    for name in ["demo.jar", "off.jar.disabled"] {
        std::fs::write(root.path().join(name), "").unwrap();
        run(&root, &["resman", "mods", "remove", "--file", name], 0);
    }
    let left = std::fs::read_dir(root.path()).unwrap();
    let left: Vec<_> = left.map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["keep.jar"]);
    run(
        &root,
        &["resman", "mods", "remove", "--file", "demo.jar"],
        1,
    );
}

#[cfg(feature = "resman-mods")]
#[test]
fn numbered_backups_are_not_mods() {
    let root = TempDir::new().unwrap();
    std::fs::create_dir(root.path().join("mods")).unwrap();
    for name in [
        "a.jar.removed",
        "a.jar.removed.1",
        "a.jar.disabled.removed.1",
    ] {
        std::fs::write(root.path().join("mods").join(name), b"x").unwrap();
    }
    let out = run(
        &root,
        &["resman", "mods", "list", "--game-path", ".", "--json"],
        0,
    );
    let out: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out, serde_json::json!([]), "{out}");
}

#[test]
fn run_parses_quoted_arguments() {
    let root = TempDir::new().unwrap();
    std::fs::create_dir_all(root.path().join("versions/local")).unwrap();
    std::fs::write(
        root.path().join("versions/local/local.json"),
        r#"{"id":"local","mainClass":"Main","libraries":[],"arguments":{"jvm":[],"game":[]}}"#,
    )
    .unwrap();
    std::fs::write(root.path().join("versions/local/local.jar"), b"").unwrap();
    let base = [
        "run",
        "local",
        "--just-command",
        "--java",
        "java",
        "--versions",
        "versions",
        "--assets",
        "assets",
        "--libs",
        "libs",
        "--game-path",
        "game",
    ];
    let with = |extra: &[&'static str]| [&base[..], extra].concat();

    let out = run(&root, &with(&["--game-args", r#"--title "My World""#]), 0);
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.contains("My World") && !out.contains(r#"\"My"#),
        "{out}"
    );

    for flag in ["--jvm-args", "--game-args"] {
        let out = run(&root, &with(&[flag, "\"a"]), 1);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("invalid {flag}: unterminated double quote")),
            "{err}"
        );
    }
}

#[test]
fn local_install() {
    let root = TempDir::new().unwrap();
    std::fs::write(
        root.path().join("local.json"),
        r#"{"id":"local","libraries":[]}"#,
    )
    .unwrap();
    let out = run(
        &root,
        &[
            "versions",
            "install",
            "--version-json",
            "local.json",
            "--libraries",
            "--json",
        ],
        0,
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
        serde_json::json!({"ok":true})
    );
    assert!(root.path().join("rml/versions/local/local.json").is_file());
}

#[cfg(feature = "resman-shaders")]
#[test]
fn shaders_scan_and_toggle() {
    let root = TempDir::new().unwrap();
    std::fs::create_dir_all(root.path().join("folder")).unwrap();
    std::fs::write(root.path().join("shader.zip"), b"x").unwrap();
    let out = run(
        &root,
        &["resman", "shaders", "list", "--dir", ".", "--json"],
        0,
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    run(
        &root,
        &["resman", "shaders", "disable", "--file", "shader.zip"],
        0,
    );
    assert!(root.path().join("shader.zip.disabled").exists());
}

fn powershell_complete(root: &TempDir, index: &str, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("COMPLETE", "powershell")
        .env("_CLAP_COMPLETE_INDEX", index)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn powershell_completes_the_empty_word_after_a_space() {
    let root = TempDir::new().unwrap();
    let line = run(&root, &["completions", "powershell"], 0);
    let line = String::from_utf8(line.stdout).unwrap();
    assert!(
        line.starts_with("$env:COMPLETE = 'powershell'; rml |"),
        "{line}"
    );

    let script = powershell_complete(&root, "", &[]);
    assert!(script.contains("-CommandName 'rml'"), "{script}");
    assert!(
        script.contains("$env:_CLAP_COMPLETE_INDEX = $index"),
        "{script}"
    );
    // Windows PowerShell 5.1 does not pass an empty argument
    let after_space = powershell_complete(&root, "2", &["--", "rml", "completions"]);
    assert!(after_space.starts_with("bash"), "{after_space}");
    let word = powershell_complete(&root, "1", &["--", "rml", "completions"]);
    assert!(word.starts_with("completions"), "{word}");
}

#[cfg(feature = "resman-worlds")]
#[test]
fn powershell_completes_the_backups_of_a_world() {
    let root = TempDir::new().unwrap();
    std::fs::create_dir_all(root.path().join("saves/w")).unwrap();
    std::fs::write(root.path().join("saves/w/level.dat"), "level").unwrap();
    let worlds = ["resman", "worlds"];
    run(
        &root,
        &[&worlds[..], &["backup", "w", "--game-path", "."]].concat(),
        0,
    );
    let restore = [
        "--",
        "rml",
        "resman",
        "worlds",
        "restore",
        "--game-path",
        ".",
        "w",
    ];
    let backups = powershell_complete(&root, "7", &restore);
    assert!(backups.starts_with("20"), "{backups}");
}

#[test]
fn completions_use_dynamic_shell_integration() {
    let root = TempDir::new().unwrap();
    let output = run(&root, &["completions", "fish"], 0);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "COMPLETE=fish rml | source"
    );
}

#[cfg(feature = "modrinth")]
#[test]
fn modrinth_deps_mc_alias_completes_installed_game_versions() {
    let root = TempDir::new().unwrap();
    let versions = root.path().join("rml/versions/1.21.1");
    std::fs::create_dir_all(&versions).unwrap();
    std::fs::write(versions.join("1.21.1.json"), "{}").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", "5")
        .env("_CLAP_COMPLETE_COMP_TYPE", "0")
        .env("_CLAP_COMPLETE_SPACE", "true")
        .args(["--", "rml", "modrinth", "deps", "zoomify", "--mc", ""])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "1.21.1");
}

/// An installed version under the default paths of the temporary home.
#[cfg(feature = "instances")]
fn fake_version(root: &TempDir) {
    let dir = root.path().join("rml/versions/local");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("local.json"),
        r#"{"id":"local","mainClass":"Main","libraries":[],"arguments":{"jvm":[],"game":[
            "--gameDir","${game_directory}","--user","${auth_player_name}",
            "--accessToken","${auth_access_token}"]}}"#,
    )
    .unwrap();
    std::fs::write(dir.join("local.jar"), b"").unwrap();
}

#[cfg(feature = "instances")]
#[test]
fn instance_commands() {
    let root = TempDir::new().unwrap();
    let text = |o: Output| String::from_utf8(o.stdout).unwrap();
    let json = |o: Output| serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap();
    let instances = root.path().join("rml/instances");

    assert_eq!(
        json(run(&root, &["instance", "list", "-j"], 0)),
        serde_json::json!([])
    );
    run(&root, &["instance", "create", "fun"], 2);
    run(
        &root,
        &["instance", "create", "../fun", "--version", "local"],
        1,
    );
    run(
        &root,
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "local",
            "--ram",
            "3G",
            "-u",
            "Alex",
            "--jvm-args",
            "-Xss2m",
        ],
        0,
    );
    run(
        &root,
        &["instance", "create", "FUN", "--version", "local"],
        1,
    );
    let shown = json(run(&root, &["instance", "show", "fun", "--json"], 0));
    assert_eq!(shown["config"]["ram"], "3G");
    assert_eq!(shown["config"]["username"], "Alex");
    assert!(text(run(&root, &["instance", "show", "fun"], 0)).contains("version_id: local"));

    run(
        &root,
        &[
            "instance",
            "edit",
            "fun",
            "--unset",
            "ram,jvm-args",
            "-u",
            "Steve",
        ],
        0,
    );
    let shown = json(run(&root, &["instance", "show", "fun", "-j"], 0));
    assert_eq!(
        shown["config"],
        serde_json::json!({"version_id":"local","username":"Steve"})
    );

    run(&root, &["instance", "clone", "fun", "copy"], 0);
    let listed = text(run(&root, &["instance", "list"], 0));
    assert!(
        listed.contains("copy\t") && listed.contains("fun\t"),
        "{listed}"
    );

    // Not a terminal: a confirmation cannot be asked
    run(&root, &["instance", "delete", "copy"], 1);
    assert!(instances.join("copy").is_dir());
    run(&root, &["instance", "delete", "copy", "--yes"], 0);
    assert!(!instances.join("copy").exists());
    std::fs::create_dir(instances.join("other")).unwrap();
    run(&root, &["instance", "delete", "other", "--yes"], 1);
    assert!(instances.join("other").is_dir());
}

#[cfg(all(feature = "instances", feature = "fabric"))]
#[test]
fn instance_loader_flags() {
    let root = TempDir::new().unwrap();
    run(
        &root,
        &["instance", "create", "fab", "--version", "1.21", "--fabric"],
        0,
    );
    let shown = run(&root, &["instance", "show", "fab", "-j"], 0);
    let shown: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(shown["config"]["fabric"], "latest");
    // Offline there is no release to choose
    run(&root, &["run", "fab", "--offline"], 1);
}

#[cfg(all(feature = "instances", feature = "quilt"))]
#[test]
fn instance_quilt_flags() {
    let root = TempDir::new().unwrap();
    let config = |name: &str| -> serde_json::Value {
        let shown = run(&root, &["instance", "show", name, "-j"], 0);
        serde_json::from_slice::<serde_json::Value>(&shown.stdout).unwrap()["config"].clone()
    };
    let create = ["instance", "create", "q", "--version", "1.21", "--quilt"];
    run(&root, &create, 0);
    assert_eq!(config("q")["quilt"], "latest");
    run(&root, &["run", "q", "--offline"], 1);
    run(&root, &["instance", "edit", "q", "--quilt", "0.29.2"], 0);
    assert_eq!(config("q")["quilt"], "0.29.2");
    #[cfg(feature = "fabric")]
    {
        let both = ["instance", "edit", "q", "--quilt", "--fabric"];
        run(&root, &both, 2);
        run(&root, &["instance", "edit", "q", "--fabric", "0.16.0"], 0);
        assert_eq!(config("q")["fabric"], "0.16.0");
        assert!(config("q")["quilt"].is_null());
        run(&root, &["instance", "edit", "q", "--quilt", "0.29.2"], 0);
        assert!(config("q")["fabric"].is_null());
    }
    run(&root, &["instance", "edit", "q", "--unset", "loader"], 0);
    assert!(config("q")["quilt"].is_null());
}

#[cfg(all(feature = "instances", feature = "forge"))]
#[test]
fn instance_forge_flags() {
    let root = TempDir::new().unwrap();
    let config = |name: &str| -> serde_json::Value {
        let shown = run(&root, &["instance", "show", name, "-j"], 0);
        serde_json::from_slice::<serde_json::Value>(&shown.stdout).unwrap()["config"].clone()
    };
    let create = ["instance", "create", "f", "--version", "1.20.1", "--forge"];
    run(&root, &create, 0);
    assert_eq!(config("f")["forge"], "latest");
    run(&root, &["run", "f", "--offline"], 1);
    run(&root, &["instance", "edit", "f", "--forge", "47.4.32"], 0);
    assert_eq!(config("f")["forge"], "47.4.32");
    let edit = ["instance", "edit", "f", "--version", "1.20.1"];
    run(&root, &edit, 0);
    assert_eq!(config("f")["forge"], "47.4.32");
    let edit = ["instance", "edit", "f", "--version", "1.12.2"];
    let said = String::from_utf8(run(&root, &edit, 0).stderr).unwrap();
    assert!(said.contains("the latest Forge for 1.12.2"), "{said}");
    assert_eq!(config("f")["forge"], "latest");
    #[cfg(feature = "neoforge")]
    {
        let both = ["instance", "edit", "f", "--forge", "--neoforge"];
        run(&root, &both, 2);
        run(&root, &["instance", "edit", "f", "--neoforge", "21.1.5"], 0);
        assert!(config("f")["forge"].is_null());
        run(&root, &["instance", "edit", "f", "--forge"], 0);
        assert!(config("f")["neoforge"].is_null());
    }
    run(&root, &["instance", "edit", "f", "--unset", "loader"], 0);
    assert!(config("f")["forge"].is_null());
}

#[cfg(feature = "forge")]
#[test]
fn forge_for_an_old_version_is_refused() {
    let root = TempDir::new().unwrap();
    for command in ["install", "fetch-list"] {
        let out = run(&root, &["modloaders", "forge", command, "1.5.2"], 1);
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(said.contains("Minecraft 1.6 and newer"), "{said}");
    }
    assert!(!root.path().join("rml/versions/1.5.2").exists());
}

#[cfg(feature = "instances")]
#[test]
fn play_just_command() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    run(
        &root,
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "local",
            "--java",
            "java",
        ],
        0,
    );
    let out = run(&root, &["run", "fun", "--just-command"], 0);
    let command = String::from_utf8(out.stdout).unwrap();
    assert_eq!(command.lines().count(), 1, "{command}");
    let dir = root.path().join("rml/instances/fun");
    assert!(command.starts_with("java -Xmx4G"), "{command}");
    // Windows: the command doubles backslashes, and `dir` mixes both separators
    let slashed = |text: &str| text.replace("\\\\", "/").replace('\\', "/");
    assert!(
        slashed(&command).contains(&slashed(&dir.to_string_lossy())),
        "{command}"
    );
    assert!(command.contains("--user MusPlayer"), "{command}");

    let out = run(
        &root,
        &[
            "run",
            "fun",
            "--just-command",
            "--server",
            "example.org:1234",
            "--width",
            "800",
            "--height",
            "600",
        ],
        0,
    );
    let command = String::from_utf8(out.stdout).unwrap();
    assert!(
        command.contains("--width 800 --height 600 --server example.org --port 1234"),
        "{command}"
    );
    run(&root, &["run", "fun", "--just-command", "--world", "w"], 1);
    run(&root, &["run", "fun", "--width", "800"], 2);
    run(&root, &["run", "fun", "--server", "a", "--world", "b"], 2);
    run(&root, &["run", "fun", "--server", "a:b"], 2);
    run(&root, &["run", "none"], 1);

    // A missing account never turns into offline play
    run(
        &root,
        &["instance", "edit", "fun", "--profile", "Nobody"],
        0,
    );
    let out = run(&root, &["run", "fun", "--just-command"], 1);
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Nobody"));
}

#[test]
fn run_accepts_quick_play_and_window_size() {
    let root = TempDir::new().unwrap();
    std::fs::create_dir_all(root.path().join("rml/versions/local")).unwrap();
    std::fs::write(
        root.path().join("rml/versions/local/local.json"),
        r#"{"id":"local","mainClass":"Main","libraries":[],"minecraftArguments":"--demo"}"#,
    )
    .unwrap();
    let out = run(
        &root,
        &[
            "run",
            "local",
            "--just-command",
            "--java",
            "java",
            "--server",
            "host",
            "--width",
            "10",
            "--height",
            "20",
        ],
        0,
    );
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.contains("--width 10 --height 20 --server host --port 25565"),
        "{out}"
    );
    run(&root, &["run", "local", "--width", "10"], 2);
}

#[cfg(all(unix, feature = "instances"))]
#[test]
fn play_runs_java_and_keeps_the_log() {
    use std::os::unix::fs::PermissionsExt;
    let root = TempDir::new().unwrap();
    fake_version(&root);
    let java = root.path().join("fake-java");
    std::fs::write(
        &java,
        "#!/bin/sh\necho hello\necho oops >&2\nexit $(cat code)\n",
    )
    .unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    run(
        &root,
        &[
            "instance",
            "create",
            "fun",
            "--version",
            "local",
            "--java",
            "./fake-java",
        ],
        0,
    );
    let dir = root.path().join("rml/instances/fun");
    std::fs::write(dir.join("code"), "0").unwrap();
    let out = run(&root, &["run", "fun"], 0);
    assert!(String::from_utf8_lossy(&out.stdout).contains("hello"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("oops"));
    let log = std::fs::read_to_string(dir.join("logs/rml-latest.log")).unwrap();
    assert!(
        log.contains("[stdout] hello") && log.contains("[stderr] oops"),
        "{log}"
    );

    std::fs::write(dir.join("code"), "7").unwrap();
    let out = run(&root, &["run", "fun", "--log-file", "game.log"], 7);
    assert!(out.stdout.is_empty());
    let log = std::fs::read_to_string(root.path().join("game.log")).unwrap();
    assert!(log.contains("[stdout] hello"), "{log}");
}

#[cfg(all(feature = "instances", feature = "modrinth"))]
#[test]
fn instance_install_refuses_a_bad_archive() {
    let root = TempDir::new().unwrap();
    std::fs::write(root.path().join("bad.mrpack"), "not a zip").unwrap();
    run(&root, &["instance", "install", "bad.mrpack"], 1);
    run(&root, &["instance", "install", "missing.mrpack"], 1);
    assert!(!root.path().join("rml/instances/bad").exists());
}

#[cfg(feature = "instances")]
#[test]
fn instance_names_complete() {
    let root = TempDir::new().unwrap();
    run(&root, &["instance", "create", "fun", "--version", "1"], 0);
    let output = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", "2")
        .env("_CLAP_COMPLETE_COMP_TYPE", "0")
        .env("_CLAP_COMPLETE_SPACE", "true")
        .args(["--", "rml", "run", "f"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "fun");
}

/// A loader profile that needs no libraries, under the default paths.
#[cfg(all(
    feature = "instances",
    any(
        feature = "fabric",
        feature = "quilt",
        feature = "neoforge",
        feature = "forge"
    )
))]
fn fake_loader(root: &TempDir, profile: &str) {
    let path = root.path().join("rml/versions/modloaders").join(profile);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, r#"{"libraries":[]}"#).unwrap();
}

/// `--just-command` prints the command and nothing else; a launch prints the game only.
#[cfg(all(
    feature = "instances",
    any(
        feature = "fabric",
        feature = "quilt",
        feature = "neoforge",
        feature = "forge"
    )
))]
fn assert_stdout_is_clean(root: &TempDir, flag: &str) {
    run(
        root,
        &[
            "instance",
            "create",
            "mod",
            "--version",
            "local",
            flag,
            "1",
            "--java",
            "java",
        ],
        0,
    );
    let out = run(root, &["run", "mod", "--just-command"], 0);
    let out = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("java "), "{out}");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let java = root.path().join("fake-java");
        std::fs::write(&java, "#!/bin/sh\necho game\n").unwrap();
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        run(
            root,
            &["instance", "edit", "mod", "--java", "./fake-java"],
            0,
        );
        let out = run(root, &["run", "mod"], 0);
        assert_eq!(String::from_utf8(out.stdout).unwrap(), "game\n");
    }
}

#[cfg(all(feature = "instances", feature = "fabric"))]
#[test]
fn play_with_fabric_keeps_stdout_clean() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    fake_loader(&root, "fabric/local/1.json");
    assert_stdout_is_clean(&root, "--fabric");
}

#[cfg(all(feature = "instances", feature = "quilt"))]
#[test]
fn play_with_quilt_keeps_stdout_clean() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    fake_loader(&root, "quilt/local/1.json");
    assert_stdout_is_clean(&root, "--quilt");
}

/// The loader of the flags takes the place of that of the file.
#[cfg(all(feature = "profiles", feature = "quilt"))]
#[test]
fn run_quilt_over_the_loader_of_a_file() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    let profile = root
        .path()
        .join("rml/versions/modloaders/quilt/local/1.json");
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(profile, r#"{"mainClass":"QuiltMain","libraries":[]}"#).unwrap();
    let game = root.path().join("game");
    std::fs::create_dir(&game).unwrap();
    let file = r#"{"version_id":"local","fabric":"0.16.0","java":"java"}"#;
    std::fs::write(game.join("rml.json"), file).unwrap();
    let out = run(
        &root,
        &[
            "run",
            "--instance",
            "game",
            "--quilt",
            "1",
            "--just-command",
        ],
        0,
    );
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(out.contains("QuiltMain"), "{out}");
}

#[cfg(all(feature = "instances", feature = "neoforge"))]
#[test]
fn play_with_neoforge_keeps_stdout_clean() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    fake_loader(&root, "neoforge/local/1/1.json");
    assert_stdout_is_clean(&root, "--neoforge");
}

#[cfg(all(feature = "instances", feature = "forge"))]
#[test]
fn play_with_forge_keeps_stdout_clean() {
    let root = TempDir::new().unwrap();
    fake_version(&root);
    fake_loader(&root, "forge/local/1.json");
    assert_stdout_is_clean(&root, "--forge");
}

#[cfg(feature = "instances")]
#[test]
fn play_first_install_prints_only_the_command() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/client.jar", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nclient",
            );
        }
    });
    let root = TempDir::new().unwrap();
    fake_version(&root);
    let dir = root.path().join("rml/versions/local");
    std::fs::remove_file(dir.join("local.jar")).unwrap();
    std::fs::write(
        dir.join("local.json"),
        format!(
            r#"{{"id":"local","mainClass":"Main","libraries":[],"downloads":{{"client":
                {{"url":"{url}","sha1":"d2a04d71301a8915217dd5faf81d12cffd6cd958"}}}}}}"#
        ),
    )
    .unwrap();
    run(
        &root,
        &[
            "instance",
            "create",
            "new",
            "--version",
            "local",
            "--java",
            "java",
        ],
        0,
    );
    let out = run(&root, &["run", "new", "--just-command"], 0);
    assert!(String::from_utf8_lossy(&out.stderr).contains("installing Minecraft local"));
    let out = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("java "), "{out}");
    assert_eq!(std::fs::read(dir.join("local.jar")).unwrap(), b"client");
}

#[test]
fn init_installs_the_standard_icons() {
    let root = TempDir::new().unwrap();
    let out = run(&root, &["init"], 0);
    assert!(String::from_utf8_lossy(&out.stdout).contains("icons: "));
    // Where the config directory is depends on the system
    let grass = find(root.path(), "grass.png").unwrap();
    let dir = grass.parent().unwrap();
    for name in ["unknown", "grass", "chest", "sword", "server"] {
        let bytes = std::fs::read(dir.join(format!("{name}.png"))).unwrap();
        assert_eq!(&bytes[16..24], [0, 0, 0, 64, 0, 0, 0, 64], "{name}");
    }
    std::fs::write(&grass, "mine").unwrap();
    std::fs::write(dir.join("own.png"), "own").unwrap();
    std::fs::remove_file(dir.join("chest.png")).unwrap();
    run(&root, &["init"], 0);
    assert_eq!(std::fs::read(&grass).unwrap(), b"mine");
    assert!(dir.join("chest.png").is_file());
    run(&root, &["init", "--force"], 0);
    assert_ne!(std::fs::read(&grass).unwrap(), b"mine");
    assert_eq!(std::fs::read(dir.join("own.png")).unwrap(), b"own");

    // What a link points to is not written to
    #[cfg(unix)]
    {
        std::fs::remove_file(&grass).unwrap();
        std::os::unix::fs::symlink(dir.join("own.png"), &grass).unwrap();
        run(&root, &["init", "--force"], 0);
        assert_eq!(std::fs::read(dir.join("own.png")).unwrap(), b"own");
        assert!(!grass.is_symlink());
    }
}

#[test]
fn init_installs_the_languages() {
    let root = TempDir::new().unwrap();
    let out = run(&root, &["init"], 0);
    assert!(String::from_utf8_lossy(&out.stdout).contains("languages: "));
    let ru = find(root.path(), "ru.json").unwrap();
    let dir = ru.parent().unwrap();
    assert_eq!(dir.file_name().unwrap(), "langs");
    for name in ["en", "uk", "ru"] {
        let text = std::fs::read(dir.join(format!("{name}.json"))).unwrap();
        let text: serde_json::Value = serde_json::from_slice(&text).unwrap();
        assert!(text["language"]["name"].is_string(), "{name}");
    }
    std::fs::write(&ru, "mine").unwrap();
    std::fs::write(dir.join("de.json"), "{}").unwrap();
    std::fs::remove_file(dir.join("uk.json")).unwrap();
    run(&root, &["init"], 0);
    assert_eq!(std::fs::read(&ru).unwrap(), b"mine");
    assert!(dir.join("uk.json").is_file());
    run(&root, &["init", "--force"], 0);
    assert_ne!(std::fs::read(&ru).unwrap(), b"mine");
    assert_eq!(std::fs::read(dir.join("de.json")).unwrap(), b"{}");
}

fn find(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find_map(|entry| match entry.path() {
            path if path.is_dir() => find(&path, name),
            path => (entry.file_name() == name).then_some(path),
        })
}

#[cfg(feature = "instances")]
#[test]
fn instance_icons() {
    let root = TempDir::new().unwrap();
    run(&root, &["init"], 0);
    let shown = || {
        let out = run(&root, &["instance", "show", "fun", "--json"], 0);
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()["config"].clone()
    };
    let create = ["instance", "create", "fun", "--version", "1", "--icon"];
    let out = run(&root, &[&create[..], &["nope"]].concat(), 1);
    assert!(String::from_utf8_lossy(&out.stderr).contains("no icon \"nope\""));
    assert!(!root.path().join("rml/instances/fun").exists());

    run(&root, &[&create[..], &["grass"]].concat(), 0);
    assert_eq!(shown()["icon"], "grass");
    // Kept by another edit
    run(&root, &["instance", "edit", "fun", "--ram", "3G"], 0);
    assert_eq!(shown()["icon"], "grass");
    let edit = ["instance", "edit", "fun", "--ram", "4G", "--icon", "nope"];
    run(&root, &edit, 1);
    assert_eq!(shown()["ram"], "3G");

    let out = run(&root, &["instance", "edit", "fun", "--icon", "sword"], 0);
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(shown()["icon"], "sword");
    let out = run(&root, &["instance", "edit", "fun", "--icon", "sword"], 0);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("nothing to change"));
    let listed = run(&root, &["instance", "list", "--json"], 0);
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(listed[0]["config"]["icon"], "sword");

    let unset = ["instance", "edit", "fun", "--unset", "icon"];
    let out = run(&root, &unset, 0);
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(shown().get("icon").is_none());
    let out = run(&root, &unset, 0);
    assert!(String::from_utf8_lossy(&out.stderr).contains("nothing to change"));

    let out = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", "5")
        .env("_CLAP_COMPLETE_COMP_TYPE", "0")
        .env("_CLAP_COMPLETE_SPACE", "true")
        .args(["--", "rml", "instance", "edit", "fun", "--icon", "s"])
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.contains("server") && out.contains("sword") && !out.contains("grass"),
        "{out}"
    );
}

#[test]
fn doctor_json_finds_java_in_the_runtime_directory() {
    let root = TempDir::new().unwrap();
    let runtime = root.path().join("runtimes");
    run(
        &root,
        &["config", "set", "runtime", runtime.to_str().unwrap()],
        0,
    );
    let java = runtime.join("java-runtime-test");
    std::fs::create_dir_all(java.join("bin")).unwrap();
    std::fs::write(java.join(".version"), "21.0.1").unwrap();
    let binary = if cfg!(windows) { "java.exe" } else { "java" };
    std::fs::write(java.join("bin").join(binary), "").unwrap();

    // Without a `java` on PATH the managed one is enough
    let output = Command::new(env!("CARGO_BIN_EXE_rml"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .env("USERPROFILE", root.path())
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("APPDATA", root.path().join("config"))
        .env("LOCALAPPDATA", root.path().join("config"))
        .env("PATH", root.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let checks = report["checks"].as_array().unwrap();
    let java = checks.iter().find(|c| c["check"] == "java").unwrap();
    assert!(java["on_path"].is_null());
    assert_eq!(java["runtimes"][0]["name"], "java-runtime-test");
    assert_eq!(java["runtimes"][0]["version"], "21.0.1");
}

/// Not the window, though there is a display and no terminal.
#[cfg(unix)]
#[test]
fn launch_without_arguments_into_a_pipe_or_a_file_prints_help() {
    let root = TempDir::new().unwrap();
    let path = root.path().join("help.txt");
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rml"));
        command
            .env("HOME", root.path())
            .env("XDG_CONFIG_HOME", root.path().join("config"))
            // Opening the window here would fail
            .env("DISPLAY", ":none")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null());
        command
    };
    let piped = command().output().unwrap();
    assert!(piped.status.success(), "{piped:?}");
    assert!(String::from_utf8(piped.stdout).unwrap().contains("Usage:"));

    let file = std::fs::File::create(&path).unwrap();
    let status = command().stdout(file).stderr(Stdio::null()).status();
    assert!(status.unwrap().success());
    assert!(std::fs::read_to_string(&path).unwrap().contains("Usage:"));
}
