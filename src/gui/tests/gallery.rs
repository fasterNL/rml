//! All components on one picture: `components.html` of the mockups.

use iced::widget::{column, container, row};
use iced::{Fill, Size};

use super::{Bench, picture, save};
use crate::gui::icons::Icon;
use crate::gui::theme::Ui;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, play_button, text_button};
use crate::gui::widgets::data::badge;
use crate::gui::widgets::feedback::{Kind, banner, progress, state};
use crate::gui::widgets::input::{Segment, field, key, labelled, segments, select, switch, tabs};

fn gallery(ui: &Ui) -> Element<'_, ()> {
    let buttons = row![
        text_button(ui, "Primary").primary().on_press(()),
        text_button(ui, "Normal").icon(Icon::Import).on_press(()),
        text_button(ui, "Ghost").ghost().on_press(()),
        text_button(ui, "Danger").danger().on_press(()),
        text_button(ui, "Disabled"),
        text_button(ui, "Small").small().on_press(()),
        icon_button(ui, Icon::Refresh, "Reload", false, ()),
        play_button(ui, false, "Play", ()),
        play_button(ui, true, "Stop", ()),
    ];
    let fields = row![
        container(labelled(
            ui,
            "Name",
            field(ui, "a", "Vanilla 26.2", "Моя сборка", false, |_| ()),
            Some("Letters, digits, spaces"),
            None
        ))
        .width(260),
        container(labelled(
            ui,
            "Memory",
            field(ui, "b", "4G", "lots", true, |_| ()),
            None,
            Some("A number with M or G, such as 4G")
        ))
        .width(260),
        select(ui, vec!["Cozy", "Compact"], Some("Cozy"), |_| ()),
    ];
    let words = [(0, Segment::Word("Dark")), (1, Segment::Word("Light"))];
    let choices = row![
        segments(ui, words, 0, |_| ()),
        switch(ui, "Closed", false, |_| ()),
        switch(ui, "Open", true, |_| ()),
        key(ui, "Ctrl K"),
    ];
    let pages = [
        (0, "Overview", None),
        (1, "Mods", Some(12)),
        (2, "Settings", None),
    ];
    let c = &ui.c;
    let badges = row![
        badge(ui, None, None, "release"),
        badge(ui, Some(c.info), Some(Icon::Info), "New"),
        badge(ui, Some(c.success), Some(Icon::Success), "Installed"),
        badge(ui, Some(c.warning), Some(Icon::Warning), "Old"),
        badge(ui, Some(c.error), Some(Icon::Error), "Broken"),
        badge(ui, Some(c.special), None, "Snapshot"),
        state(ui, c.success.mark, "Running"),
    ];
    let note = |kind| {
        banner(
            ui,
            kind,
            "A title",
            "What it is about, in a sentence.",
            None,
        )
    };
    let content = column![
        buttons.spacing(8).align_y(iced::Center),
        fields.spacing(16),
        choices.spacing(16).align_y(iced::Center),
        tabs(ui, pages, 1, |_| ()),
        badges.spacing(8).align_y(iced::Center),
        progress(ui, Some(0.4), 8.0),
        progress(ui, None, 8.0),
        note(Kind::Info),
        note(Kind::Success),
        note(Kind::Warning),
        note(Kind::Error),
    ];
    let surface = c.surface;
    container(content.spacing(20))
        .padding(24)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::background(surface))
        .into()
}

#[tokio::test(flavor = "multi_thread")]
async fn components() {
    for mode in ["dark", "light"] {
        let bench = Bench::new(&format!(r#"{{ "mode": "{mode}" }}"#));
        let ui = &bench.app.env.ui;
        let drawn = picture(ui, gallery(ui), Size::new(1000.0, 800.0)).await;
        save(&drawn, &format!("{mode}/components"));
    }
}
