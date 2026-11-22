use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::mouse;
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{Element, Event, Length, Rectangle, Size};
use std::cell::RefCell;
use std::rc::Rc;

type CachedElement<Message, Theme, Renderer> =
    Rc<RefCell<Element<'static, Message, Theme, Renderer>>>;

struct CachedState<Message, Theme, Renderer> {
    rev: u64,
    element: CachedElement<Message, Theme, Renderer>,
}

/// Caches an [`Element<'static, ...>`] subtree across frames as long as `rev`
/// remains unchanged, skipping `view()` reconstruction and widget-tree diffing.
pub struct CachedView<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    rev: u64,
    build: Box<dyn Fn() -> Element<'static, Message, Theme, Renderer> + 'a>,
    element: RefCell<Option<CachedElement<Message, Theme, Renderer>>>,
}

impl<'a, Message, Theme, Renderer> CachedView<'a, Message, Theme, Renderer> {
    /// Creates a new [`CachedView`] keyed by `rev`.
    pub fn new(
        rev: u64,
        build: impl Fn() -> Element<'static, Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            rev,
            build: Box::new(build),
            element: RefCell::new(None),
        }
    }

    fn with_element<T>(
        &self,
        f: impl FnOnce(&Element<'static, Message, Theme, Renderer>) -> T,
    ) -> T {
        let cell = self.element.borrow();
        let rc = cell.as_ref().expect("CachedView element initialized");
        let elem = rc.borrow();
        f(&elem)
    }

    fn with_element_mut<T>(
        &self,
        f: impl FnOnce(&mut Element<'static, Message, Theme, Renderer>) -> T,
    ) -> T {
        let cell = self.element.borrow();
        let rc = cell.as_ref().expect("CachedView element initialized");
        let mut elem = rc.borrow_mut();
        f(&mut elem)
    }
}

/// Wraps a subtree builder in [`CachedView`], rebuilding only when `rev` changes.
pub fn cached_view<'a, Message, Theme, Renderer>(
    rev: u64,
    build: impl Fn() -> Element<'static, Message, Theme, Renderer> + 'a,
) -> CachedView<'a, Message, Theme, Renderer> {
    CachedView::new(rev, build)
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for CachedView<'_, Message, Theme, Renderer>
where
    Message: 'static,
    Theme: 'static,
    Renderer: renderer::Renderer + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<CachedState<Message, Theme, Renderer>>()
    }

    fn state(&self) -> tree::State {
        let element = Rc::new(RefCell::new((self.build)()));
        *self.element.borrow_mut() = Some(element.clone());
        tree::State::new(CachedState {
            rev: self.rev,
            element,
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.with_element(|element| vec![Tree::new(element.as_widget())])
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree
            .state
            .downcast_mut::<CachedState<Message, Theme, Renderer>>();
        if state.rev != self.rev {
            state.rev = self.rev;
            *state.element.borrow_mut() = (self.build)();
            let elem = state.element.borrow();
            elem.as_widget().diff(&mut tree.children[0]);
        }
        *self.element.borrow_mut() = Some(state.element.clone());
    }

    fn size(&self) -> Size<Length> {
        self.with_element(|element| element.as_widget().size())
    }

    fn size_hint(&self) -> Size<Length> {
        Size {
            width: Length::Shrink,
            height: Length::Shrink,
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        self.with_element_mut(|element| {
            element
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.with_element_mut(|element| {
            element
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.with_element_mut(|element| {
            element.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.with_element(|element| {
            element.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        })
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
        self.with_element(|element| {
            element.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        });
    }
}

impl<'a, Message, Theme, Renderer> From<CachedView<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'static,
    Theme: 'static,
    Renderer: renderer::Renderer + 'static,
{
    fn from(cached: CachedView<'a, Message, Theme, Renderer>) -> Self {
        Self::new(cached)
    }
}
