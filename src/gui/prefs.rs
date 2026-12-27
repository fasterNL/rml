//! The preferences of the window, in `gui.json` next to the other files of rml.
//!
//! A new preference needs a field in [`Prefs`], a line in [`Prefs::read`] and a
//! variant of [`Change`]. Values this version does not know stay in the file.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value, json};

use super::route::Section;
use super::strings;
use crate::shared::{Outcome, error};

macro_rules! choice {
    ($(#[$about:meta])* $name:ident { $($variant:ident = $id:literal),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            /// Its name in files.
            pub fn id(self) -> &'static str {
                match self { $(Self::$variant => $id),+ }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.id() == id)
            }
        }
    };
}
pub(super) use choice;

choice!(Mode { Dark = "dark", Light = "light", System = "system" });
choice!(Density { Compact = "compact", Cozy = "cozy", Comfortable = "comfortable" });
choice!(Font { Inter = "inter", Manrope = "manrope", Mono = "mono", System = "system" });
choice!(NavPosition { Left = "left", Top = "top", Icons = "icons" });
choice!(LibraryView { Grid = "grid", List = "list" });
choice!(
    /// What moves behind the window.
    Backdrop {
        Off = "off",
        Stars = "stars",
        EnderRain = "ender-rain",
        Fireflies = "fireflies",
        Snow = "snow",
    }
);

/// The language of the system.
pub const SYSTEM: &str = "system";
const RADIUS: std::ops::RangeInclusive<f32> = 0.0..=16.0;
/// How much of a picture behind the window is covered.
const DIM: std::ops::RangeInclusive<f32> = 0.4..=0.95;
const SCALE: std::ops::RangeInclusive<f32> = 0.85..=1.3;

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub theme: String,
    pub mode: Mode,
    pub density: Density,
    pub radius: f32,
    pub scale: f32,
    pub font: Font,
    /// The name of a file in `langs/`, or [`SYSTEM`].
    pub language: String,
    pub nav_position: NavPosition,
    /// Every section once.
    pub nav_order: Vec<Section>,
    pub nav_hidden: Vec<Section>,
    pub library_view: LibraryView,
    /// Every block of Home once.
    pub home_order: Vec<HomeBlock>,
    pub home_hidden: Vec<HomeBlock>,
    pub effect: Backdrop,
    /// The file of a picture behind the window; empty for none.
    pub picture: String,
    pub dim: f32,
    pub reduced_motion: bool,
    /// Ask for a newer release when the window opens.
    pub check_updates: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: "RML".into(),
            mode: Mode::Dark,
            density: Density::Cozy,
            radius: 8.0,
            scale: 1.0,
            font: Font::Inter,
            language: SYSTEM.into(),
            nav_position: NavPosition::Left,
            nav_order: Section::ALL.to_vec(),
            nav_hidden: Vec::new(),
            library_view: LibraryView::Grid,
            home_order: HomeBlock::ALL.to_vec(),
            home_hidden: Vec::new(),
            effect: Backdrop::Off,
            picture: String::new(),
            dim: 0.7,
            reduced_motion: false,
            check_updates: false,
        }
    }
}

/// One preference changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Theme(String),
    Mode(Mode),
    Density(Density),
    Radius(f32),
    Scale(f32),
    Font(Font),
    Language(String),
    NavPosition(NavPosition),
    NavOrder(Vec<Section>),
    NavHidden(Vec<Section>),
    LibraryView(LibraryView),
    HomeOrder(Vec<HomeBlock>),
    HomeHidden(Vec<HomeBlock>),
    Effect(Backdrop),
    Picture(String),
    Dim(f32),
    ReducedMotion(bool),
    CheckUpdates(bool),
}

choice!(
    /// The blocks of Home.
    HomeBlock {
        Play = "play",
        Instances = "instances",
        Updates = "updates",
        Servers = "servers",
        Discover = "discover",
        Screenshots = "screenshots",
    }
);

fn blocks(value: &Value) -> Option<Vec<HomeBlock>> {
    let mut found = Vec::new();
    for id in value.as_array()?.iter().filter_map(Value::as_str) {
        if let Some(block) = HomeBlock::from_id(id)
            && !found.contains(&block)
        {
            found.push(block);
        }
    }
    Some(found)
}

fn sections(value: &Value) -> Option<Vec<Section>> {
    let mut found = Vec::new();
    for id in value.as_array()?.iter().filter_map(Value::as_str) {
        if let Some(section) = Section::from_id(id)
            && !found.contains(&section)
        {
            found.push(section);
        }
    }
    Some(found)
}

/// `value` within the range and with two digits, or nothing.
fn within(range: std::ops::RangeInclusive<f32>, value: &Value) -> Option<f32> {
    let value = value.as_f64()? as f32;
    range
        .contains(&value)
        .then(|| (value * 100.0).round() / 100.0)
}

impl Prefs {
    /// A value that is missing or makes no sense is the default.
    fn read(file: &Map<String, Value>) -> Self {
        let get = |key: &str| file.get(key).unwrap_or(&Value::Null);
        let id = |key: &str| get(key).as_str().unwrap_or("");
        let mut prefs = Self::default();
        if let Some(theme) = get("theme").as_str() {
            prefs.theme = theme.to_string();
        }
        macro_rules! set {
            ($($field:ident = $value:expr),+ $(,)?) => {
                $(if let Some(value) = $value { prefs.$field = value; })+
            };
        }
        set! {
            mode = Mode::from_id(id("mode")),
            density = Density::from_id(id("density")),
            radius = within(RADIUS, get("radius")),
            scale = within(SCALE, get("scale")),
            font = Font::from_id(id("font")),
            language = get("language").as_str().map(str::to_string),
            nav_position = NavPosition::from_id(id("navPosition")),
            nav_order = sections(get("navOrder")),
            nav_hidden = sections(get("navHidden")),
            library_view = LibraryView::from_id(id("libraryView")),
            home_order = blocks(get("homeOrder")),
            home_hidden = blocks(get("homeHidden")),
            effect = Backdrop::from_id(id("effect")),
            picture = get("picture").as_str().map(str::to_string),
            dim = within(DIM, get("dim")),
            reduced_motion = get("reducedMotion").as_bool(),
            check_updates = get("checkUpdates").as_bool(),
        }
        prefs.repair();
        prefs
    }

    /// Lists every section, and never hides the settings.
    fn repair(&mut self) {
        for section in Section::ALL {
            if !self.nav_order.contains(section) {
                self.nav_order.push(*section);
            }
        }
        self.nav_hidden.retain(|s| *s != Section::Settings);
        for block in HomeBlock::ALL {
            if !self.home_order.contains(block) {
                self.home_order.push(*block);
            }
        }
    }

    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Theme(v) => self.theme = v,
            Change::Mode(v) => self.mode = v,
            Change::Density(v) => self.density = v,
            Change::Radius(v) => self.radius = v.clamp(*RADIUS.start(), *RADIUS.end()),
            Change::Scale(v) => self.scale = v.clamp(*SCALE.start(), *SCALE.end()),
            Change::Font(v) => self.font = v,
            Change::Language(v) => self.language = v,
            Change::NavPosition(v) => self.nav_position = v,
            Change::NavOrder(v) => self.nav_order = v,
            Change::NavHidden(v) => self.nav_hidden = v,
            Change::LibraryView(v) => self.library_view = v,
            Change::HomeOrder(v) => self.home_order = v,
            Change::HomeHidden(v) => self.home_hidden = v,
            Change::Effect(v) => self.effect = v,
            Change::Picture(v) => self.picture = v,
            Change::Dim(v) => self.dim = v.clamp(*DIM.start(), *DIM.end()),
            Change::ReducedMotion(v) => self.reduced_motion = v,
            Change::CheckUpdates(v) => self.check_updates = v,
        }
        self.repair();
    }

    /// The sections of the navigation, in the order of the user.
    pub fn sections(&self) -> impl Iterator<Item = Section> + '_ {
        let shown = |s: &Section| !self.nav_hidden.contains(s);
        self.nav_order.iter().copied().filter(shown)
    }
}

fn block_ids(list: &[HomeBlock]) -> Vec<&'static str> {
    list.iter().map(|b| b.id()).collect()
}

impl Change {
    /// The key and the value in the file.
    fn entry(&self) -> (&'static str, Value) {
        let ids = |list: &[Section]| list.iter().map(|s| s.id()).collect::<Vec<_>>();
        // As a decimal number: 1.1 is not to become 1.100000023841858
        let number = |v: f32| json!((f64::from(v) * 100.0).round() / 100.0);
        match self {
            Self::Theme(v) => ("theme", json!(v)),
            Self::Mode(v) => ("mode", json!(v.id())),
            Self::Language(v) => ("language", json!(v)),
            Self::Density(v) => ("density", json!(v.id())),
            Self::Radius(v) => ("radius", number(*v)),
            Self::Scale(v) => ("scale", number(*v)),
            Self::Font(v) => ("font", json!(v.id())),
            Self::NavPosition(v) => ("navPosition", json!(v.id())),
            Self::NavOrder(v) => ("navOrder", json!(ids(v))),
            Self::NavHidden(v) => ("navHidden", json!(ids(v))),
            Self::LibraryView(v) => ("libraryView", json!(v.id())),
            Self::HomeOrder(v) => ("homeOrder", json!(block_ids(v))),
            Self::HomeHidden(v) => ("homeHidden", json!(block_ids(v))),
            Self::Effect(v) => ("effect", json!(v.id())),
            Self::Picture(v) => ("picture", json!(v)),
            Self::Dim(v) => ("dim", number(*v)),
            Self::ReducedMotion(v) => ("reducedMotion", json!(v)),
            Self::CheckUpdates(v) => ("checkUpdates", json!(v)),
        }
    }
}

/// The file. What is saved while it is being written goes into it with the next
/// write, so the last value wins.
#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
    waiting: Arc<Mutex<Map<String, Value>>>,
    writing: Arc<Mutex<()>>,
}

impl Store {
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            waiting: Arc::default(),
            writing: Arc::default(),
        }
    }

    /// The preferences, and what is wrong with the file.
    pub fn load(&self) -> (Prefs, Option<String>) {
        match read(&self.path) {
            Ok(file) => (Prefs::read(&file), None),
            Err(e) => (Prefs::default(), Some(e)),
        }
    }

    /// Writes all preferences to a file that is not there yet.
    pub fn export(&self, target: &Path) -> Outcome<()> {
        use std::io::Write;
        self.write()?;
        let mut text = serde_json::to_vec_pretty(&read(&self.path)?).map_err(error)?;
        text.push(b'\n');
        let file = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(target);
        file.and_then(|mut file| file.write_all(&text))
            .map_err(error)
    }

    /// Takes the preferences of `source`, or the defaults without one. A file of
    /// its own that cannot be read is left alone.
    pub fn replace(&self, source: Option<&Path>) -> Outcome<Prefs> {
        let new = match source {
            Some(source) if !source.is_file() => {
                return Err(strings::appearance::no_such_file().into());
            }
            Some(source) => read(source)?,
            None => Map::new(),
        };
        self.write()?;
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        read(&self.path)?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(error)?;
        }
        let mut text = serde_json::to_vec_pretty(&new).map_err(error)?;
        text.push(b'\n');
        musutils::fs::write_atomic(&self.path, text).map_err(error)?;
        Ok(Prefs::read(&new))
    }

    pub fn put(&self, change: &Change) {
        let (key, value) = change.entry();
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.insert(key.into(), value);
    }

    /// Writes what [`put`](Self::put) collected. Slow: not for the thread of the
    /// window. A file that cannot be read is left alone.
    pub fn write(&self) -> Outcome<()> {
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let new = {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *waiting)
        };
        if new.is_empty() {
            return Ok(());
        }
        let mut file = read(&self.path)?;
        file.extend(new);
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(error)?;
        }
        let mut text = serde_json::to_vec_pretty(&file).map_err(error)?;
        text.push(b'\n');
        musutils::fs::write_atomic(&self.path, text).map_err(error)
    }
}

fn read(path: &Path) -> Outcome<Map<String, Value>> {
    let broken = |e: String| {
        let path = crate::shared::library::short(path);
        strings::prefs_broken(&crate::shared::text::clean(&path), &e)
    };
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(broken(error(e))),
    };
    serde_json::from_slice(&bytes).map_err(|e| broken(error(e)))
}
