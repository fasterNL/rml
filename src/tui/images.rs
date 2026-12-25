//! Icons, screenshots and skins in the terminal.
//!
//! What the terminal can do is what it answers ([`probe`](super::probe)), and only
//! without an answer what its environment says. Pictures come from strangers, so their
//! size is limited before and after decoding, and everything happens on
//! background tasks. A picture that cannot be shown is simply not there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use image::{DynamicImage, GenericImageView, imageops};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::Protocol;
use ratatui_image::{FontSize, Image, Resize};
use tokio::sync::mpsc::UnboundedSender;

use super::probe::Answers;
use crate::shared::images::Raw;
pub use crate::shared::images::Source;
#[cfg(test)]
pub use crate::shared::images::{MAX_SIDE, base64, decode, player};

/// Prepared pictures that are kept.
const KEPT: usize = 160;

type Key = (Source, u16, u16);

enum Slot {
    Loading,
    Ready(Protocol),
    Failed,
}

/// Works out pictures and remembers them; the drawing only looks here.
pub struct Images {
    picker: Option<Picker>,
    /// Switched off on the Settings screen.
    hidden: bool,
    offline: bool,
    slots: HashMap<Key, (u64, Slot)>,
    clock: u64,
    /// What the last frame would have shown, and where it did.
    wanted: RefCell<Vec<Key>>,
    drawn: RefCell<Vec<(Rect, Key)>>,
    raw: Arc<Raw>,
    sender: Option<UnboundedSender<Prepared>>,
}

/// A picture that is done, or not to be had.
pub struct Prepared {
    key: Key,
    picture: Option<Protocol>,
}

impl Images {
    /// Never any pictures.
    pub fn none() -> Self {
        Self {
            picker: None,
            hidden: false,
            offline: true,
            slots: HashMap::new(),
            clock: 0,
            wanted: RefCell::default(),
            drawn: RefCell::default(),
            raw: Arc::default(),
            sender: None,
        }
    }

    pub fn new(picker: Option<Picker>, offline: bool, sender: UnboundedSender<Prepared>) -> Self {
        Self {
            picker,
            offline,
            sender: Some(sender),
            ..Self::none()
        }
    }

    /// Follows the settings; what failed without the network is tried again.
    pub fn switch(&mut self, shown: bool, offline: bool) {
        self.hidden = !shown;
        if self.offline != offline {
            self.offline = offline;
            self.slots
                .retain(|_, (_, slot)| !matches!(slot, Slot::Failed));
        }
    }

    /// Whether a picture stays on screen when text is written over it.
    pub fn sticky(&self) -> bool {
        self.picker.as_ref().is_some_and(|p| {
            matches!(
                p.protocol_type(),
                ProtocolType::Sixel | ProtocolType::Iterm2
            )
        })
    }

    /// Whether a picture of a few characters can be made out.
    pub fn crisp(&self) -> bool {
        !self.hidden
            && self
                .picker
                .as_ref()
                .is_some_and(|p| p.protocol_type() == ProtocolType::Kitty)
    }

    /// Draws the picture if it is ready, else asks for it. Whether it was drawn.
    pub fn draw(&self, frame: &mut Frame, area: Rect, source: &Source) -> bool {
        if self.picker.is_none() || self.hidden || area.is_empty() {
            return false;
        }
        let key = (source.clone(), area.width, area.height);
        self.wanted.borrow_mut().push(key.clone());
        let Some((_, Slot::Ready(picture))) = self.slots.get(&key) else {
            return false;
        };
        let size = picture.size();
        if size.width > area.width || size.height > area.height {
            return false;
        }
        // In the middle, and never over the edge
        let at = Rect {
            x: area.x + (area.width - size.width) / 2,
            y: area.y + (area.height - size.height) / 2,
            width: size.width,
            height: size.height,
        };
        frame.render_widget(Image::new(picture), at);
        self.drawn.borrow_mut().push((at, key));
        true
    }

    /// Whether the picture was tried and cannot be shown.
    pub fn failed(&self, source: &Source, area: Rect) -> bool {
        let key = (source.clone(), area.width, area.height);
        self.picker.is_none()
            || self.hidden
            || matches!(self.slots.get(&key), Some((_, Slot::Failed)))
    }

    /// To be called before a frame; what the frame before it showed.
    pub fn begin(&self) -> Vec<(Rect, Key)> {
        self.wanted.borrow_mut().clear();
        self.drawn.take()
    }

    /// After a frame: whether pictures of the last one may still be on screen.
    pub fn leftovers(&self, before: &[(Rect, Key)]) -> bool {
        self.sticky() && !before.is_empty() && *self.drawn.borrow() != before
    }

    /// Starts to prepare what the last frame lacked.
    pub fn request(&mut self) {
        let (Some(picker), Some(sender)) = (&self.picker, &self.sender) else {
            return;
        };
        self.clock += 1;
        for key in self.wanted.take() {
            if let Some((used, _)) = self.slots.get_mut(&key) {
                *used = self.clock;
                continue;
            }
            let (picker, sender) = (picker.clone(), sender.clone());
            let (raw, offline) = (Arc::clone(&self.raw), self.offline);
            self.slots.insert(key.clone(), (self.clock, Slot::Loading));
            tokio::spawn(async move {
                let picture = prepare(&raw, picker, &key, offline).await;
                let _ = sender.send(Prepared { key, picture });
            });
        }
        while self.slots.len() > KEPT {
            let old = self.slots.iter().min_by_key(|(_, slot)| slot.0);
            let Some((key, used)) = old.map(|(key, slot)| (key.clone(), slot.0)) else {
                break;
            };
            if used == self.clock {
                break;
            }
            self.slots.remove(&key);
        }
    }

    pub fn accept(&mut self, done: Prepared) {
        if let Some((_, slot)) = self.slots.get_mut(&done.key) {
            *slot = done.picture.map_or(Slot::Failed, Slot::Ready);
        }
    }

    /// Takes the pictures off the terminal, before another program gets it or
    /// after it was cleared. They are prepared again when they are next needed.
    pub fn reset(&mut self) {
        if let Some(picker) = &self.picker
            && picker.protocol_type() == ProtocolType::Kitty
        {
            use std::io::Write;
            let mut out = std::io::stdout();
            let _ = out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\");
            let _ = out.flush();
        }
        self.slots.clear();
        self.drawn.take();
    }

    /// Whether everything asked for so far has been worked out.
    #[cfg(test)]
    pub fn settled(&self) -> bool {
        !self.slots.values().any(|s| matches!(s.1, Slot::Loading))
    }
}

/// How pictures can be shown. What the user or the terminal says goes first.
pub fn protocol(answers: Option<&Answers>, get: impl Fn(&str) -> Option<String>) -> ProtocolType {
    let forced = match get("RML_TUI_GRAPHICS").as_deref() {
        Some("kitty") => Some(ProtocolType::Kitty),
        Some("sixel") => Some(ProtocolType::Sixel),
        Some("iterm2") => Some(ProtocolType::Iterm2),
        Some("blocks") => Some(ProtocolType::Halfblocks),
        _ => None,
    };
    forced
        .or_else(|| answers.map(answered))
        .unwrap_or_else(|| guessed(get))
}

/// Kitty's protocol is used with placeholders, which WezTerm and Konsole lack.
fn answered(answers: &Answers) -> ProtocolType {
    let named = |names: &[&str]| names.iter().any(|name| answers.name.starts_with(name));
    if named(&["kitty", "ghostty"]) {
        ProtocolType::Kitty
    } else if named(&["wezterm", "iterm2"]) {
        ProtocolType::Iterm2
    } else if answers.sixel {
        ProtocolType::Sixel
    } else {
        ProtocolType::Halfblocks
    }
}

fn guessed(get: impl Fn(&str) -> Option<String>) -> ProtocolType {
    let is = |name: &str, value: &str| get(name).is_some_and(|v| v == value);
    let set = |name: &str| get(name).is_some_and(|v| !v.is_empty());
    let term = get("TERM").unwrap_or_default();
    // What is inside a multiplexer does not reach the terminal around it
    if set("TMUX") || set("ZELLIJ") || set("STY") || term.starts_with("tmux") {
        return ProtocolType::Halfblocks;
    }
    if term == "xterm-kitty" || term == "xterm-ghostty" || is("TERM_PROGRAM", "ghostty") {
        ProtocolType::Kitty
    } else if is("TERM_PROGRAM", "WezTerm") || is("TERM_PROGRAM", "iTerm.app") {
        ProtocolType::Iterm2
    } else if term.starts_with("foot") || term.starts_with("mlterm") || set("KONSOLE_VERSION") {
        ProtocolType::Sixel
    } else if set("KITTY_WINDOW_ID") {
        ProtocolType::Kitty
    } else {
        ProtocolType::Halfblocks
    }
}

/// A picker for this terminal: half characters if the size of one is unknown.
pub fn picker(kind: ProtocolType, answers: Option<&Answers>) -> Picker {
    // It comes from the kernel, where most terminals put it
    let font = ratatui::crossterm::terminal::window_size()
        .ok()
        .filter(|s| s.columns > 0 && s.rows > 0 && s.width > 0 && s.height > 0)
        .map(|s| (s.width / s.columns, s.height / s.rows))
        .or_else(|| answers.and_then(|a| a.cell))
        .filter(|(w, h)| (4..=100).contains(w) && (6..=200).contains(h));
    match font {
        Some((width, height)) => sized(FontSize::new(width, height), kind),
        None => blocks(),
    }
}

fn sized(font: FontSize, kind: ProtocolType) -> Picker {
    // The other ways to make one ask the terminal, or fix the size
    #[allow(deprecated)]
    let mut picker = Picker::from_fontsize(font);
    picker.set_protocol_type(kind);
    picker
}

/// Pictures of coloured half characters, for any terminal with all colours.
pub fn blocks() -> Picker {
    sized(FontSize::new(10, 20), ProtocolType::Halfblocks)
}

async fn prepare(raw: &Raw, picker: Picker, key: &Key, offline: bool) -> Option<Protocol> {
    let (source, width, height) = key.clone();
    let size = Size::new(width, height);
    raw.load(source, offline, move |picture| fit(&picker, picture, size))
        .await
}

fn fit(picker: &Picker, picture: DynamicImage, size: Size) -> Option<Protocol> {
    let font = picker.font_size();
    let width = u32::from(size.width) * u32::from(font.width);
    let height = u32::from(size.height) * u32::from(font.height);
    let picture = enlarge(picture, width, height);
    let filter = if picture.width() > width || picture.height() > height {
        imageops::FilterType::Lanczos3
    } else {
        imageops::FilterType::CatmullRom
    };
    picker
        .new_protocol(picture, size, Resize::Scale(Some(filter)))
        .ok()
}

/// Textures are pixel art: every pixel becomes a square before the picture is
/// brought to its size, so they are sharp and equal. Others grow smoothly.
pub fn enlarge(picture: DynamicImage, width: u32, height: u32) -> DynamicImage {
    const TEXTURE: u32 = 64;
    let (w, h) = picture.dimensions();
    if w > TEXTURE || h > TEXTURE {
        return picture;
    }
    let times = width.div_ceil(w).min(height.div_ceil(h));
    if times < 2 {
        return picture;
    }
    picture.resize_exact(w * times, h * times, imageops::FilterType::Nearest)
}
