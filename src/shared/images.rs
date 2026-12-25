//! Pictures from files and the network, read and decoded in the background.
//!
//! They come from strangers, so their size is limited before and after decoding.
//! A picture that cannot be shown is simply not there.

use std::collections::VecDeque;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use image::{DynamicImage, GenericImageView, Rgba, RgbaImage, imageops};
use tokio::sync::Semaphore;

/// The largest file read, and the largest side of a picture in pixels.
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_SCREENSHOT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SIDE: u32 = 8192;
/// Raw files that are kept.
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

/// Files as they were read, so that another size needs no second download.
#[derive(Default)]
pub struct Raw {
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

    /// Reads, decodes and draws what `source` shows, and hands it to `finish`.
    pub async fn load<T: Send + 'static>(
        &self,
        source: Source,
        offline: bool,
        finish: impl FnOnce(DynamicImage) -> Option<T> + Send + 'static,
    ) -> Option<T> {
        let _turn = self.limit.0.acquire().await.ok()?;
        // Both pictures of a skin are made from one file
        let file = source.with_outer(true);
        let bytes = match self.get(&file) {
            Some(bytes) => bytes,
            None => {
                let bytes = Arc::new(read(&source, offline).await?);
                // A file of the disk may change, and is read again quickly
                if !matches!(
                    source,
                    Source::File(_) | Source::Screenshot(_) | Source::Bytes(_)
                ) {
                    self.put(file, Arc::clone(&bytes));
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
            finish(picture)
        })
        .await
        .ok()
        .flatten()
    }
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
