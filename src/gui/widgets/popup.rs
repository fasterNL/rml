//! Something that opens over the page next to what was pressed.
//!
//! Whether it is open is the state of the page or the shell; where it goes and
//! when it closes is decided here. While it is open everything else is still.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::keyboard::{self, key};
use iced::{Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

use super::Element;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Below, with the right sides in line.
    End,
    /// Where the right button of the mouse was pressed.
    Pointer,
}

pub struct Popup<'a, M> {
    content: Element<'a, M>,
    popup: Option<Element<'a, M>>,
    place: Place,
    close: M,
    /// Sent when the right button is pressed over the content.
    context: Option<M>,
    stays: bool,
}

/// Shows `popup` over `content` as long as there is one. `close` is sent when
/// something in it was chosen, on Escape, and when anything else is pressed.
pub fn popup<'a, M>(
    content: impl Into<Element<'a, M>>,
    popup: Option<Element<'a, M>>,
    place: Place,
    close: M,
) -> Popup<'a, M> {
    Popup {
        content: content.into(),
        popup,
        place,
        close,
        context: None,
        stays: false,
    }
}

impl<M> Popup<'_, M> {
    pub fn on_context(mut self, message: M) -> Self {
        self.context = Some(message);
        self
    }

    /// Stays open after something in it was chosen.
    pub fn stays(mut self) -> Self {
        self.stays = true;
        self
    }
}

#[derive(Default)]
struct State {
    pointer: Point,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Popup<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        let popup = self.popup.as_ref().map_or_else(Tree::empty, Tree::new);
        vec![Tree::new(&self.content), popup]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.content);
        match &self.popup {
            Some(popup) => tree.children[1].diff(popup),
            None => tree.children[1] = Tree::empty(),
        }
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.content.as_widget_mut();
        content.layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let content = self.content.as_widget_mut();
        content.operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if shell.is_event_captured() {
            return;
        }
        if let Some(context) = &self.context
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
            )
            && let Some(at) = cursor.position_over(layout.bounds())
        {
            tree.state.downcast_mut::<State>().pointer = at;
            shell.publish(context.clone());
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let pointer = tree.state.downcast_ref::<State>().pointer;
        let [content, open] = &mut tree.children[..] else {
            return None;
        };
        let Some(popup) = &mut self.popup else {
            return self.content.as_widget_mut().overlay(
                content,
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        // Nothing in the content can be open at the same time
        Some(overlay::Element::new(Box::new(Open {
            popup,
            tree: open,
            anchor: match self.place {
                Place::Pointer => Rectangle::new(pointer, Size::ZERO),
                _ => layout.bounds(),
            } + translation,
            place: self.place,
            close: &self.close,
            stays: self.stays,
        })))
    }
}

impl<'a, M: Clone + 'a> From<Popup<'a, M>> for Element<'a, M> {
    fn from(popup: Popup<'a, M>) -> Self {
        Element::new(popup)
    }
}

struct Open<'a, 'b, M> {
    popup: &'b mut Element<'a, M>,
    tree: &'b mut Tree,
    /// What it belongs to, in the window.
    anchor: Rectangle,
    place: Place,
    close: &'b M,
    stays: bool,
}

/// Kept free between the popup and its anchor or the edge of the window.
const GAP: f32 = 4.0;
const MARGIN: f32 = 8.0;

impl<M: Clone> overlay::Overlay<M, Theme, Renderer> for Open<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, window: Size) -> layout::Node {
        let room = Size::new(
            (window.width - 2.0 * MARGIN).max(0.0),
            (window.height - 2.0 * MARGIN).max(0.0),
        );
        let limits = layout::Limits::new(Size::ZERO, room);
        let popup = self.popup.as_widget_mut();
        let node = popup.layout(self.tree, renderer, &limits);
        let size = node.size();
        let (anchor, gap) = match self.place {
            Place::Pointer => (self.anchor, 0.0),
            _ => (self.anchor, GAP),
        };
        let x = match self.place {
            Place::End => anchor.x + anchor.width - size.width,
            _ => anchor.x,
        };
        let below = anchor.y + anchor.height + gap;
        let above = anchor.y - gap - size.height;
        let y = if below + size.height > window.height - MARGIN && above >= MARGIN {
            above
        } else {
            below
        };
        let within = |at: f32, size: f32, room: f32| at.min(room - MARGIN - size).max(MARGIN);
        node.move_to(Point::new(
            within(x, size.width, window.width),
            within(y, size.height, window.height),
        ))
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let popup = self.popup.as_widget_mut();
        popup.operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let quiet = shell.is_empty();
        self.popup.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
        // Something was chosen
        if quiet && !self.stays && !shell.is_empty() {
            shell.publish(self.close.clone());
            return;
        }
        if shell.is_event_captured() {
            return;
        }
        let leave = match event {
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
            | Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                !cursor.is_over(layout.bounds())
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                *key == keyboard::Key::Named(key::Named::Escape)
            }
            _ => false,
        };
        if leave {
            shell.publish(self.close.clone());
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        self.popup
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &bounds, renderer)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let bounds = Rectangle::with_size(Size::INFINITE);
        self.popup
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, M, Theme, Renderer>> {
        let popup = self.popup.as_widget_mut();
        popup.overlay(self.tree, layout, renderer, &layout.bounds(), Vector::ZERO)
    }
}
