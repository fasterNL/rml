//! The graphical interface, `rml gui`. How it is built and how a page is added:
//! `AGENTS.md` in this directory.

mod app;
mod effect;
mod games;
mod icons;
mod images;
mod pages;
mod prefs;
mod route;
mod shell;
mod strings;
mod tasks;
#[cfg(test)]
mod tests;
mod theme;
mod widgets;

use clap::Args;
use iced::window;

use app::{App, Services};
use route::Section;

#[derive(Args, Debug, Clone, Default)]
pub struct GuiArgs {
    #[arg(value_enum, help = "Page to open")]
    pub page: Option<Section>,
}

/// Opens the window and returns when it is closed.
pub fn run(args: &GuiArgs) -> crate::shared::Outcome<()> {
    // The library below would panic
    #[cfg(target_os = "linux")]
    if ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"]
        .iter()
        .all(|name| std::env::var_os(name).is_none_or(|value| value.is_empty()))
    {
        return Err(strings::NO_DISPLAY.into());
    }
    let start = args.page.unwrap_or(Section::Library);
    let boot = move || App::new(Services::of_user(), start);
    let mut window = iced::application(boot, App::update, shell::view)
        .title(App::title)
        .theme(App::theme)
        .style(App::style)
        .scale_factor(App::scale)
        .subscription(App::subscription)
        .default_font(theme::fonts::Fonts::of(prefs::Font::Inter).normal)
        .window(window::Settings {
            size: app::SIZE,
            min_size: Some(iced::Size::new(720.0, 480.0)),
            icon: window::icon::from_rgba(icon(), 32, 32).ok(),
            exit_on_close_request: false,
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: "rml".into(),
                ..Default::default()
            },
            ..window::Settings::default()
        });
    for font in theme::fonts::FILES {
        window = window.font(*font);
    }
    window.run().map_err(|e| strings::no_window(&e.to_string()))
}

/// The grass block, 32 by 32.
fn icon() -> Vec<u8> {
    let grass = crate::icons::DEFAULTS.iter().find(|i| i.0 == "grass.png");
    let picture = grass.and_then(|(_, bytes)| crate::shared::images::decode(bytes));
    picture.map_or_else(Vec::new, |picture| {
        let filter = image::imageops::FilterType::Nearest;
        picture.resize_exact(32, 32, filter).into_rgba8().into_raw()
    })
}
