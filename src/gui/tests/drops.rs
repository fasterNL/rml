//! Files dropped on the window, and what the pages of servers and instances do
//! with a world, a name and a schedule. Nothing is downloaded or started.

use std::io::Write;
use std::path::{Path, PathBuf};

use rmlib::extra::server::{CoreChoice, Properties, ServerConfig, ServerCore, Servers};

use super::instance::{instance, jar};
use super::{Bench, save};
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::{
    FriendsMessage, InstanceMessage, ServerKey, ServerManage, ServerMessage, ServerSettings,
    SettingsPageMessage,
};
use crate::gui::route::{InstanceTab, Route, Section, ServerTab};
use crate::gui::tasks::{Changed, Job};

fn zip(path: &Path, names: &[&str]) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for name in names {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"{}").unwrap();
    }
    zip.finish().unwrap();
    path.to_path_buf()
}

fn file(bench: &Bench, name: &str) -> PathBuf {
    bench.dir.path().join("dropped").join(name)
}

fn mod_jar(bench: &Bench, name: &str) -> PathBuf {
    let path = file(bench, name);
    jar(&path, "new", "New", "1.0");
    path
}

fn servers(bench: &Bench) -> Servers {
    Servers::at(bench.dir.path().join("servers"))
}

fn server(bench: &Bench, name: &str, core: ServerCore) -> PathBuf {
    let core = CoreChoice::new(core, (core != ServerCore::Vanilla).then_some("45"));
    let server = servers(bench)
        .create_with_core(
            name,
            &ServerConfig::new("1.21.1"),
            &Properties::new_server(),
            &core,
        )
        .unwrap();
    std::fs::create_dir_all(server.dir.join("world")).unwrap();
    server.dir
}

async fn drop_on(bench: &mut Bench, path: &Path) {
    let path = path.display().to_string();
    bench.run(Message::Dropped(path)).await;
}

async fn go_instance(bench: &mut Bench, name: &str, tab: InstanceTab) {
    let name = name.to_string();
    bench.run(Message::Go(Route::Instance { name, tab })).await;
}

async fn go_server(bench: &mut Bench, name: &str, tab: ServerTab) {
    let name = name.to_string();
    bench.run(Message::Go(Route::Server { name, tab })).await;
}

async fn on_server(bench: &mut Bench, message: ServerMessage) {
    bench
        .run(Message::Page(pages::Message::Server(message)))
        .await;
}

fn said(bench: &Bench) -> String {
    let texts = bench.app.toasts.iter().map(|t| t.toast.text.as_str());
    texts.collect::<Vec<_>>().join("\n")
}

fn dialog(bench: &Bench) -> bool {
    let app = &bench.app;
    app.pages.dialog(&app.route, &app.env).is_some()
}

#[tokio::test(flavor = "multi_thread")]
async fn files_go_into_the_instance_shown() {
    let mut bench = Bench::new("{}");
    let dir = instance(&bench, "Main");
    go_instance(&mut bench, "Main", InstanceTab::Overview).await;
    let new = mod_jar(&bench, "new.jar");
    drop_on(&mut bench, &new).await;
    assert!(dir.join("mods/new.jar").is_file(), "{}", said(&bench));
    let shown = |tab| Route::Instance {
        name: "Main".into(),
        tab,
    };
    assert_eq!(bench.app.route, shown(InstanceTab::Mods));
    let shader = zip(&file(&bench, "shine.zip"), &["shaders/final.fsh"]);
    drop_on(&mut bench, &shader).await;
    assert!(dir.join("shaderpacks/shine.zip").is_file());
    let world = zip(&file(&bench, "Island.zip"), &["level.dat"]);
    drop_on(&mut bench, &world).await;
    assert!(dir.join("saves/Island/level.dat").is_file());

    // A name that is taken is asked about
    std::fs::write(dir.join("mods/new.jar"), "old").unwrap();
    drop_on(&mut bench, &new).await;
    assert!(bench.app.confirm.is_some());
    assert_eq!(std::fs::read(dir.join("mods/new.jar")).unwrap(), b"old");
    // What comes meanwhile waits for the answer
    let other = mod_jar(&bench, "other.jar");
    drop_on(&mut bench, &other).await;
    assert!(!dir.join("mods/other.jar").exists());
    bench.run(Message::Yes).await;
    assert_ne!(std::fs::read(dir.join("mods/new.jar")).unwrap(), b"old");
    assert!(dir.join("mods/other.jar").is_file());

    // A plugin is for a server
    let plugin = zip(&file(&bench, "plugin.jar"), &["plugin.yml"]);
    drop_on(&mut bench, &plugin).await;
    assert!(said(&bench).contains("plugin.jar"));
    assert!(!dir.join("mods/plugin.jar").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn files_go_into_the_server_shown() {
    let mut bench = Bench::new("{}");
    let dir = server(&bench, "Fabric", ServerCore::Fabric);
    go_server(&mut bench, "Fabric", ServerTab::Console).await;
    let new = mod_jar(&bench, "new.jar");
    drop_on(&mut bench, &new).await;
    assert!(dir.join("mods/new.jar").is_file(), "{}", said(&bench));
    let plugin = zip(&file(&bench, "plugin.jar"), &["plugin.yml"]);
    drop_on(&mut bench, &plugin).await;
    assert!(said(&bench).contains("loads mods, not plugins"));
    assert!(!dir.join("mods/plugin.jar").exists());
    let data = zip(&file(&bench, "land.zip"), &["pack.mcmeta", "data/a/b.json"]);
    drop_on(&mut bench, &data).await;
    assert!(
        dir.join("world/datapacks/land.zip").is_file(),
        "{}",
        said(&bench)
    );

    // A world is asked about first
    let world = zip(&file(&bench, "Island.zip"), &["level.dat"]);
    drop_on(&mut bench, &world).await;
    assert!(dialog(&bench));
    assert!(!dir.join("world/level.dat").exists());
    on_server(&mut bench, ServerMessage::Manage(ServerManage::Import)).await;
    assert!(dir.join("world/level.dat").is_file(), "{}", said(&bench));

    // Asked again for one of a newer version
    bench.app.pages.server().pretend_newer("/nowhere");
    let manage = ServerManage::Names(Vec::new());
    on_server(&mut bench, ServerMessage::Manage(manage)).await;
    let ended = Job::files("x", Changed::Servers, || Ok(String::new()));
    bench.app.env.tasks.add(ended);
    let next = bench.app.env.tasks.next().map(Message::Task);
    bench.settle(next).await;
    assert!(bench.app.confirm.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn elsewhere_only_what_is_imported_is_taken() {
    let mut bench = Bench::new("{}");
    let home = Route::Section(Section::Library);
    bench.run(Message::Go(home.clone())).await;
    let new = mod_jar(&bench, "new.jar");
    drop_on(&mut bench, &new).await;
    assert!(said(&bench).contains("open an instance or a server"));
    let unknown = file(&bench, "notes.txt");
    std::fs::write(&unknown, "hello").unwrap();
    drop_on(&mut bench, &unknown).await;
    assert!(said(&bench).contains("notes.txt"));
    assert_eq!(bench.app.route, home);
    let pack = zip(&file(&bench, "pack.mrpack"), &["modrinth.index.json"]);
    drop_on(&mut bench, &pack).await;
    let path = pack.display().to_string();
    assert_eq!(bench.app.route, Route::ImportFile(path));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_is_renamed_copied_and_scheduled() {
    let mut bench = Bench::new("{}");
    server(&bench, "Old", ServerCore::Vanilla);
    server(&bench, "Other", ServerCore::Vanilla);
    go_server(&mut bench, "Old", ServerTab::Console).await;
    let manage = ServerMessage::Manage;
    on_server(&mut bench, manage(ServerManage::AskName(false))).await;
    on_server(&mut bench, manage(ServerManage::Name("Other".into()))).await;
    on_server(&mut bench, manage(ServerManage::Submit)).await;
    assert!(dialog(&bench), "a taken name is refused");
    on_server(&mut bench, manage(ServerManage::Name("New".into()))).await;
    on_server(&mut bench, manage(ServerManage::Submit)).await;
    assert_eq!(servers(&bench).names().unwrap(), ["New", "Other"]);
    let shown = Route::Server {
        name: "New".into(),
        tab: ServerTab::Console,
    };
    assert_eq!(bench.app.route, shown);
    on_server(&mut bench, manage(ServerManage::AskName(true))).await;
    on_server(&mut bench, manage(ServerManage::Submit)).await;
    assert_eq!(servers(&bench).names().unwrap(), ["New", "New 2", "Other"]);

    go_server(&mut bench, "New", ServerTab::Settings).await;
    for (key, value) in [(ServerKey::Every, "6"), (ServerKey::EveryKeep, "3")] {
        let set = ServerSettings::Set(key, value.to_string().into());
        on_server(&mut bench, ServerMessage::Settings(set)).await;
    }
    on_server(&mut bench, ServerMessage::Settings(ServerSettings::Save)).await;
    let config = servers(&bench).get("New").unwrap().config;
    assert_eq!(config.backup_every_hours, Some(6));
    assert_eq!(config.backup_every_keep, Some(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_world_becomes_a_server_and_another_is_imported() {
    let mut bench = Bench::new("{}");
    let dir = instance(&bench, "Main");
    go_instance(&mut bench, "Main", InstanceTab::Worlds).await;
    let friends = InstanceMessage::Friends;
    bench
        .on(friends(FriendsMessage::AskFriends("Home".into())))
        .await;
    // Without the EULA nothing is made
    bench.on(friends(FriendsMessage::Create)).await;
    assert!(dialog(&bench));
    assert!(bench.app.env.tasks.idle());
    bench.on(InstanceMessage::Close).await;

    bench.on(friends(FriendsMessage::AskImport)).await;
    let world = zip(&file(&bench, "Island.zip"), &["level.dat"]);
    let typed = world.display().to_string();
    bench.on(friends(FriendsMessage::Path(typed))).await;
    bench.on(friends(FriendsMessage::Import)).await;
    assert!(
        dir.join("saves/Island/level.dat").is_file(),
        "{}",
        said(&bench)
    );

    // The page of the server that was made is shown, with what was left out
    bench
        .app
        .pages
        .instance()
        .pretend_made("Party", "Left out: a.jar.");
    let ended = Job::files("x", Changed::Servers, || Ok(String::new()));
    bench.app.env.tasks.add(ended);
    let next = bench.app.env.tasks.next().map(Message::Task);
    bench.settle(next).await;
    let shown = Route::Server {
        name: "Party".into(),
        tab: ServerTab::Console,
    };
    assert_eq!(bench.app.route, shown);
    assert!(said(&bench).contains("a.jar"));
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_are_only_looked_for_when_asked() {
    let mut bench = Bench::new("{}");
    assert!(!bench.app.env.prefs.check_updates);
    let settings = Route::Section(Section::Settings);
    bench.run(Message::Go(settings)).await;
    let on = SettingsPageMessage::CheckOnOpen(true);
    bench.run(Message::Page(pages::Message::Settings(on))).await;
    assert!(bench.app.env.prefs.check_updates);
}

async fn shoot(bench: &mut Bench, name: &str) {
    let size = iced::Size::new(960.0, 640.0);
    save(&bench.picture(size).await, &format!("new/{name}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_new_dialogs_and_settings_are_drawn() {
    let mut bench = Bench::new(r#"{ "mode": "dark", "language": "ru" }"#);
    instance(&bench, "Main");
    server(&bench, "Weekend", ServerCore::Vanilla);
    go_instance(&mut bench, "Main", InstanceTab::Worlds).await;
    shoot(&mut bench, "worlds").await;
    let ask = FriendsMessage::AskFriends("Home".into());
    bench.on(InstanceMessage::Friends(ask)).await;
    shoot(&mut bench, "friends").await;
    go_server(&mut bench, "Weekend", ServerTab::Console).await;
    on_server(&mut bench, ServerMessage::More).await;
    shoot(&mut bench, "server-menu").await;
    let ask = ServerManage::AskImport(String::new(), String::new());
    on_server(&mut bench, ServerMessage::Manage(ask)).await;
    shoot(&mut bench, "server-import").await;
    let settings = Route::Section(Section::Settings);
    bench.run(Message::Go(settings)).await;
    let size = iced::Size::new(1280.0, 1400.0);
    save(&bench.picture(size).await, "new/settings");
}
