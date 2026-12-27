//! Forge where the other loaders are: what is stored and started, and pictures of it.

use std::sync::Arc;

use iced::Size;
use rmlib::extra::instances::{Loader, PlayEvent};
use rmlib::extra::server::ServerCore;

use super::Bench;
use super::forms::releases;
use super::instance::instance;
use crate::gui::games;
use crate::gui::pages;
use crate::gui::pages::testing::{
    Field, InstanceMessage, LaunchMessage, LibraryLoader, LibraryMessage, NewMessage, NewStart,
    SettingKey, SettingsMessage, Version, VersionsMessage, VersionsTab,
};
use crate::gui::pages::testing_rest::{WelcomeLoader, WelcomeMessage};
use crate::gui::prefs::{LibraryView, Mode};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::tasks::{Changed, Job, Queue, State};

const WIDE: Size = Size::new(1280.0, 800.0);
const SMALL: Size = Size::new(960.0, 640.0);

fn stored(bench: &Bench, name: &str) -> serde_json::Value {
    let file = bench.dir.path().join("instances").join(name);
    serde_json::from_slice(&std::fs::read(file.join("rml.json")).unwrap()).unwrap()
}

fn write(bench: &Bench, name: &str, config: &str) {
    let dir = bench.dir.path().join("instances").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rml.json"), config).unwrap();
}

async fn new(bench: &mut Bench, message: NewMessage) {
    bench.send(pages::Message::InstanceNew(message)).await;
}

async fn versions(bench: &mut Bench, message: VersionsMessage) {
    bench.send(pages::Message::Versions(message)).await;
}

/// A new instance on its first step, with a version that Forge has nothing for.
async fn new_page(bench: &mut Bench) {
    bench.go(Route::InstanceNew).await;
    let mut start: NewStart = releases();
    start.versions.push(Version {
        id: "1.5.2".into(),
        kind: "release".into(),
        date: "2013-04-25".into(),
        installed: false,
    });
    new(bench, NewMessage::Loaded(1, Ok(start.into()))).await;
}

/// The releases of the loaders for `version`, as if they had come.
async fn builds(bench: &mut Bench, version: &str, forge: &[&str]) {
    let some = |list: &[&str]| list.iter().map(|v| v.to_string()).collect();
    let builds = vec![
        (Loader::Fabric, some(&["0.16.9"])),
        (Loader::Quilt, some(&["0.27.1"])),
        (Loader::NeoForge, some(&[])),
        (Loader::Forge, some(forge)),
    ];
    let message = NewMessage::Builds(version.into(), Arc::new(builds));
    new(bench, message).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_instance_has_forge_only_where_there_is_one() {
    let mut bench = Bench::new("{}");
    new_page(&mut bench).await;
    new(&mut bench, NewMessage::Loader(Some(Loader::Forge))).await;
    new(&mut bench, NewMessage::Version("1.5.2".into())).await;
    builds(&mut bench, "1.5.2", &[]).await;
    assert_eq!(bench.app.pages.new_instance().1, "Vanilla 1.5.2");

    new(&mut bench, NewMessage::Version("1.20.4".into())).await;
    builds(&mut bench, "1.20.4", &["49.2.0", "49.1.0"]).await;
    new(&mut bench, NewMessage::Loader(Some(Loader::Forge))).await;
    assert_eq!(bench.app.pages.new_instance().1, "Forge 1.20.4");
    new(&mut bench, NewMessage::Build("49.1.0".into())).await;
    new(&mut bench, NewMessage::Create).await;
    let config = stored(&bench, "Forge 1.20.4");
    assert_eq!(config["forge"], "49.1.0");
    assert!(config["neoforge"].is_null(), "{config}");
}

#[tokio::test(flavor = "multi_thread")]
async fn another_minecraft_takes_the_latest_forge() {
    let mut bench = Bench::new("{}");
    let forge = r#"{ "version_id": "1.20.1", "forge": "47.4.32" }"#;
    write(&bench, "Zebra", forge);
    bench.open("Zebra", InstanceTab::Settings).await;
    let set = |key, value: &str| InstanceMessage::Settings(SettingsMessage::Set(key, value.into()));
    let save = InstanceMessage::Settings(SettingsMessage::Save);
    bench.on(set(SettingKey::Version, "1.21.1")).await;
    bench.on(save.clone()).await;
    assert_eq!(stored(&bench, "Zebra")["forge"], "latest");

    // A release that is typed with it stays
    bench.on(set(SettingKey::Version, "1.20.1")).await;
    bench.on(set(SettingKey::LoaderVersion, "47.4.32")).await;
    bench.on(save.clone()).await;
    assert_eq!(stored(&bench, "Zebra")["forge"], "47.4.32");

    for loader in ["fabric", "forge"] {
        bench.on(set(SettingKey::Loader, loader)).await;
    }
    bench.on(save.clone()).await;
    assert_eq!(stored(&bench, "Zebra")["forge"], "47.4.32");

    // A release of another loader does not
    bench.on(set(SettingKey::Loader, "fabric")).await;
    bench.on(save.clone()).await;
    let config = stored(&bench, "Zebra");
    assert!(
        config["forge"].is_null() && config["fabric"] == "latest",
        "{config}"
    );
    bench.on(set(SettingKey::Loader, "forge")).await;
    bench.on(save).await;
    let config = stored(&bench, "Zebra");
    assert_eq!(config["forge"], "latest");
    assert!(config["fabric"].is_null(), "{config}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_library_is_filtered_by_forge() {
    let mut bench = Bench::new("{}");
    write(
        &bench,
        "Old",
        r#"{ "version_id": "1.12.2", "forge": "latest" }"#,
    );
    write(
        &bench,
        "New",
        r#"{ "version_id": "1.21.1", "neoforge": "latest" }"#,
    );
    bench.page(LibraryMessage::Reload).await;
    bench
        .page(LibraryMessage::Loader(LibraryLoader::Forge))
        .await;
    assert_eq!(bench.app.pages.library().names(), ["Old"]);
    bench
        .page(LibraryMessage::Loader(LibraryLoader::NeoForge))
        .await;
    assert_eq!(bench.app.pages.library().names(), ["New"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_old_forge_starts_with_another_jar() {
    let mut bench = Bench::new("{}");
    write(&bench, "Old", r#"{ "version_id": "1.12.2" }"#);
    write(&bench, "New", r#"{ "version_id": "1.13.2" }"#);
    let saved = r#"{ "version_id": "1.13.2", "forge": "25.0.223" }"#;
    write(&bench, "Saved", saved);
    bench.app.env.games.program = Some(("true", Vec::new()));
    for (name, starts) in [("Old", true), ("New", false)] {
        bench.go(Route::Launch(name.into())).await;
        for message in [
            LaunchMessage::Loader(Some(Loader::Forge)),
            LaunchMessage::Text(Field::Build, "1.0".into()),
            LaunchMessage::Text(Field::Jar, "/tmp/client.jar".into()),
            LaunchMessage::Play,
        ] {
            bench.send(pages::Message::Launch(message)).await;
        }
        let game = bench.app.env.games.get(&format!("instance {name}"));
        assert_eq!(game.is_some(), starts, "{name}");
        if let Some(game) = game {
            let args = game.spec.args();
            assert!(args.contains(&"--forge=1.0".to_string()), "{args:?}");
        }
    }
    // The loader of the instance counts too
    bench.go(Route::Launch("Saved".into())).await;
    for message in [
        LaunchMessage::Text(Field::Jar, "/tmp/client.jar".into()),
        // Without a preparation, which would install the game
        LaunchMessage::Offline(true),
        LaunchMessage::Play,
    ] {
        bench.send(pages::Message::Launch(message)).await;
    }
    assert!(bench.app.env.games.get("instance Saved").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_steps_of_forge_are_not_stopped() {
    for (loader, stops) in [(Loader::Forge, false), (Loader::Fabric, true)] {
        let mut queue = Queue::default();
        let (told, heard) = tokio::sync::oneshot::channel::<()>();
        let id = queue.add(Job::online(
            "a",
            Changed::Library,
            move |progress| async move {
                let version = "47.4.32".to_string();
                games::report(&progress, PlayEvent::InstallingLoader { loader, version });
                let _ = told.send(());
                std::future::pending().await
            },
        ));
        let _running = queue.next();
        heard.await.unwrap();
        assert_eq!(queue.get(id).unwrap().state, State::Running);
        assert_eq!(queue.get(id).unwrap().can_stop(), stops, "{loader}");
        queue.stop_all();
    }
}

#[cfg(feature = "forge")]
#[tokio::test]
async fn forge_for_an_old_version_is_an_empty_list() {
    use crate::gui::pages::testing::Versions;
    let found = Versions::listed("forge", "1.5.2").await.unwrap();
    assert!(found.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_instance_can_have_forge() {
    let mut bench = Bench::new("{}");
    bench.go(Route::Welcome).await;
    use WelcomeMessage as W;
    for message in [
        W::Next,
        W::Next,
        W::Next,
        W::Versions(Ok(vec!["1.21.1".into(), "1.20.1".into()])),
        W::Name("World".into()),
        W::Version("1.20.1".into()),
        W::Loader(WelcomeLoader::Forge),
        W::Next,
    ] {
        bench.send(pages::Message::Welcome(message)).await;
    }
    assert_eq!(stored(&bench, "World")["forge"], "latest");
}

async fn shoot(bench: &mut Bench, name: &str) {
    for size in [WIDE, SMALL] {
        super::save(&bench.picture(size).await, name);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pictures_with_forge() {
    for mode in [Mode::Dark, Mode::Light] {
        let mut bench = Bench::new(&format!(r#"{{ "mode": "{}" }}"#, mode.id()));
        let name = |what: &str| format!("{}/forge-{what}", mode.id());
        for (instance, version, loader) in [
            ("Create Forge", "1.20.1", "forge"),
            ("Fabric Survival", "1.21.1", "fabric"),
            ("NeoForge Testing", "1.21.1", "neoforge"),
            ("Pixelmon", "1.12.2", "forge"),
        ] {
            let config = format!(r#"{{ "version_id": "{version}", "{loader}": "latest" }}"#);
            write(&bench, instance, &config);
        }
        bench.page(LibraryMessage::Reload).await;
        shoot(&mut bench, &name("library")).await;
        bench
            .page(LibraryMessage::Loader(LibraryLoader::Forge))
            .await;
        shoot(&mut bench, &name("library-filter")).await;
        bench.page(LibraryMessage::View(LibraryView::List)).await;
        shoot(&mut bench, &name("library-list")).await;

        new_page(&mut bench).await;
        new(&mut bench, NewMessage::Version("1.20.4".into())).await;
        builds(&mut bench, "1.20.4", &["49.2.0", "49.1.0"]).await;
        new(&mut bench, NewMessage::Loader(Some(Loader::Forge))).await;
        shoot(&mut bench, &name("new")).await;
        new(&mut bench, NewMessage::Version("1.5.2".into())).await;
        builds(&mut bench, "1.5.2", &[]).await;
        shoot(&mut bench, &name("new-none")).await;

        bench.open("Create Forge", InstanceTab::Settings).await;
        shoot(&mut bench, &name("settings")).await;
        let dir = instance(&bench, "Plain");
        std::fs::remove_dir_all(dir.join("mods")).unwrap();
        write(&bench, "Plain", r#"{ "version_id": "1.21.1" }"#);
        bench.open("Plain", InstanceTab::Mods).await;
        shoot(&mut bench, &name("vanilla-mods")).await;

        let file = "versions/1.20.1/1.20.1.json";
        for file in [file, "versions/modloaders/forge/1.20.1/47.4.10.json"] {
            let file = bench.dir.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, r#"{"javaVersion":{"majorVersion":17}}"#).unwrap();
        }
        bench.go(Route::Section(Section::Versions)).await;
        let list = ["1.21.1", "1.20.1", "1.12.2", "1.5.2"];
        let list = list.map(|id| (id, "release", "2023-06-12")).to_vec();
        let env = &bench.app.env;
        bench.app.pages.versions().show(list, env);
        versions(&mut bench, VersionsMessage::Choose("1.20.1".into())).await;
        shoot(&mut bench, &name("versions")).await;
        versions(&mut bench, VersionsMessage::Tab(VersionsTab::Loaders)).await;
        versions(&mut bench, VersionsMessage::Loader(3)).await;
        versions(&mut bench, VersionsMessage::Game("1.20.1".into())).await;
        let all = ["47.4.32", "47.4.10", "47.3.0"];
        let all = all.map(|build| (build.to_string(), true)).to_vec();
        versions(&mut bench, VersionsMessage::Builds(3, Ok(Arc::new(all)))).await;
        shoot(&mut bench, &name("versions-loader")).await;
        versions(&mut bench, VersionsMessage::Game("1.5.2".into())).await;
        let none = VersionsMessage::Builds(4, Ok(Arc::default()));
        versions(&mut bench, none).await;
        shoot(&mut bench, &name("versions-none")).await;
        versions(&mut bench, VersionsMessage::Loader(4)).await;
        versions(&mut bench, VersionsMessage::Core(ServerCore::Forge)).await;
        shoot(&mut bench, &name("versions-core")).await;

        bench.go(Route::Welcome).await;
        use WelcomeMessage as W;
        for message in [
            W::Next,
            W::Next,
            W::Next,
            W::Versions(Ok(vec!["1.20.1".into()])),
            W::Version("1.20.1".into()),
            W::Loader(WelcomeLoader::Forge),
        ] {
            bench.send(pages::Message::Welcome(message)).await;
        }
        shoot(&mut bench, &name("welcome")).await;

        bench.go(Route::Launch("Create Forge".into())).await;
        let launch = pages::Message::Launch;
        for message in [
            LaunchMessage::Loader(Some(Loader::Forge)),
            LaunchMessage::Text(Field::Build, "47.4.32".into()),
            LaunchMessage::Text(Field::Jar, "/tmp/client.jar".into()),
            LaunchMessage::Advanced,
            LaunchMessage::Play,
        ] {
            bench.send(launch(message)).await;
        }
        for width in [1280.0, 960.0] {
            let picture = bench.picture(Size::new(width, 2800.0)).await;
            super::save(&picture, &name("launch"));
        }
    }
}
