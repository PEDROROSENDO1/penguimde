use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{Element, Event, Length, Point, Rectangle, Size, Transformation, Vector};

/// A zero-layout-shift GPU transform wrapper for fluid Apple-grade UI animations.
///
/// Applies centered scaling, sub-pixel translation, optional viewport clipping,
/// and interaction gating purely during rendering (`draw`), leaving layout bounds
/// completely static so child text and icons never reflow or jitter mid-transition.
pub struct MotionBox<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    scale: f32,
    offset: Vector,
    anchor_x: f32,
    anchor_y: f32,
    clip: bool,
    interactive: bool,
}

impl<'a, Message, Theme, Renderer> MotionBox<'a, Message, Theme, Renderer> {
    /// Creates a new [`MotionBox`] wrapping `content` at identity transform.
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>) -> Self {
        Self {
            content: content.into(),
            scale: 1.0,
            offset: Vector::ZERO,
            anchor_x: 0.5,
            anchor_y: 0.5,
            clip: false,
            interactive: true,
        }
    }

    /// Sets the uniform scale factor around the configured anchor point.
    #[must_use]
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.01);
        self
    }

    /// Sets the translation offset in logical pixels.
    #[must_use]
    pub fn offset(mut self, offset: Vector) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the normalized scale pivot (`0.0..=1.0`, default `(0.5, 0.5)` center).
    #[must_use]
    pub fn anchor(mut self, x: f32, y: f32) -> Self {
        self.anchor_x = x.clamp(0.0, 1.0);
        self.anchor_y = y.clamp(0.0, 1.0);
        self
    }

    /// Clips the transformed child to this widget's layout bounds.
    #[must_use]
    pub fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }

    /// Controls whether pointer/touch events reach the wrapped content (e.g., disabled while closing).
    #[must_use]
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    #[inline]
    fn is_identity(&self) -> bool {
        (self.scale - 1.0).abs() < 0.0005
            && self.offset.x.abs() < 0.05
            && self.offset.y.abs() < 0.05
    }

    #[inline]
    fn transform_for(&self, bounds: Rectangle) -> Transformation {
        let px = bounds.x + bounds.width * self.anchor_x;
        let py = bounds.y + bounds.height * self.anchor_y;
        Transformation::translate(px + self.offset.x, py + self.offset.y)
            * Transformation::scale(self.scale)
            * Transformation::translate(-px, -py)
    }

    #[inline]
    fn map_cursor(&self, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Cursor {
        if self.is_identity() {
            return cursor;
        }
        let Some(pos) = cursor.position() else {
            return cursor;
        };
        let px = bounds.x + bounds.width * self.anchor_x;
        let py = bounds.y + bounds.height * self.anchor_y;
        let inv_scale = 1.0 / self.scale.max(0.01);
        let mapped = Point::new(
            (pos.x - px - self.offset.x) * inv_scale + px,
            (pos.y - py - self.offset.y) * inv_scale + py,
        );
        mouse::Cursor::Available(mapped)
    }
}

/// Wraps `content` in a [`MotionBox`] for GPU scale/translation transitions.
pub fn motion_box<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> MotionBox<'a, Message, Theme, Renderer> {
    MotionBox::new(content)
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for MotionBox<'_, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if !self.interactive && matches!(event, Event::Mouse(_) | Event::Touch(_)) {
            return;
        }
        let mapped_cursor = self.map_cursor(layout.bounds(), cursor);
        self.content.as_widget_mut().update(
            tree,
            event,
            layout,
            mapped_cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if !self.interactive {
            return mouse::Interaction::None;
        }
        let mapped_cursor = self.map_cursor(layout.bounds(), cursor);
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, mapped_cursor, viewport, renderer)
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
        let bounds = layout.bounds();
        let mapped_cursor = self.map_cursor(bounds, cursor);
        let draw_inner = |renderer: &mut Renderer| {
            if self.is_identity() {
                self.content.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    style,
                    layout,
                    mapped_cursor,
                    viewport,
                );
            } else {
                let transform = self.transform_for(bounds);
                renderer.with_transformation(transform, |renderer| {
                    self.content.as_widget().draw(
                        tree,
                        renderer,
                        theme,
                        style,
                        layout,
                        mapped_cursor,
                        viewport,
                    );
                });
            }
        };

        if self.clip {
            renderer.with_layer(bounds, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            tree,
            layout,
            renderer,
            viewport,
            translation + self.offset,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<MotionBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(motion: MotionBox<'a, Message, Theme, Renderer>) -> Self {
        Self::new(motion)
    }
}
