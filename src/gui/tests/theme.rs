use serde_json::Value;

use crate::gui::theme::derive::{Rgb, Theme, Tokens, Tone, unreadable};
use crate::gui::theme::files::Themes;

#[test]
fn every_bundled_theme_is_readable_in_both_modes() {
    let themes = Themes::bundled();
    assert_eq!(themes.all().len(), 4);
    for theme in themes.all() {
        for dark in [true, false] {
            let bad = unreadable(&theme.tokens(dark));
            assert!(bad.is_empty(), "{} dark={dark}: {bad:?}", theme.name);
        }
    }
}

/// The colours `js/themes.js` of the design makes from the same files.
#[test]
fn colours_are_those_of_the_design() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("tokens.json")).unwrap();
    for case in cases {
        let theme = Theme::parse(&case["theme"], "file").unwrap();
        for (mode, dark) in [("dark", true), ("light", false)] {
            let read = |name: &str| {
                let text = case[mode][name].as_str();
                Rgb::parse(text.unwrap_or_else(|| panic!("{name}"))).unwrap()
            };
            let tone = |name: &str| Tone {
                mark: read(&format!("--{name}")),
                text: read(&format!("--{name}-text")),
                soft: read(&format!("--{name}-soft")),
            };
            macro_rules! expected {
                ($($field:ident)+) => { Tokens {
                    $($field: read(&format!("--{}", stringify!($field).replace('_', "-"))),)+
                    info: tone("info"),
                    warning: tone("warning"),
                    error: tone("error"),
                    success: tone("success"),
                    special: tone("special"),
                } };
            }
            let expected = expected!(bg sunken surface raised hover overlay text text_muted
                text_quiet title brand hint line line_strong accent on_accent accent_hover
                accent_edge accent_text accent_soft tab control on_control select select_soft
                focus danger on_danger danger_hover danger_edge);
            assert_eq!(theme.tokens(dark), expected, "{} {mode}", theme.name);
        }
    }
}

#[test]
fn any_file_gives_a_readable_interface() {
    let gui = serde_json::json!({"background": "#808080", "text": "#7f7f7f", "primary": "#888888"});
    for value in [
        serde_json::json!({"color": "#808080"}),
        serde_json::json!({"color": "#0000ff", "gui": gui}),
        serde_json::json!({"roles": {"accent": "#ffff00", "warn": "#101010"}, "gui": gui}),
    ] {
        let theme = Theme::parse(&value, "file").unwrap();
        for dark in [true, false] {
            let bad = unreadable(&theme.tokens(dark));
            assert!(bad.is_empty(), "{value} dark={dark}: {bad:?}");
        }
    }
    for value in ["[]", "{}", r#"{"roles": {"accent": "blue"}}"#, "3"] {
        let value = serde_json::from_str(value).unwrap();
        assert!(Theme::parse(&value, "file").is_none(), "{value}");
    }
}

#[test]
fn files_of_the_user_add_and_replace() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    write("mine.json", r##"{"color": "#ff0000"}"##);
    write("ember.json", r##"{"name": "EMBER", "color": "#00ff00"}"##);
    write("broken.json", "{");
    let themes = Themes::load(dir.path());
    let names: Vec<&str> = themes.all().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["RML", "Meadow", "Amethyst", "EMBER", "mine"]);
    assert_eq!(themes.problems.len(), 1);
    assert_eq!(themes.named("no such").name, "RML");
}
