//! CurseForge in the window, with a local server in place of the site.

#[path = "../../../tests/common/curseforge.rs"]
mod site;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use iced::Size;
use rmlib::extra::modrinth::ProjectType;
use serde_json::json;

use super::Bench;
use super::forms::prism;
use super::instance::jar;
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::{
    CommandsMessage, ContentMessage, FindMessage, ImportMessage, InstanceMessage, LibraryMessage,
    PackMessage, ProjectMessage, ProjectTab, Target, no_key, repair_without_key,
};
use crate::gui::prefs::{LibraryView, Mode};
use crate::gui::route::{Destination, InstanceTab, Route, Section};
use crate::gui::strings::curseforge as words;
use crate::gui::widgets::feedback::Kind;
use crate::gui::widgets::popup::Place;
use crate::shared::content::ContentKind;
use crate::shared::curseforge::{Site, key};
use site::{KEY, pack};

const WIDE: Size = Size::new(1280.0, 800.0);
const SMALL: Size = Size::new(960.0, 640.0);
/// Packs of a loader need its feature.
const LOADER: &str = if cfg!(feature = "fabric") {
    "fabric-0.16.9"
} else {
    ""
};

/// A real mod, or it is not looked into.
fn content(id: &str, version: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.jar");
    jar(&file, id, id, version);
    std::fs::read(file).unwrap()
}

/// One for all tests here: its address is a variable of the whole process.
static SITE: LazyLock<site::Site> = LazyLock::new(|| {
    let site = site::Site::start();
    let project = |id, class, slug: &str, name: &str, about: &str, launchers| {
        site.project(id, class, slug, launchers);
        let mut data = site.data.lock().unwrap();
        let project = data.projects.last_mut().unwrap();
        project["name"] = name.into();
        project["summary"] = about.into();
        project["authors"] = json!([{"name": "Texelsaur"}]);
        project["downloadCount"] = (190_000_000 / id).into();
        project["thumbsUpCount"] = 1_204.into();
        project["dateModified"] = "2026-11-20T10:00:00Z".into();
        project["categories"] = json!([{"id": 420, "name": "Storage", "classId": 6}]);
    };
    let about = "Interactive storage compartments for your workshop.";
    project(1, 6, "drawers", "Storage Drawers", about, true);
    let about = "A library for the mods of one author.";
    project(2, 6, "titanium", "Titanium", about, false);
    let about = "Items and recipes at a glance.";
    project(3, 6, "jei", "Just Enough Items (JEI)", about, true);
    let about = "Twice the resolution of the default look.";
    project(5, 12, "faithful", "Faithful 32x", about, true);
    let about = "Soft shadows and clear water.";
    project(6, 6552, "soft", "Soft Shaders", about, false);
    let about = "Machines, magic and a long list of quests.";
    project(9, 4471, "factory", "Quiet Factory", about, true);
    project(10, 4471, "closed-factory", "Closed Factory", about, false);
    project(11, 4471, "growing", "Growing Factory", about, true);
    project(4, 6, "core", "Core", about, true);
    project(8, 6, "closed-addon", "Closed Addon", about, false);
    site.file(
        101,
        1,
        "drawers-13.8.3.jar",
        &content("drawers", "13.8.3"),
        &[2],
    );
    site.file(102, 2, "titanium-4.0.jar", &content("titanium", "4.0"), &[]);
    site.file(103, 3, "jei-19.21.jar", &content("jei", "19.21"), &[]);
    site.file(
        104,
        1,
        "drawers-13.9.0.jar",
        &content("drawers", "13.9.0"),
        &[],
    );
    site.file(105, 5, "faithful.zip", b"faithful", &[]);
    site.file(106, 6, "soft.zip", b"soft", &[]);
    let files = [(1, 101), (2, 102), (3, 103)];
    let archive = pack("1.0", LOADER, &files);
    site.file(901, 9, "Factory-1.0.zip", &archive, &[]);
    site.file(910, 10, "Closed-1.0.zip", &archive, &[]);
    // Known by their content, which is not that of another project
    let growing = |id, version: &str| {
        let name = format!("Growing-{version}.zip");
        site.file(id, 11, &name, &pack(version, LOADER, &files), &[]);
    };
    growing(911, "2.0");
    growing(912, "2.1");
    let core = |id, name: &str| site.file(id, 4, name, &content("core", name), &[]);
    core(120, "core-1.0.jar");
    core(121, "core-2.0-alpha.jar");
    site.file(126, 8, "closed-1.0.jar", &content("closed", "1.0"), &[4]);
    {
        let mut data = site.data.lock().unwrap();
        let alpha = data.files.iter_mut().find(|file| file["id"] == 121);
        alpha.unwrap()["releaseType"] = 3.into();
        let core = data.projects.iter_mut().find(|project| project["id"] == 4);
        core.unwrap()["latestFilesIndexes"] = json!([]);
        let about = "<h2>Drawers</h2><p>One item each, <b>thousands</b> of them.</p>\
            <ul><li>Compacting drawers</li><li>A controller for a whole wall</li></ul>\
            <p>See <a href=\"https://example.org\">the wiki</a>.</p>\
            <p>Give one with <code>/drawers &lt;player&gt;</code>.</p>";
        let about = json!({ "data": about }).to_string().into_bytes();
        data.contents.insert("/v1/mods/1/description".into(), about);
        for path in ["/modrinth/version_files", "/modrinth/version_files/update"] {
            data.contents.insert(path.into(), b"{}".to_vec());
        }
    }
    // SAFETY: the tests read the environment only through the standard library
    unsafe {
        std::env::set_var(rmlib::extra::curseforge::KEY_VARIABLE, KEY);
        std::env::set_var("RML_CURSEFORGE_API", &site.base);
        std::env::set_var("RML_MODRINTH_API", format!("{}/modrinth", site.base));
    }
    site
});

fn on_site(path: &str) -> Vec<u8> {
    SITE.data.lock().unwrap().contents[path].clone()
}

fn write(bench: &Bench, name: &str) -> PathBuf {
    let dir = bench.dir.path().join("instances").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let config = r#"{ "version_id": "1.21.1", "fabric": "0.16.9" }"#;
    std::fs::write(dir.join("rml.json"), config).unwrap();
    dir
}

fn target(bench: &Bench, name: &str) -> Target {
    Target {
        to: Destination::Instance(name.into()),
        name: name.into(),
        dir: bench.dir.path().join("instances").join(name),
        game: Some("1.21.1".into()),
        loaders: vec!["fabric".into()],
    }
}

/// The browser has downloaded it, under a name of its own.
fn download(bench: &Bench, content: &[u8]) {
    let dir = bench.app.env.downloads();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("file (1).zip"), content).unwrap();
}

async fn project(bench: &mut Bench, message: ProjectMessage) {
    bench.send(pages::Message::Project(message)).await;
}

async fn import(bench: &mut Bench, message: ImportMessage) {
    bench.send(pages::Message::InstanceImport(message)).await;
}

/// The page of a project of CurseForge, to install it into the instance `Survival`.
async fn open(bench: &mut Bench, id: &str, version: Option<&str>) {
    let target = target(bench, "Survival");
    open_for(bench, id, version, target).await;
}

async fn open_for(bench: &mut Bench, id: &str, version: Option<&str>, target: Target) {
    LazyLock::force(&SITE);
    let route = Route::Project {
        site: Site::CurseForge,
        id: id.into(),
        into: Some(target.to.clone()),
        install: false,
        version: version.map(String::from),
    };
    bench.go(route).await;
    let (page, env) = (bench.app.pages.project(), &bench.app.env);
    page.load_curseforge(id, vec![target], env).await;
    page.load_needs(env).await;
}

fn find(message: FindMessage) -> pages::Message {
    pages::Message::Modrinth(message)
}

fn there(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let names = entries.filter_map(|e| e.file_name().into_string().ok());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_goes_to_the_other_site_and_back() {
    let mut bench = Bench::new("{}");
    write(&bench, "Survival");
    let route = Route::Find {
        site: Site::Modrinth,
        into: Some(Destination::Instance("Survival".into())),
        kind: ProjectType::Mod,
    };
    bench.go(route).await;
    bench.send(find(FindMessage::Typed("drawers".into()))).await;
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    let page = bench.app.pages.modrinth();
    let (kind, into, games, loaders) = page.chosen();
    assert_eq!(kind, Some(ProjectType::Mod));
    assert_eq!(into, Some(Destination::Instance("Survival".into())));
    assert_eq!(
        (games, loaders),
        (&["1.21.1".into()][..], &["fabric".into()][..])
    );
    let shown = |command: &str| match cfg!(windows) {
        true => command.replace('\'', "\""),
        false => command.to_string(),
    };
    let command = "rml curseforge search 'drawers' --type mod --game-version '1.21.1' --loader 'fabric' --limit 10";
    assert_eq!(page.told(), shown(command));
    // It filters by loader only together with a version
    bench
        .send(find(FindMessage::DropGame("1.21.1".into())))
        .await;
    let page = bench.app.pages.modrinth();
    assert_eq!(
        page.told(),
        shown("rml curseforge search 'drawers' --type mod --limit 10")
    );

    bench.send(find(FindMessage::Site(Site::Modrinth))).await;
    // Plugins, which CurseForge has nothing of for a server here
    bench.send(find(FindMessage::Type(6))).await;
    let page = bench.app.pages.modrinth();
    assert_eq!(page.chosen().0, Some(ProjectType::Plugin));
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    let page = bench.app.pages.modrinth();
    assert_eq!(page.chosen().0, Some(ProjectType::Mod));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_is_still_chosen_after_a_look_at_the_other_site() {
    let mut bench = Bench::new("{}");
    let paper = Target {
        to: Destination::Server("Lobby".into()),
        loaders: vec!["paper".into()],
        ..target(&bench, "Lobby")
    };
    let route = Route::Find {
        site: Site::Modrinth,
        into: Some(paper.to.clone()),
        kind: ProjectType::Plugin,
    };
    let targets = vec![target(&bench, "First"), target(&bench, "Second"), paper];
    let env = &bench.app.env;
    let page = bench.app.pages.modrinth();
    page.arrive(&route, targets.clone(), env);
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    let page = bench.app.pages.modrinth();
    let (kind, into, _, loaders) = page.chosen();
    assert_eq!(kind, Some(ProjectType::Mod));
    assert_eq!(into, Some(Destination::Instance("First".into())));
    assert_eq!(loaders, ["fabric"]);
    bench.send(find(FindMessage::Site(Site::Modrinth))).await;
    let page = bench.app.pages.modrinth();
    let (kind, into, _, loaders) = page.chosen();
    assert_eq!(kind, Some(ProjectType::Plugin));
    assert_eq!(into, Some(Destination::Server("Lobby".into())));
    assert_eq!(loaders, ["paper"]);

    // The other site is chosen before the targets are read
    let mut bench = Bench::new("{}");
    let second = Destination::Instance("Second".into());
    let route = Route::Find {
        site: Site::Modrinth,
        into: Some(second.clone()),
        kind: ProjectType::Mod,
    };
    let _ = bench.app.update(Message::Go(route));
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    assert_eq!(bench.app.pages.modrinth().chosen().1, Some(second.clone()));
    bench.send(find(FindMessage::Targets(targets))).await;
    assert_eq!(bench.app.pages.modrinth().chosen().1, Some(second));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_way_back_from_a_project_leads_to_the_same_site() {
    let mut bench = Bench::new("{}");
    let route = Route::Find {
        site: Site::Modrinth,
        into: None,
        kind: ProjectType::Mod,
    };
    bench.go(route).await;
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    open(&mut bench, "1", None).await;
    bench.run(Message::Back).await;
    let command = bench.app.pages.modrinth().told();
    assert!(command.starts_with("rml curseforge search"), "{command}");
}

/// What the navigation shows for the section of both sites.
async fn entry(bench: &mut Bench) -> (&'static str, image::RgbaImage) {
    let picture = bench.picture(WIDE).await;
    let word = image::imageops::crop_imm(&picture, 48, 124, 140, 34).to_image();
    let site = bench.app.pages.site(&bench.app.route);
    (Section::Modrinth.name(site), word)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_navigation_names_the_site_it_opens() {
    let mut bench = Bench::new("{}");
    let search = Route::Section(Section::Modrinth);
    let library = Route::Section(Section::Library);
    let first = entry(&mut bench).await;
    assert_eq!(first.0, "Modrinth");
    bench.go(search.clone()).await;
    bench.send(find(FindMessage::Site(Site::CurseForge))).await;
    assert_eq!(entry(&mut bench).await.0, "CurseForge");
    bench.go(library.clone()).await;
    let other = entry(&mut bench).await;
    assert_eq!(other.0, "CurseForge");
    assert!(other.1 != first.1);

    // While a project is shown it is that of its site
    let project = Route::Project {
        site: Site::Modrinth,
        id: "sodium".into(),
        into: None,
        install: false,
        version: None,
    };
    bench.go(project.clone()).await;
    assert_eq!(entry(&mut bench).await.0, "Modrinth");
    bench.go(library.clone()).await;
    assert!(entry(&mut bench).await == other);
    bench.go(project).await;
    bench.go(search.clone()).await;
    let command = bench.app.pages.modrinth().told();
    assert!(command.starts_with("rml modrinth search"), "{command}");
    bench.go(library.clone()).await;
    assert!(entry(&mut bench).await == first);

    // Either name finds it
    for word in ["modrinth", "curseforge"] {
        bench.go(library.clone()).await;
        bench.run(Message::Palette).await;
        bench.run(Message::PaletteTyped(word.into())).await;
        bench.run(Message::PaletteChosen).await;
        assert_eq!(bench.app.route, search, "{word}");
    }
}

#[test]
fn a_missing_key_is_told_from_other_failures() {
    assert!(no_key(&crate::shared::text::clean(key::MISSING)));
    assert!(!no_key("CURSEFORGE_API_KEY: not a header"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mod_is_installed_with_what_the_browser_downloaded() {
    let mut bench = Bench::new("{}");
    let mods = write(&bench, "Survival").join("mods");
    open(&mut bench, "1", Some("101")).await;
    let needs = bench.app.pages.project().needs();
    assert_eq!(needs, [("Titanium".into(), "required".into(), false)]);
    let old = ProjectMessage::Install(Some("101".into()));
    project(&mut bench, old).await;
    let (waits, _) = bench.app.pages.project().waits_for();
    assert_eq!(waits, ["titanium-4.0.jar"]);
    assert!(!mods.exists());

    download(&bench, &on_site("/102/titanium-4.0.jar"));
    project(&mut bench, ProjectMessage::LookForFiles).await;
    assert_eq!(bench.app.pages.project().waits_for(), (vec![], true));
    project(&mut bench, ProjectMessage::Apply).await;
    assert_eq!(there(&mods), ["drawers-13.8.3.jar", "titanium-4.0.jar"]);
    assert_eq!(bench.app.toasts[0].toast.kind, Kind::Success);

    // It is known by its content, and there is a newer one
    let env = &bench.app.env;
    bench.app.pages.project().load_needs(env).await;
    assert!(bench.app.pages.project().needs()[0].2);
    let offer = bench.app.pages.project().offer();
    assert_eq!(offer, (Some("v101"), Some("104")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_description_keeps_its_paragraphs_and_brackets() {
    let mut bench = Bench::new("{}");
    open(&mut bench, "1", None).await;
    let about = bench.app.pages.project().description();
    assert_eq!(about.len(), 6, "{about:?}");
    let last = format!("{:?}", about[5]);
    assert!(last.contains("Give one with /drawers <player>."), "{last}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_gets_what_a_mod_needs() {
    let mut bench = Bench::new("{}");
    let dir = bench.dir.path().join("game");
    std::fs::create_dir_all(&dir).unwrap();
    let folder = Target {
        to: Destination::Folder(dir.clone()),
        dir: dir.clone(),
        ..target(&bench, "game")
    };
    open_for(&mut bench, "8", None, folder).await;
    project(&mut bench, ProjectMessage::Install(None)).await;
    let waits = bench.app.pages.project().waits_for();
    assert_eq!(waits, (vec!["closed-1.0.jar".into()], true));
    project(&mut bench, ProjectMessage::Apply).await;
    // Not the newest file, which is an alpha
    assert_eq!(there(&dir.join("mods")), ["core-1.0.jar"]);
    let text = words::installed_rest("Closed Addon", "game");
    assert_eq!(bench.app.toasts[0].toast.text, text);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_of_a_modpack_is_downloaded_once() {
    let mut bench = Bench::new("{}");
    write(&bench, "Survival");
    open(&mut bench, "11", None).await;
    let old = ProjectMessage::Install(Some("911".into()));
    project(&mut bench, old).await;
    project(&mut bench, ProjectMessage::Apply).await;
    bench.open("Fun", InstanceTab::Overview).await;
    let _ = SITE.seen();
    let pack = InstanceMessage::Pack;
    bench.on(pack(PackMessage::Ask(false))).await;
    bench.on(pack(PackMessage::Look)).await;
    let mut seen = SITE.seen();
    seen.retain(|path| path == "/912/Growing-2.1.zip");
    assert_eq!(seen.len(), 1);
    bench.on(pack(PackMessage::Apply)).await;
    let config = bench.dir.path().join("instances/Fun/config/a.txt");
    assert_eq!(std::fs::read_to_string(config).unwrap(), "2.1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pack_and_a_shader_go_into_their_folders() {
    let mut bench = Bench::new("{}");
    let dir = write(&bench, "Survival");
    open(&mut bench, "5", None).await;
    project(&mut bench, ProjectMessage::Install(None)).await;
    assert_eq!(bench.app.pages.project().waits_for(), (vec![], true));
    project(&mut bench, ProjectMessage::Apply).await;
    assert_eq!(there(&dir.join("resourcepacks")), ["faithful.zip"]);

    open(&mut bench, "6", None).await;
    project(&mut bench, ProjectMessage::Install(None)).await;
    let waits = bench.app.pages.project().waits_for();
    assert_eq!(waits, (vec!["soft.zip".into()], false));
    download(&bench, b"soft");
    project(&mut bench, ProjectMessage::LookForFiles).await;
    project(&mut bench, ProjectMessage::Apply).await;
    assert_eq!(there(&dir.join("shaderpacks")), ["soft.zip"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unfinished_modpack_is_marked_and_finished() {
    let mut bench = Bench::new("{}");
    write(&bench, "Survival");
    open(&mut bench, "9", None).await;
    project(&mut bench, ProjectMessage::Install(None)).await;
    project(&mut bench, ProjectMessage::Apply).await;
    let mods = bench.dir.path().join("instances/Fun/mods");
    assert_eq!(
        there(&mods),
        ["drawers-13.8.3.jar", "jei-19.21.jar.disabled"]
    );

    bench.page(LibraryMessage::Reload).await;
    let waits = |bench: &mut Bench| bench.app.pages.library().row("Fun").waits;
    assert_eq!(waits(&mut bench), 1);
    let warn = bench.app.tell_unfinished("instance Fun");
    bench.app.toasts.clear();
    bench.settle(warn).await;
    assert_eq!(bench.app.toasts[0].toast.kind, Kind::Warning);

    bench.open("Fun", InstanceTab::Overview).await;
    assert_eq!(bench.app.pages.instance().data().waits, 1);
    let pack = InstanceMessage::Pack;
    bench.on(pack(PackMessage::Finish)).await;
    bench.on(pack(PackMessage::Apply)).await;
    assert!(!mods.join("titanium-4.0.jar").exists());
    let instances = bench.app.env.instances()().unwrap();
    let bad = "CURSEFORGE_API_KEY: not a header";
    let said = repair_without_key(instances, "Fun", bad).await;
    assert_eq!(said, (Some(bad.into()), None));
    download(&bench, &on_site("/102/titanium-4.0.jar"));
    bench.on(pack(PackMessage::Finish)).await;
    bench.on(pack(PackMessage::Apply)).await;
    assert!(mods.join("titanium-4.0.jar").exists());
    assert_eq!(bench.app.pages.instance().data().waits, 0);
    bench.page(LibraryMessage::Reload).await;
    assert_eq!(waits(&mut bench), 0);
    let warn = bench.app.tell_unfinished("instance Fun");
    bench.app.toasts.clear();
    bench.settle(warn).await;
    assert!(bench.app.toasts.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_modpack_for_a_browser_is_taken_from_the_downloads() {
    let mut bench = Bench::new("{}");
    write(&bench, "Survival");
    open(&mut bench, "10", None).await;
    project(&mut bench, ProjectMessage::Install(None)).await;
    let waits = bench.app.pages.project().waits_for();
    assert_eq!(waits, (vec!["Closed-1.0.zip".into()], false));
    download(&bench, &on_site("/910/Closed-1.0.zip"));
    project(&mut bench, ProjectMessage::LookForFiles).await;
    project(&mut bench, ProjectMessage::Apply).await;
    assert!(bench.dir.path().join("instances/Fun/rml.json").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_archive_is_told_by_its_content() {
    LazyLock::force(&SITE);
    let mut bench = Bench::new("{}");
    let source = bench.dir.path().join("Some pack.zip");
    let files = [(1, 101), (2, 102), (3, 103)];
    std::fs::write(&source, pack("1.0", LOADER, &files)).unwrap();
    bench.go(Route::InstanceImport).await;
    let path = ImportMessage::Path(source.display().to_string());
    import(&mut bench, path).await;
    import(&mut bench, ImportMessage::Read).await;
    assert_eq!(bench.app.pages.import().0, "Fun");
    assert_eq!(bench.app.pages.import_waits(), ["titanium-4.0.jar"]);
    import(&mut bench, ImportMessage::Name("Mine".into())).await;
    download(&bench, &on_site("/102/titanium-4.0.jar"));
    let other = ImportMessage::Path("another.zip".into());
    import(&mut bench, other).await;
    import(&mut bench, ImportMessage::Look).await;
    assert!(bench.app.pages.import_waits().is_empty());
    assert_eq!(bench.app.pages.import().0, "Mine");
    import(&mut bench, ImportMessage::Trust(true)).await;
    import(&mut bench, ImportMessage::Import).await;
    let mods = bench.dir.path().join("instances/Mine/mods");
    assert!(mods.join("titanium-4.0.jar").exists());

    // The other launcher has archives with the same ending
    let source = prism(bench.dir.path());
    let path = ImportMessage::Path(source.display().to_string());
    import(&mut bench, path).await;
    import(&mut bench, ImportMessage::Read).await;
    assert_eq!(bench.app.pages.import().0, "SkyFarm");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_modpack_is_shown_on_the_import_page() {
    LazyLock::force(&SITE);
    let mut bench = Bench::new("{}");
    write(&bench, "Survival");
    bench.open("Survival", InstanceTab::Mods).await;
    let source = bench.dir.path().join("Some pack.zip");
    std::fs::write(&source, pack("1.0", LOADER, &[(1, 101), (2, 102)])).unwrap();
    let path = source.display().to_string();
    bench.run(Message::Dropped(path.clone())).await;
    assert_eq!(bench.app.route, Route::ImportFile(path));
    assert_eq!(bench.app.pages.import().0, "Fun");
    assert_eq!(bench.app.pages.import_waits(), ["titanium-4.0.jar"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_are_asked_from_both_sites() {
    LazyLock::force(&SITE);
    let mut bench = Bench::new("{}");
    let mods = write(&bench, "Survival").join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(
        mods.join("drawers-13.8.3.jar"),
        on_site("/101/drawers-13.8.3.jar"),
    )
    .unwrap();
    bench.open("Survival", InstanceTab::Mods).await;
    let on = InstanceMessage::Content;
    let check = ContentMessage::Check(ContentKind::Mods, Vec::new());
    bench.on(on(check)).await;
    let plan = bench.app.pages.instance().upgrade().expect("a plan");
    assert!(plan.asked_curseforge, "{plan:?}");
    assert_eq!(plan.upgrades[0].source.to_string(), "CurseForge");
    bench.on(on(ContentMessage::Apply)).await;
    assert!(there(&mods).contains(&"drawers-13.9.0.jar".to_string()));
}

async fn shoot(bench: &mut Bench, name: &str) {
    for size in [WIDE, SMALL] {
        super::save(&bench.picture(size).await, name);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pictures_with_curseforge() {
    LazyLock::force(&SITE);
    for mode in [Mode::Dark, Mode::Light] {
        let mut bench = Bench::new(&format!(r#"{{ "mode": "{}" }}"#, mode.id()));
        let name = |what: &str| format!("{}/curseforge-{what}", mode.id());
        write(&bench, "Survival");
        bench.go(Route::Section(Section::Modrinth)).await;
        bench.send(find(FindMessage::Site(Site::CurseForge))).await;
        let env = &bench.app.env;
        // The versions of the game are those of Modrinth
        let targets = vec![target(&bench, "Survival")];
        bench.app.pages.modrinth().show(targets, Vec::new(), env);
        bench.app.pages.modrinth().fail(key::MISSING, env);
        shoot(&mut bench, &name("no-key")).await;
        let env = &bench.app.env;
        let failure = "CurseForge answered 503 Service Unavailable";
        bench.app.pages.modrinth().fail(failure, env);
        shoot(&mut bench, &name("failed")).await;
        let projects = key::client().unwrap().projects(&[1, 2, 3]).await.unwrap();
        let env = &bench.app.env;
        bench.app.pages.modrinth().show_curseforge(projects, env);
        shoot(&mut bench, &name("search")).await;
        bench.go(Route::Section(Section::Appearance)).await;
        for width in [1280.0, 960.0] {
            let picture = bench.picture(Size::new(width, 2400.0)).await;
            super::save(&picture, &name("appearance"));
        }
        bench.run(Message::Palette).await;
        shoot(&mut bench, &name("palette")).await;
        bench.run(Message::PaletteClosed).await;
        bench.go(Route::Section(Section::Modrinth)).await;
        bench
            .send(find(FindMessage::DropGame("1.21.1".into())))
            .await;
        bench.send(find(FindMessage::ByName)).await;
        shoot(&mut bench, &name("by-name")).await;

        open(&mut bench, "1", None).await;
        shoot(&mut bench, &name("project")).await;
        project(&mut bench, ProjectMessage::Tab(ProjectTab::Versions)).await;
        shoot(&mut bench, &name("files")).await;
        let old = ProjectMessage::Install(Some("101".into()));
        project(&mut bench, old).await;
        shoot(&mut bench, &name("plan")).await;
        project(&mut bench, ProjectMessage::LookForFiles).await;
        shoot(&mut bench, &name("plan-looked")).await;
        download(&bench, &on_site("/102/titanium-4.0.jar"));
        project(&mut bench, ProjectMessage::LookForFiles).await;
        shoot(&mut bench, &name("plan-found")).await;
        std::fs::remove_dir_all(bench.app.env.downloads()).unwrap();

        open(&mut bench, "6", None).await;
        project(&mut bench, ProjectMessage::Install(None)).await;
        shoot(&mut bench, &name("closed-shader")).await;
        open(&mut bench, "10", None).await;
        project(&mut bench, ProjectMessage::Install(None)).await;
        shoot(&mut bench, &name("closed-pack")).await;
        open(&mut bench, "9", None).await;
        project(&mut bench, ProjectMessage::Install(None)).await;
        project(&mut bench, ProjectMessage::Apply).await;
        bench.app.toasts.clear();
        bench.go(Route::Section(Section::Library)).await;
        bench.page(LibraryMessage::Reload).await;
        shoot(&mut bench, &name("library")).await;
        let row = bench.app.pages.library().row("Fun");
        let menu = LibraryMessage::Menu(row.clone(), Place::End);
        bench.page(menu).await;
        shoot(&mut bench, &name("library-menu")).await;
        bench.page(LibraryMessage::CloseMenu).await;
        bench.page(LibraryMessage::Details(row)).await;
        shoot(&mut bench, &name("library-details")).await;
        bench.go(Route::Section(Section::Library)).await;
        bench.page(LibraryMessage::View(LibraryView::List)).await;
        shoot(&mut bench, &name("library-list")).await;
        let warn = bench.app.tell_unfinished("instance Fun");
        bench.settle(warn).await;
        bench.open("Fun", InstanceTab::Overview).await;
        shoot(&mut bench, &name("unfinished")).await;
        bench.app.toasts.clear();
        bench.on(InstanceMessage::Pack(PackMessage::Finish)).await;
        shoot(&mut bench, &name("finish")).await;
        download(&bench, &on_site("/102/titanium-4.0.jar"));
        bench.on(InstanceMessage::Pack(PackMessage::Look)).await;
        shoot(&mut bench, &name("finish-found")).await;

        let mods = write(&bench, "Survival").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(
            mods.join("drawers-13.8.3.jar"),
            on_site("/101/drawers-13.8.3.jar"),
        )
        .unwrap();
        bench.open("Survival", InstanceTab::Mods).await;
        let check = ContentMessage::Check(ContentKind::Mods, Vec::new());
        bench.on(InstanceMessage::Content(check)).await;
        shoot(&mut bench, &name("updates")).await;

        bench.go(Route::Section(Section::Commands)).await;
        let command = CommandsMessage::Choose("curseforge install".into());
        bench.send(pages::Message::Commands(command)).await;
        shoot(&mut bench, &name("command")).await;

        let source = bench.dir.path().join("Factory.zip");
        let files = [(1, 101), (2, 102), (3, 103)];
        std::fs::remove_dir_all(bench.app.env.downloads()).unwrap();
        std::fs::write(&source, pack("1.0", LOADER, &files)).unwrap();
        bench.go(Route::InstanceImport).await;
        shoot(&mut bench, &name("import-empty")).await;
        let path = ImportMessage::Path(source.display().to_string());
        import(&mut bench, path).await;
        import(&mut bench, ImportMessage::Read).await;
        for size in [Size::new(1280.0, 1400.0), Size::new(960.0, 1400.0)] {
            super::save(&bench.picture(size).await, &name("import"));
        }
    }
}
