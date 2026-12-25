use serde_json::{Value, json};

use crate::gui::prefs::{Change, Density, LibraryView, Mode, NavPosition, Prefs, Store};
use crate::gui::route::Section;

fn store(dir: &tempfile::TempDir) -> (std::path::PathBuf, Store) {
    let path = dir.path().join("rml").join("gui.json");
    (path.clone(), Store::at(path))
}

#[test]
fn what_is_saved_is_read_again_and_the_rest_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (path, store) = store(&dir);
    assert_eq!(store.load(), (Prefs::default(), None));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        r#"{"effect": "stars", "mode": 7, "navHidden": ["skins", "settings", "x"]}"#,
    )
    .unwrap();
    let (mut prefs, problem) = store.load();
    assert_eq!((prefs.mode, problem), (Mode::Dark, None));
    assert_eq!(prefs.nav_hidden, [Section::Skins]);
    assert!(!prefs.sections().any(|s| s == Section::Skins));
    for change in [
        Change::Theme("Ember".into()),
        Change::Mode(Mode::Light),
        Change::Mode(Mode::System),
        Change::Density(Density::Compact),
        Change::Radius(4.0),
        Change::Scale(1.1),
        Change::NavPosition(NavPosition::Top),
        Change::NavOrder(vec![Section::Logs]),
        Change::NavHidden(vec![Section::Home, Section::Settings]),
        Change::LibraryView(LibraryView::List),
    ] {
        store.put(&change);
        prefs.apply(change);
    }
    store.write().unwrap();
    assert_eq!(store.load(), (prefs.clone(), None));
    assert_eq!(prefs.nav_order[..2], [Section::Logs, Section::Home]);
    assert_eq!(prefs.nav_order.len(), Section::ALL.len());
    let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["effect"], "stars");
    assert_eq!(file["scale"], json!(1.1));
}

#[test]
fn a_broken_file_is_reported_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (path, store) = store(&dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    for text in ["{\"mode\": ", "[1]"] {
        std::fs::write(&path, text).unwrap();
        let (prefs, problem) = store.load();
        assert_eq!(prefs, Prefs::default());
        assert!(problem.unwrap().contains("gui.json"));
        store.put(&Change::Mode(Mode::Light));
        assert!(store.write().is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}
