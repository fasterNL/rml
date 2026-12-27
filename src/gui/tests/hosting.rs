//! The pages of one's own servers. No server is started here.

use std::path::PathBuf;

use iced::Size;
use rmlib::extra::server::{
    CoreChoice, Properties, ServerConfig, ServerContent as Content, ServerCore, Servers,
};

use super::{Bench, save};
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::{
    Control, NewField, ServerContent, ServerList, ServerMessage, ServerNewMessage, ServerSettings,
    ServerWorld, Want,
};
use crate::gui::route::{Route, Section, ServerTab};
use crate::shared::hosting::HostAction;

const WIDE: Size = Size::new(1280.0, 800.0);

fn servers(bench: &Bench) -> Servers {
    Servers::at(bench.dir.path().join("servers"))
}

/// A server with a world, a log, a data pack and a player list.
fn make(bench: &Bench, name: &str) -> PathBuf {
    let mut properties = Properties::new_server();
    properties.set("rcon.password", "hunter2");
    properties.set("motd", "Saturday evenings");
    let servers = servers(bench);
    let mut config = ServerConfig::new("1.21.1");
    config.ram = Some("6G".into());
    let server = servers.create(name, &config, &properties).unwrap();
    let write = |file: &str, text: &str| {
        let file = server.dir.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("world/level.dat", "first");
    write("world/datapacks/terralith.zip", "");
    write(
        "logs/rml-console.log",
        "[18:00:01] [Server thread/INFO]: Starting minecraft server version 1.21.1\n\
         [18:00:09] [Server thread/WARN]: Can't keep up! Is the server overloaded?\n\
         [18:00:12] [Server thread/INFO]: Done (7.921s)! For help, type \"help\"\n\
         [18:04:00] [Server thread/ERROR]: Encountered an unexpected exception\n",
    );
    write("whitelist.json", r#"[{"name":"Alex","uuid":"1"}]"#);
    write("ops.json", r#"[{"name":"Alex","uuid":"1","level":4}]"#);
    server.dir
}

async fn open(bench: &mut Bench, name: &str, tab: ServerTab) {
    let name = name.to_string();
    bench.run(Message::Go(Route::Server { name, tab })).await;
}

async fn on(bench: &mut Bench, message: ServerMessage) {
    bench
        .run(Message::Page(pages::Message::Server(message)))
        .await;
}

async fn shoot(bench: &mut Bench, name: &str) {
    save(&bench.picture(WIDE).await, &format!("dark/{name}"));
}

async fn answer(bench: &mut Bench) {
    let word = bench.app.confirm.as_ref().and_then(|c| c.word.clone());
    if let Some(word) = word {
        bench.run(Message::Typed(word)).await;
    }
    bench.run(Message::Yes).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn server_pages_are_drawn() {
    let mut bench = Bench::new(r#"{ "mode": "dark" }"#);
    let list = Route::Section(Section::Servers);
    bench.run(Message::Go(list.clone())).await;
    shoot(&mut bench, "servers-empty").await;
    make(&bench, "Survival");
    make(&bench, "Creative");
    bench.run(Message::Go(list)).await;
    shoot(&mut bench, "servers").await;

    for (tab, what) in [
        (ServerTab::Console, "server-console"),
        (ServerTab::Players, "server-players"),
        (ServerTab::Settings, "server-settings"),
        (ServerTab::World, "server-world"),
        (ServerTab::Content, "server-content"),
    ] {
        open(&mut bench, "Survival", tab).await;
        shoot(&mut bench, what).await;
    }
    open(&mut bench, "Survival", ServerTab::Console).await;
    bench.app.pages.server().pretend_runs(&["Alex", "Sam"]);
    shoot(&mut bench, "server-running").await;

    let core = CoreChoice::new(ServerCore::Paper, Some("45"));
    let server = servers(&bench)
        .create_with_core(
            "Plugins",
            &ServerConfig::new("1.21.1"),
            &Properties::new_server(),
            &core,
        )
        .unwrap();
    std::fs::create_dir_all(server.dir.join("plugins")).unwrap();
    for jar in ["essentials.jar", "worldedit.jar.disabled"] {
        std::fs::write(server.dir.join("plugins").join(jar), "").unwrap();
    }
    open(&mut bench, "Plugins", ServerTab::Content).await;
    shoot(&mut bench, "server-plugins").await;

    bench.run(Message::Go(Route::ServerNew)).await;
    shoot(&mut bench, "server-new").await;
    for message in [
        ServerNewMessage::Want(Want::Plugins),
        ServerNewMessage::Text(NewField::Name, "Weekend".into()),
    ] {
        bench
            .run(Message::Page(pages::Message::ServerNew(message)))
            .await;
    }
    shoot(&mut bench, "server-new-plugins").await;
    for message in [
        ServerNewMessage::Want(Want::Own),
        ServerNewMessage::Text(NewField::Jar, "/nowhere/beta 1.7.3.jar".into()),
    ] {
        new_server(&mut bench, message).await;
    }
    shoot(&mut bench, "server-new-own").await;

    own_directory(&bench, "beta 1.7.3", &["craftbukkit.jar", "server.jar"]);
    bench
        .run(Message::Go(Route::Section(Section::Servers)))
        .await;
    shoot(&mut bench, "servers-not-set-up").await;
    servers_list(&mut bench, ServerList::SetUp("beta 1.7.3".into())).await;
    shoot(&mut bench, "server-set-up").await;
}

async fn new_server(bench: &mut Bench, message: ServerNewMessage) {
    bench
        .run(Message::Page(pages::Message::ServerNew(message)))
        .await;
}

async fn servers_list(bench: &mut Bench, message: ServerList) {
    bench
        .run(Message::Page(pages::Message::Servers(message)))
        .await;
}

/// A directory of the user with jars, which is no server.
fn own_directory(bench: &Bench, name: &str, jars: &[&str]) -> PathBuf {
    let dir = bench.dir.path().join("servers").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    for jar in jars {
        std::fs::write(dir.join(jar), "not a zip").unwrap();
    }
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn an_own_jar_names_its_version() {
    let mut bench = Bench::new("{}");
    bench.run(Message::Go(Route::ServerNew)).await;
    new_server(&mut bench, ServerNewMessage::Want(Want::Own)).await;
    let name = ServerNewMessage::Text(NewField::Name, "Old".into());
    new_server(&mut bench, name).await;
    assert!(bench.app.pages.server_new().ordered().is_err());

    let jar = bench.dir.path().join("beta 1.7.3.jar");
    let typed = jar.display().to_string();
    new_server(&mut bench, ServerNewMessage::Text(NewField::Jar, typed)).await;
    let ordered = bench.app.pages.server_new().ordered().unwrap();
    assert_eq!(ordered, (Some(jar), "b1.7.3".to_string()));

    // What the user typed stays with another jar
    let version = ServerNewMessage::Text(NewField::Version, "1.0".into());
    new_server(&mut bench, version).await;
    let other = bench.dir.path().join("a1.2.6.jar").display().to_string();
    new_server(&mut bench, ServerNewMessage::Text(NewField::Jar, other)).await;
    assert_eq!(bench.app.pages.server_new().ordered().unwrap().1, "1.0");

    let version = ServerNewMessage::Text(NewField::Version, String::new());
    new_server(&mut bench, version).await;
    assert!(bench.app.pages.server_new().ordered().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_found_directory_is_set_up_and_stays_if_that_fails() {
    let mut bench = Bench::new("{}");
    let dir = own_directory(&bench, "beta 1.7.3", &["a.jar"]);
    // Accepting the EULA fails on this, after the directory became a server
    std::fs::create_dir(dir.join("eula.txt")).unwrap();
    bench
        .run(Message::Go(Route::Section(Section::Servers)))
        .await;
    let listed = bench.app.pages.servers_unset();
    assert_eq!(listed, ["beta 1.7.3"]);

    servers_list(&mut bench, ServerList::SetUp("beta 1.7.3".into())).await;
    // Not without the EULA
    servers_list(&mut bench, ServerList::Confirm).await;
    assert!(!dir.join("rml-server.json").exists());

    servers_list(&mut bench, ServerList::Eula(true)).await;
    servers_list(&mut bench, ServerList::Confirm).await;
    let server = servers(&bench).get("beta 1.7.3").unwrap();
    assert_eq!(server.config.version_id, "b1.7.3");
    assert_eq!(server.core().unwrap().jar.as_deref(), Some("a.jar"));
    assert!(dir.join("a.jar").is_file());
    assert!(bench.app.pages.servers_unset().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_are_not_read_into_the_window() {
    let mut bench = Bench::new("{}");
    let dir = make(&bench, "Survival");
    open(&mut bench, "Survival", ServerTab::Settings).await;
    let shown = bench.app.pages.server().stored();
    assert!(shown.contains("rcon.password") && !shown.contains("hunter2"));

    // Saving something else leaves it as it is
    let key = crate::gui::pages::testing::ServerKey::Ram;
    let typed = "8G".to_string().into();
    on(
        &mut bench,
        ServerMessage::Settings(ServerSettings::Set(key, typed)),
    )
    .await;
    on(&mut bench, ServerMessage::Settings(ServerSettings::Save)).await;
    let text = std::fs::read_to_string(dir.join("server.properties")).unwrap();
    assert!(text.contains("hunter2") && text.contains("Saturday evenings"));
    let server = servers(&bench).get("Survival").unwrap();
    assert_eq!(server.config.ram.as_deref(), Some("8G"));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_stops_deletes_or_restores_asks_first() {
    let mut bench = Bench::new("{}");
    let dir = make(&bench, "Survival");
    let backup = servers(&bench)
        .backup("Survival", None, std::time::Duration::ZERO)
        .unwrap()
        .backup
        .id;
    std::fs::write(dir.join("world/level.dat"), "second").unwrap();
    std::fs::create_dir_all(dir.join("mods")).unwrap();
    std::fs::write(dir.join("mods/one.jar"), "").unwrap();
    open(&mut bench, "Survival", ServerTab::World).await;
    let level = || std::fs::read_to_string(dir.join("world/level.dat")).unwrap();

    // A server that runs is neither restored nor deleted
    bench.app.pages.server().pretend_runs(&["Alex"]);
    let restore = ServerMessage::World(ServerWorld::AskRestore(backup.clone()));
    on(&mut bench, restore.clone()).await;
    on(&mut bench, ServerMessage::AskDelete).await;
    assert!(bench.app.confirm.is_none());
    assert_eq!(level(), "second");

    let row = bench.app.pages.server().row();
    for action in [HostAction::Stop, HostAction::Restart, HostAction::Kill] {
        let ask = Control::Ask(row.clone(), action);
        on(&mut bench, ServerMessage::Control(ask)).await;
        assert!(bench.app.confirm.is_some(), "{action:?}");
        bench.run(Message::No).await;
    }

    open(&mut bench, "Survival", ServerTab::World).await;
    on(&mut bench, restore).await;
    assert_eq!(level(), "second");
    answer(&mut bench).await;
    assert_eq!(level(), "first");

    let pack = dir.join("world/datapacks/terralith.zip");
    let ask = ServerWorld::AskRemovePack("terralith.zip".into());
    on(&mut bench, ServerMessage::World(ask)).await;
    assert!(pack.exists());
    answer(&mut bench).await;
    assert!(!pack.exists());

    let jar = dir.join("mods/one.jar");
    let ask = ServerContent::AskRemove(jar.clone());
    on(&mut bench, ServerMessage::Content(ask)).await;
    assert!(jar.exists());
    bench.run(Message::No).await;
    assert!(jar.exists());

    on(&mut bench, ServerMessage::AskDelete).await;
    assert!(dir.exists());
    answer(&mut bench).await;
    assert!(!dir.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_own_jar_loads_is_chosen_in_the_window() {
    let mut bench = Bench::new(r#"{ "mode": "dark" }"#);
    let jar = bench.dir.path().join("core.jar");
    std::fs::write(&jar, "not a zip").unwrap();
    let (config, properties) = (ServerConfig::new("b1.7.3"), Properties::new_server());
    let server = servers(&bench)
        .create_custom("Own", &config, &properties, &jar)
        .unwrap();
    open(&mut bench, "Own", ServerTab::Content).await;
    assert_eq!(bench.app.pages.server().listed(), Some((None, 0)));
    shoot(&mut bench, "server-content-ask").await;

    let plugins = Some(Content::Plugins);
    std::fs::create_dir_all(server.dir.join("plugins")).unwrap();
    std::fs::create_dir_all(server.dir.join("mods")).unwrap();
    std::fs::write(server.dir.join("plugins/one.jar"), "").unwrap();
    std::fs::write(server.dir.join("mods/two.jar"), "").unwrap();
    on(
        &mut bench,
        ServerMessage::Content(ServerContent::Loads(plugins)),
    )
    .await;
    let chosen = || {
        servers(&bench)
            .get("Own")
            .unwrap()
            .chosen_content()
            .unwrap()
    };
    assert_eq!(chosen(), plugins);
    assert_eq!(bench.app.pages.server().listed(), Some((plugins, 1)));

    let mods = Some(Content::Mods);
    on(
        &mut bench,
        ServerMessage::Content(ServerContent::Loads(mods)),
    )
    .await;
    assert_eq!(bench.app.pages.server().listed(), Some((mods, 1)));
    shoot(&mut bench, "server-content-own").await;
}
