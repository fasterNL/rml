//! Icons, screenshots and skins in the terminal.
//!
//! What the terminal can do is what it answers ([`probe`](super::probe)), and only
//! without an answer what its environment says. Pictures come from strangers, so their
//! size is limited before and after decoding, and everything happens on
//! background tasks. A picture that cannot be shown is simply not there.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use image::{DynamicImage, GenericImageView, Rgba, RgbaImage, imageops};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::Protocol;
use ratatui_image::{FontSize, Image, Resize};
use tokio::sync::Semaphore;
use tokio::sync::mpsc::UnboundedSender;

use super::probe::Answers;

/// The largest file read, and the largest side of a picture in pixels.
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SCREENSHOT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SIDE: u32 = 8192;
/// Prepared pictures and raw files that are kept.
const KEPT: usize = 160;
const KEPT_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    File(PathBuf),
    /// A screenshot of the game: a file that may be much larger than an icon.
    Screenshot(PathBuf),
    /// A picture held by a file of another kind, as a server's icon.
    #[cfg_attr(not(feature = "resman-servers"), allow(dead_code))]
    Bytes(Arc<[u8]>),
    Url(String),
    /// A picture as it was uploaded, or its small copy if that one is too large.
    Shot {
        full: String,
        small: String,
    },
    /// A skin texture, shown as the player from the front.
    Skin {
        url: String,
        slim: bool,
        /// With the outer layer: hat, jacket, sleeves and trousers.
        outer: bool,
    },
    /// The face of a skin texture.
    Face(String),
    /// The face of the Mojang account with this UUID.
    Player(String),
}

impl Source {
    /// The same skin with or without its outer layer; other pictures as they are.
    pub fn with_outer(&self, with: bool) -> Self {
        let mut source = self.clone();
        if let Self::Skin { outer, .. } = &mut source {
            *outer = with;
        }
        source
    }
}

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

/// Files as they were read, so that another size needs no second download.
#[derive(Default)]
struct Raw {
    files: Mutex<VecDeque<(Source, Arc<Vec<u8>>)>>,
    limit: Limit,
}

/// How many pictures are worked on at once.
struct Limit(Semaphore);

impl Default for Limit {
    fn default() -> Self {
        Self(Semaphore::new(6))
    }
}

impl Raw {
    fn get(&self, source: &Source) -> Option<Arc<Vec<u8>>> {
        let files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.iter().find(|f| f.0 == *source).map(|f| f.1.clone())
    }

    fn put(&self, source: Source, bytes: Arc<Vec<u8>>) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.push_back((source, bytes));
        while files.iter().map(|f| f.1.len()).sum::<usize>() > KEPT_BYTES {
            files.pop_front();
        }
    }
}

async fn prepare(raw: &Raw, picker: Picker, key: &Key, offline: bool) -> Option<Protocol> {
    let _turn = raw.limit.0.acquire().await.ok()?;
    let (source, width, height) = key.clone();
    // Both pictures of a skin are made from one file
    let file = source.with_outer(true);
    let bytes = match raw.get(&file) {
        Some(bytes) => bytes,
        None => {
            let bytes = Arc::new(read(&source, offline).await?);
            // A file of the disk may change, and is read again quickly
            if !matches!(
                source,
                Source::File(_) | Source::Screenshot(_) | Source::Bytes(_)
            ) {
                raw.put(file, Arc::clone(&bytes));
            }
            bytes
        }
    };
    // A decoder that panics on a broken file ends this task alone
    tokio::task::spawn_blocking(move || {
        let picture = decode(&bytes)?;
        let picture = match source {
            Source::Skin { slim, outer, .. } => player(&picture, slim, outer)?,
            Source::Face(_) | Source::Player(_) => face(&picture)?,
            Source::File(_)
            | Source::Screenshot(_)
            | Source::Bytes(_)
            | Source::Url(_)
            | Source::Shot { .. } => picture,
        };
        fit(&picker, picture, Size::new(width, height))
    })
    .await
    .ok()
    .flatten()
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

/// Decodes a picture of a sane size.
pub fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    // The largest sides with four bytes a pixel
    limits.max_alloc = Some(u64::from(MAX_SIDE).pow(2) * 4);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    if picture.width() == 0 || picture.height() == 0 {
        return None;
    }
    Some(if picture.width().max(picture.height()) > 2048 {
        picture.thumbnail(2048, 2048)
    } else {
        picture
    })
}

async fn read(source: &Source, offline: bool) -> Option<Vec<u8>> {
    match source {
        Source::File(path) => {
            let path = path.clone();
            tokio::task::spawn_blocking(move || read_file(&path, MAX_BYTES))
                .await
                .ok()?
        }
        Source::Screenshot(path) => {
            let path = path.clone();
            tokio::task::spawn_blocking(move || read_file(&path, MAX_SCREENSHOT_BYTES))
                .await
                .ok()?
        }
        Source::Bytes(bytes) => Some(bytes.to_vec()),
        _ if offline => None,
        Source::Url(url) | Source::Face(url) | Source::Skin { url, .. } => download(url).await,
        Source::Shot { full, small } => match download(full).await {
            Some(bytes) => Some(bytes),
            None => download(small).await,
        },
        Source::Player(uuid) => {
            if !uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                return None;
            }
            let profile = download(&format!(
                "https://sessionserver.mojang.com/session/minecraft/profile/{uuid}"
            ))
            .await?;
            download(&texture_url(&profile)?).await
        }
    }
}

fn read_file(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    // Never a pipe or a device: reading it could block
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(limit).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The skin in the answer of Mojang's session server.
fn texture_url(profile: &[u8]) -> Option<String> {
    let profile: serde_json::Value = serde_json::from_slice(profile).ok()?;
    let property = profile["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "textures")?;
    let textures = base64(property["value"].as_str()?)?;
    let textures: serde_json::Value = serde_json::from_slice(&textures).ok()?;
    let url = textures["textures"]["SKIN"]["url"].as_str()?;
    Some(url.replacen("http://", "https://", 1))
}

pub fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0);
    for c in text.bytes().take_while(|c| *c != b'=') {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

async fn download(url: &str) -> Option<Vec<u8>> {
    // Tests serve pictures from this computer
    let local = url.starts_with("http://127.0.0.1:");
    if !local && !url.starts_with("https://") {
        return None;
    }
    let client = reqwest::Client::builder()
        .https_only(!local)
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent(concat!("rml/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let answer = client.get(url).send().await.ok()?;
    let mut answer = answer.error_for_status().ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        if (bytes.len() + chunk.len()) as u64 > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

/// How many pixels a texel of the skin has, if this is a skin texture.
fn texels(skin: &DynamicImage) -> Option<u32> {
    let (width, height) = skin.dimensions();
    let shape = width == height || width == height * 2;
    (shape && width >= 64 && width % 64 == 0).then_some(width / 64)
}

/// Copies a part of the texture over what is there.
fn part(out: &mut RgbaImage, skin: &DynamicImage, scale: u32, from: [u32; 4], to: (u32, u32)) {
    let [x, y, width, height] = from.map(|v| v * scale);
    if x + width > skin.width() || y + height > skin.height() {
        return;
    }
    let piece = skin.view(x, y, width, height).to_image();
    let at = (i64::from(to.0 * scale), i64::from(to.1 * scale));
    imageops::overlay(out, &piece, at.0, at.1);
}

/// Old skins fill the outer layer with one colour instead of leaving it empty.
fn blank(skin: &DynamicImage, scale: u32, from: [u32; 4]) -> bool {
    let [x, y, width, height] = from.map(|v| v * scale);
    let first: Rgba<u8> = skin.get_pixel(x, y);
    first.0[3] == 255
        && skin
            .view(x, y, width, height)
            .pixels()
            .all(|(_, _, p)| p == first)
}

fn face(skin: &DynamicImage) -> Option<DynamicImage> {
    let scale = texels(skin)?;
    let mut out = RgbaImage::new(8 * scale, 8 * scale);
    part(&mut out, skin, scale, [8, 8, 8, 8], (0, 0));
    if !blank(skin, scale, [40, 8, 8, 8]) {
        part(&mut out, skin, scale, [40, 8, 8, 8], (0, 0));
    }
    Some(out.into())
}

/// The player seen from the front, 16 by 32 texels.
pub fn player(skin: &DynamicImage, slim: bool, outer: bool) -> Option<DynamicImage> {
    let scale = texels(skin)?;
    let old = skin.height() < skin.width();
    let mut out = RgbaImage::new(16 * scale, 32 * scale);
    let arm = if slim { 3 } else { 4 };
    let mut layers = vec![
        ([8, 8, 8, 8], (4, 0)),
        ([20, 20, 8, 12], (4, 8)),
        ([44, 20, arm, 12], (4 - arm, 8)),
        ([4, 20, 4, 12], (4, 20)),
    ];
    if !old {
        layers.extend([([36, 52, arm, 12], (12, 8)), ([20, 52, 4, 12], (8, 20))]);
    }
    if !old && outer {
        layers.extend([
            ([20, 36, 8, 12], (4, 8)),
            ([44, 36, arm, 12], (4 - arm, 8)),
            ([52, 52, arm, 12], (12, 8)),
            ([4, 36, 4, 12], (4, 20)),
            ([4, 52, 4, 12], (8, 20)),
        ]);
    }
    for (from, to) in layers {
        part(&mut out, skin, scale, from, to);
    }
    if old {
        // The left side is the right one mirrored
        let mirrored = skin.fliph();
        for (x, to) in [(44, (12, 8)), (4, (8, 20))] {
            part(&mut out, &mirrored, scale, [60 - x, 20, 4, 12], to);
        }
    }
    if outer && !blank(skin, scale, [40, 8, 8, 8]) {
        part(&mut out, skin, scale, [40, 8, 8, 8], (4, 0));
    }
    Some(out.into())
}
