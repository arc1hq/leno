//! Gives a field the height of its text.

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Style, Window, div, prelude::*, px, relative, size,
};

use super::{
    Editor,
    layout::{self, Layout, Look},
};

/// The text in a box as tall as the text. It shrinks to fit the element around it,
/// and scrolls then.
pub(super) fn grown(editor: Entity<Editor>, look: Look) -> impl IntoElement {
    let text = layout::canvas(editor.clone(), look.clone());
    div()
        .relative()
        .w_full()
        .min_h(px(0.))
        .flex_shrink(1.)
        .child(Room { editor, look })
        .child(div().absolute().inset_0().child(text))
}

/// Takes the room that the text needs, and draws nothing.
struct Room {
    editor: Entity<Editor>,
    look: Look,
}

impl Element for Room {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let (editor, look, font) = (self.editor.clone(), self.look.clone(), window.text_style());
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let id = window.request_measured_layout(style, move |known, free, window, cx| {
            let width = known.width.unwrap_or(match free.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent => px(0.),
                AvailableSpace::MaxContent => window.viewport_size().width,
            });
            let height = Layout::measure(editor.read(cx), width, &look, &font, window);
            size(width, height)
        });
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
