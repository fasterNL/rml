//! Theme files, and the colours of the interface made from them.
//!
//! A theme is the JSON the TUI reads: `{name, roles: {…}}` or `{name, color}`. The
//! optional object `gui` holds what only this interface needs. What is absent is
//! derived from the roles, and a colour that could not be read on its surfaces is
//! moved towards black or white until it can: any file gives a readable interface.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

const WHITE: Rgb = Rgb([255; 3]);
const BLACK: Rgb = Rgb([0; 3]);

impl Rgb {
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim();
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        Some(Self([part(0)?, part(2)?, part(4)?]))
    }

    fn rounded(parts: [f64; 3]) -> Self {
        Self(parts.map(|v| (v + 0.5).floor().clamp(0.0, 255.0) as u8))
    }

    /// This colour with a `share` of the other.
    pub fn mix(self, other: Self, share: f64) -> Self {
        let part = |i: usize| {
            let (a, b) = (f64::from(self.0[i]), f64::from(other.0[i]));
            a + (b - a) * share
        };
        Self::rounded([part(0), part(1), part(2)])
    }

    fn luminance(self) -> f64 {
        let [r, g, b] = self.0.map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// The contrast ratio of WCAG, from 1 to 21.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn hsl(self) -> [f64; 3] {
        let [r, g, b] = self.0.map(|v| f64::from(v) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (d, l) = (max - min, (max + min) / 2.0);
        if d == 0.0 {
            return [0.0, 0.0, l];
        }
        let hue = if max == r {
            ((g - b) / d + 6.0) % 6.0
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        [hue * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()), l]
    }

    fn from_hsl(hue: f64, saturation: f64, light: f64) -> Self {
        let a = saturation * light.min(1.0 - light);
        Self::rounded([0.0, 8.0, 4.0].map(|n| {
            let k = (n + hue / 30.0) % 12.0;
            255.0 * (light - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
        }))
    }

    /// Moved towards white or black until it has the ratio on every background.
    fn ensure(self, backgrounds: &[Self], ratio: f64) -> Self {
        let worst = |color: Self| {
            let ratios = backgrounds.iter().map(|b| color.contrast(*b));
            ratios.fold(f64::INFINITY, f64::min)
        };
        if worst(self) >= ratio {
            return self;
        }
        let end = if worst(WHITE) >= worst(BLACK) {
            WHITE
        } else {
            BLACK
        };
        (1..=40)
            .map(|step| self.mix(end, f64::from(step) / 40.0))
            .find(|color| worst(*color) >= ratio)
            .unwrap_or(end)
    }
}

macro_rules! fields {
    ($(#[$about:meta])* $name:ident, $names:ident: $($field:ident = $id:literal),+ $(,)?) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name<T = Rgb> { $(pub $field: T),+ }

        // Not every set is gone through
        #[allow(dead_code)]
        const $names: &[&str] = &[$($id),+];

        impl<T> $name<T> {
            fn from_fn(mut read: impl FnMut(&str) -> T) -> Self {
                Self { $($field: read($id)),+ }
            }
        }
    };
}

fields! {
    /// The 15 roles every theme has.
    Roles, ROLES:
    tabs = "tabs", brand = "brand", hints = "hints", components = "components",
    panel_title = "panel_title", panel_border = "panel_border", selection = "selection",
    background_effects = "background_effects", accent = "accent", info = "info",
    warning = "warning", error = "error", success = "success", special = "special",
    quiet = "quiet",
}

fields! {
    /// What only this interface reads.
    Extra, EXTRA:
    background = "background", surface = "surface", raised = "raised", overlay = "overlay",
    sunken = "sunken", text = "text", muted = "muted", quiet = "quiet", line = "line",
    primary = "primary",
}

type Given = Extra<Option<Rgb>>;

const NOTHING: Given = Extra {
    background: None,
    surface: None,
    raised: None,
    overlay: None,
    sunken: None,
    text: None,
    muted: None,
    quiet: None,
    line: None,
    primary: None,
};

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    roles: Roles,
    /// Made from a single colour.
    single: bool,
    dark: Given,
    light: Given,
}

fn color(value: &Value) -> Option<Rgb> {
    Rgb::parse(value.as_str()?)
}

/// The roles of Meadow stand in for missing ones, as in the TUI.
fn standard(role: &str) -> Rgb {
    let (_, file) = crate::themes::DEFAULTS[0];
    let theme: Value = serde_json::from_str(file).unwrap_or_default();
    color(&theme["roles"][role]).unwrap_or(WHITE)
}

impl Theme {
    /// `None` if this is not a theme. `file` names one that does not name itself.
    pub fn parse(value: &Value, file: &str) -> Option<Self> {
        let object = value.as_object()?;
        let source = if value["roles"].is_object() {
            &value["roles"]
        } else {
            value
        };
        let name = object.get("name").and_then(Value::as_str).unwrap_or(file);
        let name: String = crate::shared::text::sanitize(name)
            .trim()
            .chars()
            .take(40)
            .collect();
        let same = |wanted: Rgb| ROLES.iter().all(|r| color(&source[*r]) == Some(wanted));
        let single =
            color(&source["color"]).or_else(|| color(&value["color"]).filter(|c| same(*c)));
        let mut found = single.is_some();
        let roles = Roles::from_fn(|role| {
            if let Some(color) = single {
                return color;
            }
            let old = match role {
                "warning" => "warn",
                "error" => "bad",
                _ => role,
            };
            let given = color(&source[role]).or_else(|| color(&source[old]));
            found |= given.is_some();
            given.unwrap_or_else(|| standard(role))
        });
        if !found {
            return None;
        }
        let gui = &value["gui"];
        let read = |object: &Value| Extra::from_fn(|field| color(&object[field]));
        let plain = read(gui);
        // The mode the plain fields were written for
        let is_light = match gui["mode"].as_str() {
            Some("light") => true,
            Some("dark") => false,
            _ => (plain.background.or(plain.surface)).is_some_and(|c| c.luminance() >= 0.2),
        };
        let of = |mode: &str, base: bool| {
            let own = &gui[mode];
            let base = if base { gui } else { &Value::Null };
            Extra::from_fn(|field| color(&own[field]).or_else(|| color(&base[field])))
        };
        Some(Self {
            name: if name.is_empty() { file.into() } else { name },
            roles,
            single: single.is_some(),
            dark: if gui.is_object() {
                of("dark", !is_light)
            } else {
                NOTHING
            },
            light: if gui.is_object() {
                of("light", is_light)
            } else {
                NOTHING
            },
        })
    }

    pub fn tokens(&self, dark: bool) -> Tokens {
        tokens(self, dark)
    }
}

/// A status: for marks, for text, and as a background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone<T = Rgb> {
    pub mark: T,
    pub text: T,
    pub soft: T,
}

macro_rules! tokens {
    ($($(#[$about:meta])* $field:ident,)+) => {
        /// The colours of the interface, named as in the design. Every text colour
        /// has a contrast of 4.5 to 1 on every surface.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        // Pages to come use the rest
        #[allow(dead_code)]
        pub struct Tokens<T = Rgb> {
            $($(#[$about])* pub $field: T,)+
            pub info: Tone<T>,
            pub warning: Tone<T>,
            pub error: Tone<T>,
            pub success: Tone<T>,
            pub special: Tone<T>,
        }

        impl Tokens {
            /// Every colour as `make` says.
            pub fn map<T>(self, make: impl Fn(Rgb) -> T) -> Tokens<T> {
                let tone = |t: Tone| Tone {
                    mark: make(t.mark),
                    text: make(t.text),
                    soft: make(t.soft),
                };
                Tokens {
                    $($field: make(self.$field),)+
                    info: tone(self.info),
                    warning: tone(self.warning),
                    error: tone(self.error),
                    success: tone(self.success),
                    special: tone(self.special),
                }
            }
        }
    };
}

tokens! {
    /// The frame of the window: top bar and navigation.
    bg,
    /// Fields and the console.
    sunken,
    /// The page.
    surface,
    /// Cards and secondary buttons.
    raised,
    hover,
    /// Menus, dialogs, toasts.
    overlay,
    text,
    text_muted,
    text_quiet,
    title,
    brand,
    hint,
    /// Between things.
    line,
    /// Around controls: 3 to 1 on every surface.
    line_strong,
    accent,
    on_accent,
    accent_hover,
    accent_edge,
    accent_text,
    accent_soft,
    tab,
    control,
    on_control,
    select,
    select_soft,
    focus,
    danger,
    on_danger,
    danger_hover,
    danger_edge,
}

fn tokens(theme: &Theme, dark: bool) -> Tokens {
    let roles = &theme.roles;
    let given = if dark { &theme.dark } else { &theme.light };
    let end = if dark { WHITE } else { BLACK };

    let [mut hue, own, _] = roles.panel_border.hsl();
    let mut saturation = own.min(0.5);
    if own < 0.04 {
        let accent = roles.accent.hsl();
        (hue, saturation) = (accent[0], accent[1].min(0.1));
    }
    if theme.single {
        saturation = saturation.min(0.22);
    }
    let shade = |s: f64, light: f64| Rgb::from_hsl(hue, saturation * s, light);
    let pick = |a: Rgb, b: Rgb| if dark { a } else { b };

    let bg = given
        .background
        .unwrap_or_else(|| pick(shade(0.85, 0.055), shade(0.7, 0.885)));
    let surface = given.surface.unwrap_or_else(|| match given.background {
        Some(_) => bg.mix(WHITE, if dark { 0.035 } else { 0.7 }),
        None => pick(shade(0.75, 0.088), shade(0.6, 0.975)),
    });
    let raised = given.raised.unwrap_or_else(|| {
        if given.surface.is_some() || given.background.is_some() {
            surface.mix(end, 0.05)
        } else {
            pick(shade(0.7, 0.135), shade(0.6, 0.932))
        }
    });
    let hover = raised.mix(end, if dark { 0.055 } else { 0.045 });
    let overlay = given
        .overlay
        .unwrap_or_else(|| pick(surface.mix(raised, 0.55), surface.mix(WHITE, 0.7)));
    let sunken = given
        .sunken
        .unwrap_or_else(|| pick(bg.mix(BLACK, 0.28), surface.mix(WHITE, 0.85)));
    // A surface that nothing could be read on is moved out of the middle greys
    let bound = |mut color: Rgb| {
        let need = if dark { 9.5 } else { 11.0 };
        for _ in 0..40 {
            if color.contrast(end) >= need {
                break;
            }
            color = color.mix(pick(BLACK, WHITE), 0.06);
        }
        color
    };
    let [bg, surface, raised, hover, overlay, sunken] =
        [bg, surface, raised, hover, overlay, sunken].map(bound);

    let soft = |color: Rgb| surface.mix(color, if dark { 0.17 } else { 0.16 });
    let select_soft = soft(roles.selection);
    let base = [bg, sunken, surface, raised, hover, overlay];
    let marked = [&base[..], &[select_soft]].concat();
    let statuses = [
        roles.info,
        roles.warning,
        roles.error,
        roles.success,
        roles.special,
        roles.accent,
    ];
    let every = [&marked[..], &statuses.map(soft)].concat();

    let text = given
        .text
        .unwrap_or_else(|| pick(WHITE.mix(shade(1.0, 0.5), 0.09), shade(0.8, 0.11)))
        .ensure(&every, 7.0);
    let muted = given.muted.unwrap_or_else(|| text.mix(surface, 0.27));
    let line = given.line.unwrap_or_else(|| {
        surface.mix(
            pick(roles.panel_border, text),
            if dark { 0.34 } else { 0.13 },
        )
    });
    let strong = pick(roles.panel_border, surface.mix(roles.panel_border, 0.5));

    let mut accent = given.primary.unwrap_or(roles.accent);
    if !dark {
        accent = accent.ensure(&[surface, bg], 4.5);
    }
    let ink = pick(bg, text);
    let on_accent = if WHITE.contrast(accent) >= 4.5 {
        WHITE
    } else if ink.contrast(accent) >= 4.5 {
        ink
    } else if WHITE.contrast(accent) > BLACK.contrast(accent) {
        WHITE
    } else {
        BLACK
    };
    let lighter = accent.mix(WHITE, 0.08);
    let accent_hover = if on_accent != WHITE {
        accent.mix(WHITE, 0.16)
    } else if lighter.contrast(WHITE) >= 4.5 {
        lighter
    } else {
        accent.mix(BLACK, 0.12)
    };
    let control = roles.components.ensure(&base, 3.0);
    let [error_hue, error_saturation, _] = roles.error.hsl();
    let danger = Rgb::from_hsl(
        error_hue,
        if theme.single {
            error_saturation
        } else {
            error_saturation.clamp(0.5, 0.62)
        },
        0.46,
    )
    .ensure(&[WHITE], 4.6);
    let tone = |color: Rgb| {
        let soft = soft(color);
        Tone {
            mark: color.ensure(&[&base[..], &[soft]].concat(), 3.0),
            text: color.ensure(&[&marked[..], &[soft]].concat(), 4.5),
            soft,
        }
    };
    Tokens {
        bg,
        sunken,
        surface,
        raised,
        hover,
        overlay,
        text,
        text_muted: muted.ensure(&every, 4.6),
        text_quiet: given.quiet.unwrap_or(roles.quiet).ensure(&every, 4.5),
        title: roles.panel_title.ensure(&base, 4.5),
        brand: roles.brand.ensure(&base, 4.5),
        hint: roles.hints.ensure(&base, 4.5),
        line,
        line_strong: strong.ensure(&base, 3.0),
        accent,
        on_accent,
        accent_hover,
        accent_edge: accent.mix(BLACK, 0.32),
        accent_text: roles.accent.ensure(&every, 4.5),
        accent_soft: soft(roles.accent),
        tab: roles.tabs.ensure(&marked, 4.5),
        control,
        // A mark, not text
        on_control: if WHITE.contrast(control) >= 3.0 {
            WHITE
        } else {
            pick(bg, BLACK)
        },
        select: roles.selection.ensure(&marked, 3.0),
        select_soft,
        focus: roles.accent.mix(end, 0.25).ensure(&every, 3.0),
        danger,
        on_danger: WHITE,
        danger_hover: danger.mix(BLACK, 0.14),
        danger_edge: danger.mix(BLACK, 0.32),
        info: tone(roles.info),
        warning: tone(roles.warning),
        error: tone(roles.error),
        success: tone(roles.success),
        special: tone(roles.special),
    }
}

/// The pairs that have to be told apart but cannot: text, surface, ratio.
#[cfg(test)]
pub fn unreadable(t: &Tokens) -> Vec<(&'static str, Rgb, f64)> {
    let surfaces = [t.bg, t.sunken, t.surface, t.raised, t.hover, t.overlay];
    let tones = [t.info, t.warning, t.error, t.success, t.special];
    let mut pairs = Vec::new();
    for (name, text) in [
        ("text", t.text),
        ("text_muted", t.text_muted),
        ("text_quiet", t.text_quiet),
        ("title", t.title),
        ("brand", t.brand),
        ("hint", t.hint),
        ("accent_text", t.accent_text),
        ("tab", t.tab),
    ] {
        pairs.extend(surfaces.map(|s| (name, text, s, 4.5)));
    }
    for (name, text) in [
        ("text", t.text),
        ("text_muted", t.text_muted),
        ("text_quiet", t.text_quiet),
        ("accent_text", t.accent_text),
        ("tab", t.tab),
    ] {
        pairs.push((name, text, t.select_soft, 4.5));
    }
    for tone in tones {
        pairs.extend(surfaces.map(|s| ("status", tone.text, s, 4.5)));
        for text in [tone.text, t.text, t.text_muted] {
            pairs.push(("on a status", text, tone.soft, 4.5));
        }
    }
    pairs.push(("accent_text", t.accent_text, t.accent_soft, 4.5));
    pairs.push(("on_accent", t.on_accent, t.accent, 4.5));
    pairs.push(("on_accent", t.on_accent, t.accent_hover, 4.5));
    pairs.push(("on_danger", t.on_danger, t.danger, 4.5));
    pairs.push(("on_danger", t.on_danger, t.danger_hover, 4.5));
    for (name, mark) in [
        ("line_strong", t.line_strong),
        ("control", t.control),
        ("focus", t.focus),
    ] {
        pairs.extend(surfaces.map(|s| (name, mark, s, 3.0)));
    }
    pairs
        .into_iter()
        .map(|(name, a, b, need)| (name, b, a.contrast(b), need))
        .filter(|(_, _, ratio, need)| ratio < need)
        .map(|(name, on, ratio, _)| (name, on, ratio))
        .collect()
}
