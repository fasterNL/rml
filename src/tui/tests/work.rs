use rmlib::extra::instances::Instances;

use super::super::form::{Form, Value};
use super::super::images::Source;
use super::super::tasks::{Tasks, own_builds_first, plain, read_tail, remove_in, suggest};
use super::super::text::{Cleaner, clean, clean_lines, sanitize};
use super::*;

#[test]
fn text_from_outside_is_made_safe() {
    assert_eq!(
        sanitize("\u{1b}[31mred\u{1b}[0m\u{1b}]0;title\u{7}\u{1b}]8;;u\u{1b}\\ok\u{1b}(B\r\u{8}"),
        "redok"
    );
    assert_eq!(sanitize("a\tb\u{202e}c\u{9b}2Jd\u{1b}"), "a   bcd");
    assert_eq!(sanitize("\u{1b}]unterminated"), "");
    assert_eq!(sanitize("a\u{9d}0;title\u{9c}b"), "ab");
    assert_eq!(sanitize("â\u{9d}Funâ\u{9d} adds"), "âFunâ adds");
    assert_eq!(sanitize(&"\u{9d}".repeat(500_000)), "");
    assert_eq!(sanitize("привет 漢字"), "привет 漢字");
    assert!(!clean("--accessToken s3cretvalue1234567890").contains("s3cret"));
    let lines = clean_lines("one\n\u{1b}[2Jtwo --accessToken s3cretvalue1234567890\n");
    assert_eq!(lines.len(), 2);
    assert!(lines[1].starts_with("two") && !lines[1].contains("s3cret"));
}

#[test]
fn text_in_pieces_is_cleaned_as_a_whole() {
    let mut cleaner = Cleaner::default();
    let out = cleaner.clean(&["\u{1b}[31mone".into(), "two".into()]);
    let texts: Vec<_> = out.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, ["one", "two"]);
    let out = cleaner.clean(&["three --accessToken s3cretvalue1234567890".into()]);
    assert!(out.len() == 1 && !out[0].text.contains("s3cret"), "{out:?}");
    assert_eq!(cleaner.clean(&["four".into()]), ["four".into()]);
}

#[test]
fn descriptions_lose_html_and_links() {
    let lines = [
        "<center><img src=\"x\"></center>",
        "# Title",
        "",
        "",
        "See [the ![x](y) wiki](https://a/b) for a < b [not a link]",
    ];
    assert_eq!(
        plain(&lines.map(String::from)),
        ["# Title", "", "See the  wiki for a < b [not a link]"]
    );
}

#[test]
fn lines_across_a_description_are_kept() {
    let page = |text: &str| plain(&text.lines().map(String::from).collect::<Vec<_>>());
    assert_eq!(page("a\n\n---\nb"), ["a", "", "---", "b"]);
    assert_eq!(page("* * *\n<hr />\n___"), ["---"; 3]);
    // Right below a text it is a heading
    assert_eq!(page("Title\n---\nb"), ["## Title", "b"]);
    assert_eq!(page("- item\n---\n--"), ["- item", "---", "--"]);
}

#[test]
fn a_log_is_read_from_its_end_and_only_when_it_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest.log");
    let (lines, stamp) = read_tail(&path, None).unwrap().unwrap();
    assert_eq!((lines[0].as_str(), stamp), ("no latest.log yet", None));
    let long = "x".repeat(1024);
    let mut text: String = (0..2000).map(|i| format!("{i} {long}\n")).collect();
    text.push_str("\u{1b}[31mlast\n");
    std::fs::write(&path, text).unwrap();
    let (lines, stamp) = read_tail(&path, None).unwrap().unwrap();
    assert!(lines.len() < 1100);
    assert!(lines[0].ends_with(&long));
    assert_eq!(lines.last().unwrap(), "last");
    assert!(read_tail(&path, stamp).unwrap().is_none());
}

/// Nothing but a version in this temporary directory can be taken away.
#[test]
fn only_versions_are_removed() {
    let dir = tempfile::tempdir().unwrap();
    let make = |path: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "{}").unwrap();
    };
    make("1.21.1/1.21.1.json");
    make("modloaders/fabric/1.21.1/0.16.0.json");
    make("modloaders/quilt/1.21.1/0.29.2.json");
    make("other/file");
    for bad in ["..", ".", "", "modloaders", "other", "a/b", "missing"] {
        assert!(remove_in(dir.path(), bad).is_err(), "{bad}");
    }
    remove_in(dir.path(), "1.21.1").unwrap();
    assert!(!dir.path().join("1.21.1").exists());
    assert!(!dir.path().join("modloaders/fabric/1.21.1").exists());
    assert!(!dir.path().join("modloaders/quilt/1.21.1").exists());
    assert!(dir.path().join("other/file").exists());
}

#[tokio::test]
async fn work_happens_on_tasks_and_answers() {
    let dir = tempfile::tempdir().unwrap();
    let instances = Instances::at(dir.path());
    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::at(instances.clone(), sender);
    let mut app = App::default();
    let config = rmlib::extra::profiles::InstanceConfig {
        version_id: Some("1.21.1".into()),
        ..Default::default()
    };
    instances.create("old", &config).unwrap();
    let mut effects = app.start(Start::default());
    for step in 0..2 {
        while !effects.is_empty() {
            for effect in std::mem::take(&mut effects) {
                tasks.run(effect);
                let reply = replies.recv().await.unwrap();
                effects.extend(app.on_reply(reply));
            }
        }
        if step == 0 {
            press(&mut app, KeyCode::Char('c'));
            for _ in 0..20 {
                press(&mut app, KeyCode::Backspace);
            }
            typed(&mut app, "fun");
            effects = press(&mut app, KeyCode::Enter);
        }
    }
    assert_eq!(instances.names().unwrap(), ["fun", "old"]);
    assert_eq!(app.target().unwrap().version.as_deref(), Some("1.21.1"));
    assert!(app.job.is_none() && !app.status.error, "{:?}", app.status);
}

#[tokio::test]
async fn details_show_the_settings_and_the_time_played() {
    let dir = tempfile::tempdir().unwrap();
    let instances = Instances::at(dir.path());
    let config = rmlib::extra::profiles::InstanceConfig {
        version_id: Some("1.21.1".into()),
        ..Default::default()
    };
    instances.create("fun", &config).unwrap();
    let mut settings = instances.launch_settings("fun").unwrap();
    settings.wrapper = Some("mangohud".into());
    settings.env.insert("API_KEY".into(), "hunter2".into());
    instances.set_launch_settings("fun", &settings).unwrap();
    let played = dir.path().join("fun/rml-playtime");
    std::fs::create_dir_all(&played).unwrap();
    std::fs::write(
        played.join("total.json"),
        format!(
            r#"{{"launches":3,"total_seconds":3900,"last_session_seconds":60,"last_played":{}}}"#,
            std::time::UNIX_EPOCH.elapsed().unwrap().as_secs()
        ),
    )
    .unwrap();

    for file in [
        "mods/a.jar",
        "mods/b.jar",
        "mods/c.jar.disabled",
        "saves/Home/level.dat",
        "resourcepacks/x.zip",
        "screenshots/1.png",
        "crash-reports/crash.txt",
    ] {
        let path = dir.path().join("fun").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }

    // By name it would be the first
    instances.create("another", &config).unwrap();

    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::at(instances, sender);
    let mut app = App::default();
    for effect in app.start(Start::default()) {
        tasks.run(effect);
    }
    app.on_reply(replies.recv().await.unwrap());
    assert_eq!(app.selected().unwrap().target.name, "fun");
    let details = format!("{:?}", app.selected().unwrap().details);
    for wanted in [
        "1h 5m (3 launches)",
        "mangohud",
        "API_KEY",
        "2 on, 1 off",
        "1: Home",
        "Crashes",
        "Size",
    ] {
        assert!(details.contains(wanted), "{details}");
    }
    assert!(!details.contains("hunter2"));
    // Without an icon of its own, whatever the icons directory of this computer has
    let unknown = rmlib::core::icons::find("unknown").map(Source::File);
    assert_eq!(app.selected().unwrap().icon, unknown);

    // On a key of their own as well
    press(&mut app, KeyCode::Char('i'));
    let Overlay::Help(page) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert!(page.lines.iter().any(|l| l.contains("2 on, 1 off")));
    press(&mut app, KeyCode::Esc);

    // Its form starts with them
    press(&mut app, KeyCode::Char('e'));
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    let value = |id: &str| match &form.values[form.position(id).unwrap()] {
        Value::Text(input) => input.text().to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(value("version_id"), "1.21.1");
    assert_eq!(value("wrapper"), "mangohud");
    assert_eq!(value("env"), "API_KEY=hunter2");
    assert_eq!(form.build().unwrap().args, ["instance", "edit", "fun"]);
}

#[test]
fn printed_lines_keep_their_colours() {
    use ratatui::style::{Color, Modifier, Style};
    let mut cleaner = Cleaner::default();
    let raw = [
        "\x1b[1;32mOK\x1b[0m: done \x1b[38;5;200mx\x1b[2K\x1b[38;2;1;2;3my".to_string(),
        "no colours\x1b[H".into(),
        "\x1b[31m--accessToken abcdefghijklmnopqrstuvwxyz0123456789\x1b[0m".into(),
    ];
    let out = cleaner.clean(&raw);
    assert_eq!(out[0].text, "OK: done xy");
    let green = Style::new()
        .add_modifier(Modifier::BOLD)
        .fg(Color::Indexed(2));
    let at = |place: usize| out[0].styles.iter().rfind(|s| s.0 <= place).unwrap().1;
    assert_eq!((at(0), at(2)), (green, Style::new()));
    assert_eq!(at(9).fg, Some(Color::Indexed(200)));
    assert_eq!(at(10).fg, Some(Color::Rgb(1, 2, 3)));
    assert_eq!(out[1], "no colours".into());
    // Where something is hidden the places do not fit any more
    assert!(
        !out[2].text.contains("abcdef") && out[2].styles.is_empty(),
        "{:?}",
        out[2]
    );
}

#[tokio::test]
async fn files_and_what_the_shell_completes_are_suggested() {
    let temp = tempfile::tempdir().unwrap();
    for name in [
        "mods",
        "saves/World",
        "other",
        "my games/fun",
        "home/someone/x",
    ] {
        std::fs::create_dir_all(temp.path().join(name)).unwrap();
    }
    std::fs::write(temp.path().join("mods/a.jar"), "").unwrap();
    std::fs::write(temp.path().join("file"), "").unwrap();
    std::fs::write(temp.path().join("saves/World/level.dat"), "").unwrap();
    let ask = async |command: &str, id: &str, typed: &str| {
        let mut form = Form::of(command).unwrap();
        form.at = form.position(id).unwrap();
        form.paste(typed);
        let dir = Some(temp.path().to_path_buf());
        let found = suggest::find(form.ask(dir, true).unwrap()).await;
        found.into_iter().map(|c| c.value).collect::<Vec<_>>()
    };
    // Relative to the instance, and directories only
    let dirs = ask("instance edit", "spawn_path", "").await;
    assert_eq!(dirs, ["home/", "mods/", "my games/", "other/", "saves/"]);
    let typed = format!("{}/mo", temp.path().display());
    let found = ask("instance import", "source", &typed).await;
    assert!(
        found.contains(&format!("{}/mods/", temp.path().display())),
        "{found:?}"
    );
    assert!(
        found.contains(&format!("{}/file", temp.path().display())),
        "{found:?}"
    );
    // Names that logs hide are still offered
    let typed = format!("{}/home/someone/", temp.path().display());
    let found = ask("instance import", "source", &typed).await;
    assert_eq!(found, [format!("{typed}x/")]);
    let typed = format!("{}/my games/f", temp.path().display());
    let found = ask("instance import", "source", &typed).await;
    assert_eq!(found, [format!("{typed}un/")]);
    assert!(
        ask("instance create", "ram", "")
            .await
            .contains(&"4G".into())
    );
    #[cfg(feature = "resman-worlds")]
    assert_eq!(ask("resman worlds backup", "world", "").await, ["World"]);
}

#[test]
fn a_quilt_build_goes_before_the_fabric_build_of_its_release() {
    let version = |number: &str, loader: &str| rmlib::extra::modrinth::Version {
        id: format!("{number} {loader}"),
        version_number: format!("{number}+{loader}"),
        loaders: vec![loader.into()],
        ..Default::default()
    };
    let mut versions = vec![
        version("3", "fabric"),
        version("2", "fabric"),
        version("2", "quilt"),
        version("1", "quilt"),
    ];
    let ids = |versions: &[rmlib::extra::modrinth::Version]| {
        let ids = versions.iter().map(|v| v.id.clone());
        ids.collect::<Vec<_>>()
    };
    let before = ids(&versions);
    own_builds_first(&mut versions, "fabric");
    assert_eq!(ids(&versions), before);
    own_builds_first(&mut versions, "quilt");
    assert_eq!(
        ids(&versions),
        ["3 fabric", "2 quilt", "2 fabric", "1 quilt"]
    );
}

#[cfg(all(unix, feature = "resman-shaders"))]
#[tokio::test]
async fn d_removes_only_a_shader_file() {
    let dir = tempfile::tempdir().unwrap();
    let packs = dir.path().join("shaderpacks");
    std::fs::create_dir_all(&packs).unwrap();
    std::fs::write(packs.join("a.zip.disabled"), "zip").unwrap();
    std::fs::write(packs.join("notes.txt"), "text").unwrap();
    std::os::unix::fs::symlink(packs.join("notes.txt"), packs.join("b.zip")).unwrap();
    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::at(Instances::at(dir.path()), sender);
    for (file, removed) in [
        ("a.zip.disabled", true),
        ("notes.txt", false),
        ("b.zip", false),
    ] {
        tasks.run(Effect::Remove(packs.join(file)));
        let reply = replies.recv().await.unwrap();
        assert!(
            matches!(&reply, Reply::JobDone(done) if done.is_ok() == removed),
            "{file}: {reply:?}"
        );
        assert_eq!(packs.join(file).exists(), !removed, "{file}");
    }
}
