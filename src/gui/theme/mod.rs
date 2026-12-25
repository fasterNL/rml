//! What everything is drawn with: colours, sizes and fonts, made from the
//! preferences. Components take a [`Ui`]; no page has a colour or a font of its own.

pub mod derive;
pub mod files;
pub mod fonts;

use iced::widget::text::LineHeight;
use iced::widget::{Text, text};
use iced::{Color, Pixels};

use super::prefs::{self, Density, NavPosition, Prefs};
use derive::{Rgb, Theme, Tokens};
use fonts::Fonts;

pub type Tone = derive::Tone<Color>;

/// Sizes in logical pixels. The preference for the scale enlarges all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// Height of buttons, fields and selects.
    pub control: f32,
    pub control_small: f32,
    /// Padding of a control at its sides.
    pub control_x: f32,
    /// Padding of a row above and below.
    pub row_y: f32,
    /// Between blocks.
    pub gap: f32,
    /// Padding of the page at its sides.
    pub page_x: f32,
    pub nav_item: f32,
    pub top_bar: f32,
    pub radius: f32,
}

impl Sizes {
    fn of(prefs: &Prefs) -> Self {
        let [
            control,
            control_small,
            control_x,
            row_y,
            gap,
            page_x,
            nav_item,
            top_bar,
        ] = match prefs.density {
            Density::Compact => [30.0, 24.0, 11.0, 5.0, 12.0, 20.0, 30.0, 40.0],
            Density::Cozy => [36.0, 28.0, 14.0, 9.0, 16.0, 28.0, 36.0, 44.0],
            Density::Comfortable => [42.0, 32.0, 17.0, 13.0, 20.0, 36.0, 42.0, 48.0],
        };
        Self {
            control,
            control_small,
            control_x,
            row_y,
            gap,
            page_x,
            nav_item,
            top_bar,
            radius: prefs.radius,
        }
    }

    pub fn radius_small(&self) -> f32 {
        self.radius * 0.6
    }

    pub fn radius_large(&self) -> f32 {
        self.radius * 1.5
    }

    /// Fully round, unless the user wants corners.
    pub fn radius_round(&self) -> f32 {
        if self.radius > 0.0 { 999.0 } else { 0.0 }
    }
}

/// Text sizes; `SM` and `MD` are smaller in the monospaced font: use
/// [`Ui::sm`] and [`Ui::md`].
pub const XS: f32 = 12.0;
pub const LG: f32 = 16.0;
pub const XL: f32 = 20.0;
pub const XXL: f32 = 26.0;

pub const LINE: LineHeight = LineHeight::Relative(1.45);
pub const TIGHT: LineHeight = LineHeight::Relative(1.2);

#[derive(Clone, Debug)]
pub struct Ui {
    pub c: Tokens<Color>,
    pub size: Sizes,
    pub fonts: Fonts,
    pub dark: bool,
    pub nav: NavPosition,
    /// The width and height of the window.
    pub window: iced::Size,
    /// For what widgets draw themselves.
    pub base: iced::Theme,
}

fn color(rgb: Rgb) -> Color {
    let [r, g, b] = rgb.0;
    Color::from_rgb8(r, g, b)
}

impl Ui {
    pub fn new(prefs: &Prefs, theme: &Theme, dark: bool, window: iced::Size) -> Self {
        let c = theme.tokens(dark).map(color);
        let palette = iced::theme::Palette {
            background: c.surface,
            text: c.text,
            primary: c.accent,
            success: c.success.mark,
            warning: c.warning.mark,
            danger: c.danger,
        };
        Self {
            c,
            size: Sizes::of(prefs),
            fonts: Fonts::of(prefs.font),
            dark,
            nav: prefs.nav_position,
            window,
            base: iced::Theme::custom(theme.name.clone(), palette),
        }
    }

    pub fn md(&self) -> f32 {
        if self.fonts.kind == prefs::Font::Mono {
            13.0
        } else {
            14.0
        }
    }

    pub fn sm(&self) -> f32 {
        if self.fonts.kind == prefs::Font::Mono {
            12.5
        } else {
            13.0
        }
    }

    /// The width of the navigation at the left, if it is there.
    pub fn nav_width(&self) -> f32 {
        match self.nav {
            NavPosition::Top => 0.0,
            NavPosition::Icons => 60.0,
            NavPosition::Left if self.window.width < 832.0 => 160.0,
            NavPosition::Left if self.window.width <= 1040.0 => 176.0,
            NavPosition::Left => 200.0,
        }
    }

    /// The width a page has for its content.
    pub fn page_width(&self) -> f32 {
        let border = if self.nav_width() > 0.0 { 1.0 } else { 0.0 };
        (self.window.width - self.nav_width() - border - 2.0 * self.size.page_x).max(100.0)
    }

    /// Body text.
    pub fn text<'a>(&self, content: impl text::IntoFragment<'a>) -> Text<'a> {
        self.sized(content, self.md())
    }

    pub fn sized<'a>(
        &self,
        content: impl text::IntoFragment<'a>,
        size: impl Into<Pixels>,
    ) -> Text<'a> {
        text(content)
            .size(size)
            .font(self.fonts.normal)
            .line_height(LINE)
            .color(self.c.text)
    }

    /// Secondary text.
    pub fn muted<'a>(&self, content: impl text::IntoFragment<'a>) -> Text<'a> {
        self.text(content).color(self.c.text_muted)
    }

    /// Small secondary text.
    pub fn small<'a>(&self, content: impl text::IntoFragment<'a>) -> Text<'a> {
        self.sized(content, self.sm()).color(self.c.text_muted)
    }

    pub fn strong<'a>(&self, content: impl text::IntoFragment<'a>) -> Text<'a> {
        self.text(content).font(self.fonts.medium)
    }

    /// A heading of this size: [`LG`], [`XL`] or [`XXL`].
    pub fn heading<'a>(&self, content: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
        self.sized(content, size)
            .font(self.fonts.bold)
            .line_height(TIGHT)
    }
}
