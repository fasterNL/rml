//! Things of equal width in rows. All of a row are as high as the highest, which
//! the rows of iced cannot do.

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

use super::Element;
use crate::gui::theme::Ui;

struct Tiles<'a, M> {
    columns: usize,
    gap: f32,
    children: Vec<Element<'a, M>>,
}

/// `children` in so many columns. They must not have the height `Fill`.
pub fn tiles<'a, M: 'a>(
    ui: &Ui,
    columns: usize,
    children: impl IntoIterator<Item = Element<'a, M>>,
) -> Element<'a, M> {
    Element::new(Tiles {
        columns: columns.max(1),
        gap: ui.size.gap,
        children: children.into_iter().collect(),
    })
}

impl<M> Widget<M, Theme, Renderer> for Tiles<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let whole = limits.max().width;
        let gaps = self.gap * (self.columns - 1) as f32;
        let width = ((whole - gaps) / self.columns as f32).floor().max(0.0);
        let mut nodes = Vec::with_capacity(self.children.len());
        let mut y = 0.0;
        let rows = self.children.chunks_mut(self.columns);
        for (row, trees) in rows.zip(tree.children.chunks_mut(self.columns)) {
            let mut lay = |least: f32, most: f32| -> Vec<layout::Node> {
                let limits = layout::Limits::new(Size::new(width, least), Size::new(width, most));
                let children = row.iter_mut().zip(trees.iter_mut());
                children
                    .map(|(child, tree)| child.as_widget_mut().layout(tree, renderer, &limits))
                    .collect()
            };
            let free = lay(0.0, f32::INFINITY);
            let height = free.iter().map(|n| n.size().height).fold(0.0, f32::max);
            let row = lay(height, height).into_iter().enumerate();
            nodes.extend(row.map(|(column, node)| {
                node.move_to(Point::new(column as f32 * (width + self.gap), y))
            }));
            y += height + self.gap;
        }
        layout::Node::with_children(Size::new(whole, (y - self.gap).max(0.0)), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            let children = self.children.iter_mut().zip(&mut tree.children);
            for ((child, tree), layout) in children.zip(layout.children()) {
                child
                    .as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        });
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
        let children = self.children.iter_mut().zip(&mut tree.children);
        for ((child, tree), layout) in children.zip(layout.children()) {
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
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
        let children = self.children.iter().zip(&tree.children);
        children
            .zip(layout.children())
            .map(|((child, tree), layout)| {
                let child = child.as_widget();
                child.mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        let children = self.children.iter().zip(&tree.children);
        for ((child, tree), layout) in children.zip(layout.children()) {
            if layout.bounds().intersects(viewport) {
                child
                    .as_widget()
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
