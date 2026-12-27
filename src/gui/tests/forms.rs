//! Home, new instances, imports and launches, over a directory of their own.

use std::path::{Path, PathBuf};

use super::Bench;
use crate::gui::app::Message;
use crate::gui::pages::testing::{
    Field, HomeMessage, ImportMessage, LaunchMessage, NewMessage, NewStart, Step, Version,
};
use crate::gui::pages::{self};
use crate::gui::route::{Route, Section};

fn write_instance(bench: &Bench, name: &str) -> PathBuf {
    let dir = bench.dir.path().join("instances").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rml.json"), r#"{ "version_id": "1.21.1" }"#).unwrap();
    dir
}

impl Bench {
    pub async fn go(&mut self, route: Route) {
        self.run(Message::Go(route)).await;
    }

    pub async fn send(&mut self, message: pages::Message) {
        self.run(Message::Page(message)).await;
    }

    async fn new_instance(&mut self, message: NewMessage) {
        self.send(pages::Message::InstanceNew(message)).await;
    }
}

pub fn releases() -> NewStart {
    let version = |id: &str, installed| Version {
        id: id.into(),
        kind: "release".into(),
        date: "2024-08-08".into(),
        installed,
    };
    NewStart {
        versions: vec![version("1.21.1", true), version("1.20.4", false)],
        ..NewStart::default()
    }
}

/// A Prism Launcher instance folder.
pub fn prism(dir: &Path) -> PathBuf {
    let source = dir.join("SkyFarm");
    std::fs::create_dir_all(source.join(".minecraft/mods")).unwrap();
    std::fs::write(source.join(".minecraft/mods/a.jar"), b"mod").unwrap();
    std::fs::write(
        source.join("instance.cfg"),
        "[General]\nname=SkyFarm\nOverrideCommands=true\nPreLaunchCommand=sh sync.sh\n",
    )
    .unwrap();
    std::fs::write(
        source.join("mmc-pack.json"),
        r#"{ "formatVersion": 1, "components": [{ "uid": "net.minecraft", "version": "1.20.1" }] }"#,
    )
    .unwrap();
    source
}

#[tokio::test(flavor = "multi_thread")]
async fn home_shows_the_instances_and_follows_the_preferences() {
    let mut bench = Bench::new(r#"{ "homeOrder": ["screenshots"], "homeHidden": ["updates"] }"#);
    let prefs = &bench.app.env.prefs;
    assert_eq!(prefs.home_order[0].id(), "screenshots");
    assert_eq!(prefs.home_order.len(), 6);
    assert_eq!(prefs.home_hidden[0].id(), "updates");
    write_instance(&bench, "Zebra");
    bench.go(Route::Section(Section::Home)).await;
    assert_eq!(bench.app.pages.home(), ["Zebra"]);
    // Nothing is asked of the network, and a failed block can be tried again
    bench
        .send(pages::Message::Home(HomeMessage::LoadDiscover))
        .await;
    assert_eq!(bench.app.pages.home(), ["Zebra"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_instance_is_made_only_of_a_right_form() {
    let mut bench = Bench::new("{}");
    write_instance(&bench, "Vanilla 1.21.1");
    bench.go(Route::InstanceNew).await;
    let start = NewStart {
        taken: vec!["Vanilla 1.21.1".into()],
        ..releases()
    };
    bench
        .new_instance(NewMessage::Loaded(1, Ok(start.into())))
        .await;
    assert_eq!(bench.app.pages.new_instance().1, "Vanilla 1.21.1 (2)");
    bench.new_instance(NewMessage::Next).await;
    bench.new_instance(NewMessage::Name("a/b".into())).await;
    bench.new_instance(NewMessage::Next).await;
    assert_eq!(bench.app.pages.new_instance().0, Step::Name);
    bench.new_instance(NewMessage::Name("Mine".into())).await;
    bench.new_instance(NewMessage::Next).await;
    bench.new_instance(NewMessage::Window("wide".into())).await;
    bench.new_instance(NewMessage::Create).await;
    let made = bench.dir.path().join("instances/Mine");
    assert!(!made.exists());
    bench
        .new_instance(NewMessage::Window("800x600".into()))
        .await;
    bench.new_instance(NewMessage::Ram("24".into())).await;
    bench.new_instance(NewMessage::Create).await;
    let text = std::fs::read_to_string(made.join("rml.json")).unwrap();
    for part in ["\"1.21.1\"", "\"24G\"", "800", "600"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert_eq!(bench.app.route, Route::Section(Section::Library));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_is_shown_before_anything_is_written() {
    let mut bench = Bench::new("{}");
    write_instance(&bench, "SkyFarm");
    let source = prism(bench.dir.path());
    bench.go(Route::InstanceImport).await;
    let import = |m| pages::Message::InstanceImport(m);
    bench
        .send(import(ImportMessage::Path(source.display().to_string())))
        .await;
    bench.send(import(ImportMessage::Read)).await;
    // The name of the source is taken
    assert_eq!(bench.app.pages.import().0, "SkyFarm 2");
    let made = bench.dir.path().join("instances/SkyFarm 2");
    bench.send(import(ImportMessage::Import)).await;
    assert!(!made.exists(), "not trusted yet");
    bench.send(import(ImportMessage::Trust(true))).await;
    bench.send(import(ImportMessage::Import)).await;
    assert!(made.join("mods/a.jar").is_file());
    assert_eq!(bench.app.pages.import().1.as_deref(), Some("SkyFarm 2"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launch_with_options_starts_rml_run() {
    let mut bench = Bench::new("{}");
    write_instance(&bench, "Zebra");
    bench.go(Route::Launch("Zebra".into())).await;
    bench.app.env.games.program = Some(("true", Vec::new()));
    let launch = |m| pages::Message::Launch(m);
    bench.send(launch(LaunchMessage::Offline(true))).await;
    bench
        .send(launch(LaunchMessage::Text(Field::Ram, "3G".into())))
        .await;
    bench.send(launch(LaunchMessage::Play)).await;
    let key = "instance Zebra";
    assert_eq!(bench.app.route, Route::Game(key.into()));
    let game = bench.app.env.games.get(key).unwrap();
    assert_eq!(
        game.spec.args(),
        ["run", "--instance-name=Zebra", "--offline", "--ram=3G"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_file_is_replaced_only_after_a_yes() {
    let mut bench = Bench::new("{}");
    let dir = write_instance(&bench, "Zebra");
    let file = dir.join("launch.json");
    std::fs::write(&file, "mine").unwrap();
    bench.go(Route::Launch("Zebra".into())).await;
    bench.app.env.games.program = Some(("true", Vec::new()));
    let launch = |m| pages::Message::Launch(m);
    bench.send(launch(LaunchMessage::AskSave)).await;
    let path = file.display().to_string();
    bench.send(launch(LaunchMessage::SavePath(path))).await;
    bench.send(launch(LaunchMessage::Save)).await;
    assert!(bench.app.confirm.is_some());
    bench.run(Message::No).await;
    assert_eq!(bench.app.env.games.active().count(), 0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
}

/// What a failed step leaves behind is removed, and nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_creation_leaves_nothing() {
    let mut bench = Bench::new("{}");
    let other = write_instance(&bench, "Other");
    bench.go(Route::InstanceNew).await;
    bench
        .new_instance(NewMessage::Loaded(1, Ok(releases().into())))
        .await;
    bench.new_instance(NewMessage::Name("Mine".into())).await;
    let icon = Some("no such icon".to_string());
    bench.new_instance(NewMessage::Icon(icon)).await;
    bench.new_instance(NewMessage::Create).await;
    assert!(!bench.dir.path().join("instances/Mine").exists());
    assert!(other.join("rml.json").is_file());
}

/// Accounts of Microsoft and Ely.by may have the same name.
#[tokio::test(flavor = "multi_thread")]
async fn accounts_of_one_name_are_told_apart() {
    use crate::gui::pages::testing::{LaunchAccount, SavedAccount};
    let account = |ely| SavedAccount {
        name: "Steve".into(),
        ely,
    };
    assert_ne!(account(true).to_string(), account(false).to_string());
    for (ely, option) in [(true, "--ely"), (false, "--no-ely")] {
        let mut bench = Bench::new("{}");
        write_instance(&bench, "Zebra");
        bench.go(Route::Launch("Zebra".into())).await;
        bench.app.env.games.program = Some(("true", Vec::new()));
        let launch = |m| pages::Message::Launch(m);
        let chosen = LaunchAccount::Profile(account(ely));
        bench.send(launch(LaunchMessage::Account(chosen))).await;
        bench.send(launch(LaunchMessage::Play)).await;
        let game = bench.app.env.games.get("instance Zebra").unwrap();
        let args = game.spec.args();
        assert!(args.contains(&"--profile=Steve".to_string()), "{args:?}");
        assert!(args.contains(&option.to_string()), "{args:?}");
    }
}
