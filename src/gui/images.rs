//! Pictures: read and decoded in the background, then kept for drawing.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use iced::Task;
use iced::widget::image::Handle;

use crate::shared::images::{Raw, Source, decode};

/// Pictures kept at once.
const KEPT: usize = 512;
/// The longest side kept, in pixels.
const SIDE: u32 = 256;
/// Up to this side a picture is pixel art.
const PIXELS: u32 = 64;

#[derive(Clone, Debug)]
pub struct Picture {
    pub handle: Handle,
    /// Its pixels stay squares when it is enlarged.
    pub pixels: bool,
}

impl Picture {
    fn new(picture: image::DynamicImage) -> Self {
        let side = picture.width().max(picture.height());
        let picture = if side > SIDE {
            picture.thumbnail(SIDE, SIDE)
        } else {
            picture
        };
        let picture = picture.into_rgba8();
        Self {
            pixels: side <= PIXELS,
            handle: Handle::from_rgba(picture.width(), picture.height(), picture.into_raw()),
        }
    }
}

/// The block pictures in the program: `grass`, `chest`, `sword`, `server`, `unknown`.
pub fn block(name: &str) -> &'static Picture {
    static BLOCKS: OnceLock<HashMap<&str, Picture>> = OnceLock::new();
    let blocks = BLOCKS.get_or_init(|| {
        let read = |(file, bytes): &(&'static str, &[u8])| {
            let name = file.trim_end_matches(".png");
            Some((name, Picture::new(decode(bytes)?)))
        };
        crate::icons::DEFAULTS.iter().filter_map(read).collect()
    });
    blocks.get(name).unwrap_or_else(|| &blocks["unknown"])
}

#[derive(Default)]
pub struct Images {
    /// `None` while it is loaded, and if it cannot be shown.
    pictures: HashMap<Source, Option<Picture>>,
    raw: Arc<Raw>,
}

/// A picture that was asked for.
pub type Loaded = (Source, Option<Picture>);

impl Images {
    pub fn get(&self, source: &Source) -> Option<&Picture> {
        self.pictures.get(source)?.as_ref()
    }

    /// Loads it, unless that was done before.
    pub fn load(&mut self, source: Source) -> Task<Loaded> {
        if self.pictures.contains_key(&source) {
            return Task::none();
        }
        if self.pictures.len() >= KEPT {
            self.pictures.clear();
        }
        self.pictures.insert(source.clone(), None);
        let raw = Arc::clone(&self.raw);
        Task::future(async move {
            let picture = raw.load(source.clone(), false, |p| Some(Picture::new(p)));
            let picture = picture.await;
            (source, picture)
        })
    }

    pub fn accept(&mut self, (source, picture): Loaded) {
        self.pictures.insert(source, picture);
    }

    /// Reads the files again when they are next asked for: they may have changed.
    pub fn forget_files(&mut self) {
        let is_file = |s: &Source| matches!(s, Source::File(_) | Source::Screenshot(_));
        self.pictures.retain(|source, _| !is_file(source));
    }
}
