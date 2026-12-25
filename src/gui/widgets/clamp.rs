//! Text that ends with an ellipsis where its lines are full.

use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Layout, Widget, layout, mouse, renderer};
use iced::{Color, Font, Length, Rectangle, Renderer, Size, Theme};

use super::Element;
use crate::gui::theme::Ui;

type Paragraph = <Renderer as text::Renderer>::Paragraph;

/// Takes the whole width it is given, unless [`shrink`](Clamp::shrink) is called.
#[must_use]
pub struct Clamp<'a> {
    text: text::Fragment<'a>,
    lines: u16,
    size: f32,
    line: f32,
    font: Font,
    color: Option<Color>,
    width: Length,
}

/// `text` in at most so many lines of body text.
pub fn clamp<'a>(ui: &Ui, text: impl text::IntoFragment<'a>, lines: u16) -> Clamp<'a> {
    Clamp {
        text: text.into_fragment(),
        lines,
        size: ui.md(),
        line: 1.45,
        font: ui.fonts.normal,
        color: Some(ui.c.text),
        width: Length::Fill,
    }
}

impl Clamp<'_> {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = font;
        self
    }

    /// With the narrow lines of headings.
    pub fn tight(mut self) -> Self {
        self.line = 1.2;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Only as wide as the text.
    pub fn shrink(mut self) -> Self {
        self.width = Length::Shrink;
        self
    }

    fn paragraph(&self, content: &str, width: f32) -> Paragraph {
        Paragraph::with_text(text::Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: self.size.into(),
            line_height: text::LineHeight::Relative(self.line),
            font: self.font,
            align_x: text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::default(),
            wrapping: if self.lines == 1 {
                text::Wrapping::None
            } else {
                text::Wrapping::WordOrGlyph
            },
        })
    }

    fn fit(&self, width: f32) -> Paragraph {
        let height = f32::from(self.lines) * self.size * self.line + 1.0;
        let fits = |p: &Paragraph| p.min_height() <= height && p.min_width() <= width + 0.5;
        let whole = self.paragraph(&self.text, width);
        if fits(&whole) {
            return whole;
        }
        let ends: Vec<usize> = self.text.char_indices().map(|c| c.0).collect();
        let cut = |chars: usize| {
            let start = self.text[..ends[chars]].trim_end();
            self.paragraph(&format!("{start}…"), width)
        };
        // The most characters that fit; none always does, as nothing is shorter
        let (mut low, mut high) = (0, ends.len());
        while high - low > 1 {
            let middle = (low + high) / 2;
            if fits(&cut(middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        cut(low)
    }
}

/// Width of a text on one line.
pub fn width_of(text: &str, size: f32, font: Font) -> f32 {
    Paragraph::with_text(text::Text {
        content: text,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::default(),
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

#[derive(Default)]
struct State {
    paragraph: Paragraph,
    /// What it was made of.
    from: Option<(String, u16, [u32; 3], Font)>,
}

impl<M> Widget<M, Theme, Renderer> for Clamp<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        layout::sized(limits, self.width, Length::Shrink, |limits| {
            let width = limits.max().width;
            let numbers = [width, self.size, self.line].map(f32::to_bits);
            let same = state.from.as_ref().is_some_and(|f| {
                f.0 == *self.text && f.1 == self.lines && f.2 == numbers && f.3 == self.font
            });
            if !same {
                state.paragraph = self.fit(width);
                state.from = Some((self.text.to_string(), self.lines, numbers, self.font));
            }
            state.paragraph.min_bounds()
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        renderer.fill_paragraph(
            &state.paragraph,
            layout.position(),
            self.color.unwrap_or(style.text_color),
            *viewport,
        );
    }
}

impl<'a, M: 'a> From<Clamp<'a>> for Element<'a, M> {
    fn from(clamp: Clamp<'a>) -> Self {
        Element::new(clamp)
    }
}
