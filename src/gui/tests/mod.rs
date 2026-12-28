//! The whole interface without a window: messages go in, pictures come out.

mod catalog;
mod curseforge;
#[cfg(feature = "discord")]
mod discord;
mod drops;
mod flow;
mod forge;
mod forms;
mod gallery;
mod hosting;
mod instance;
mod polish;
mod prefs;
mod rest;
mod shots;
mod theme;

use iced::advanced::graphics::text::font_system;
use iced::advanced::mouse::Cursor;
use iced::advanced::renderer::{Headless, Style};
use iced::futures::StreamExt;
use iced::{Size, Task};
use iced_runtime::user_interface::{Cache, UserInterface};
use rmlib::extra::instances::Instances;

use super::app::{App, Message, Services};
use super::prefs::Store;
use super::route::Section;
use super::theme::files::Themes;
use super::theme::{Ui, fonts};
use super::widgets::Element;
use super::{pages, shell};

/// The application over a directory of its own.
pub struct Bench {
    pub app: App,
    pub dir: tempfile::TempDir,
}

impl Bench {
    /// Nothing is loaded yet: what the application wants to do first is dropped.
    pub fn new(prefs: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gui.json");
        std::fs::write(&file, prefs).unwrap();
        let services = Services {
            store: Store::at(file),
            themes: Themes::bundled(),
            dir: dir.path().join("config"),
            instances: Some(Instances::at(dir.path().join("instances"))),
        };
        let (app, _) = App::new(services, Section::Library);
        Self { app, dir }
    }

    /// Does this, and whatever follows from it, until nothing is left to do.
    pub async fn run(&mut self, message: Message) {
        let task = self.app.update(message);
        self.settle(task).await;
    }

    pub async fn settle(&mut self, task: Task<Message>) {
        let mut streams = iced::futures::stream::SelectAll::new();
        streams.extend(iced_runtime::task::into_stream(task));
        while let Some(action) = streams.next().await {
            if let iced_runtime::Action::Output(message) = action {
                let task = self.app.update(message);
                streams.extend(iced_runtime::task::into_stream(task));
            }
        }
    }

    /// Sends a message of a page.
    pub async fn page(&mut self, message: pages::testing::LibraryMessage) {
        self.run(Message::Page(pages::Message::Library(message)))
            .await;
    }

    /// The window as it looks, in RGBA.
    pub async fn picture(&mut self, size: Size) -> image::RgbaImage {
        let _ = self.app.update(Message::Resized(size));
        picture(&self.app.env.ui, shell::view(&self.app), size).await
    }
}

/// Draws an element in software, without a window.
pub async fn picture<M>(ui: &Ui, content: Element<'_, M>, size: Size) -> image::RgbaImage {
    load_fonts();
    let font = ui.fonts.normal;
    let renderer = <iced::Renderer as Headless>::new(font, 16.into(), Some("tiny-skia"));
    let mut renderer = renderer.await.expect("a software renderer");
    let mut interface = UserInterface::build(content, size, Cache::new(), &mut renderer);
    // As the window does before it draws: it lays out what lies over the rest
    let redraw = iced::window::Event::RedrawRequested(std::time::Instant::now());
    let _ = interface.update(
        &[iced::Event::Window(redraw)],
        Cursor::Unavailable,
        &mut renderer,
        &mut iced::advanced::clipboard::Null,
        &mut Vec::new(),
    );
    let style = Style {
        text_color: ui.c.text,
    };
    interface.draw(&mut renderer, &ui.base, &style, Cursor::Unavailable);
    let physical = Size::new(size.width as u32, size.height as u32);
    let pixels = renderer.screenshot(physical, 1.0, ui.c.bg);
    image::RgbaImage::from_raw(physical.width, physical.height, pixels).unwrap()
}

/// Writes it to `RML_GUI_SHOTS`, if that is set.
pub fn save(picture: &image::RgbaImage, name: &str) {
    if let Some(dir) = std::env::var_os("RML_GUI_SHOTS") {
        let (width, height) = picture.dimensions();
        let file = std::path::Path::new(&dir).join(format!("{name}@{width}x{height}.png"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        picture.save(file).unwrap();
    }
}

pub fn load_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut system = font_system().write().unwrap();
        for font in fonts::FILES {
            system.load_font(std::borrow::Cow::Borrowed(*font));
        }
    });
}
