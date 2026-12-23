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
fn removal_preserves_original() {
    let root = TempDir::new().unwrap();
    let path = root.path().join("demo.jar");
    std::fs::write(&path, b"original").unwrap();
    let args = ["resman", "mods", "remove", "--file", "demo.jar", "--json"];
    run(&root, &args, 0);
    assert!(!path.exists());
    let backup = |name: &str| std::fs::read(root.path().join(name)).unwrap();
    for (content, name) in [
        (&b"second"[..], "demo.jar.removed.1"),
        (b"third", "demo.jar.removed.2"),
    ] {
        std::fs::write(&path, content).unwrap();
        let out = run(&root, &args, 0);
        let out: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(out["backup"].as_str().unwrap().ends_with(name));
        assert!(!path.exists());
        assert_eq!(backup(name), content);
    }
    assert_eq!(backup("demo.jar.removed"), b"original");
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
