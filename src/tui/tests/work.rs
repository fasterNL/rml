use rmlib::extra::instances::Instances;

use super::super::tasks::{Tasks, plain, read_tail, remove_in};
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
    assert_eq!(out, ["one", "two"]);
    let out = cleaner.clean(&["three --accessToken s3cretvalue1234567890".into()]);
    assert!(out.len() == 1 && !out[0].contains("s3cret"), "{out:?}");
    assert_eq!(cleaner.clean(&["four".into()]), ["four"]);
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
    make("other/file");
    for bad in ["..", ".", "", "modloaders", "other", "a/b", "missing"] {
        assert!(remove_in(dir.path(), bad).is_err(), "{bad}");
    }
    remove_in(dir.path(), "1.21.1").unwrap();
    assert!(!dir.path().join("1.21.1").exists());
    assert!(!dir.path().join("modloaders/fabric/1.21.1").exists());
    assert!(dir.path().join("other/file").exists());
}

#[tokio::test]
async fn work_happens_on_tasks_and_answers() {
    let dir = tempfile::tempdir().unwrap();
    let instances = Instances::at(dir.path());
    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::at(instances.clone(), sender);
    let mut app = App::default();
    let mut effects = app.start(Start::default());
    typed(&mut app, "nfun");
    press(&mut app, KeyCode::Tab);
    typed(&mut app, "1.21.1");
    effects.extend(press(&mut app, KeyCode::Enter));
    while !effects.is_empty() {
        for effect in std::mem::take(&mut effects) {
            tasks.run(effect);
            let reply = replies.recv().await.unwrap();
            effects.extend(app.on_reply(reply));
        }
    }
    assert_eq!(instances.names().unwrap(), ["fun"]);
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
        r#"{"launches":3,"total_seconds":3900,"last_session_seconds":60,"last_played":0}"#,
    )
    .unwrap();

    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::at(instances, sender);
    let mut app = App::default();
    for effect in app.start(Start::default()) {
        tasks.run(effect);
    }
    app.on_reply(replies.recv().await.unwrap());
    let details = format!("{:?}", app.selected().unwrap().details);
    for wanted in ["1h 5m (3 launches)", "mangohud", "API_KEY"] {
        assert!(details.contains(wanted), "{details}");
    }
    assert!(!details.contains("hunter2"));
}
