use super::{Access, Editor, layout::Caret};
use gpui::{
    Context, Entity, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollEvent, Task, Window,
};
use std::time::Duration;

/// An active selection drag. The task keeps scrolling while the pointer rests past an edge.
pub(super) struct Drag {
    position: Point<Pixels>,
    scroll: Option<Task<()>>,
}

impl Editor {
    pub(super) fn pointer_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.access == Access::Disabled {
            return;
        }
        self.focus.focus(window, cx);
        if self.access == Access::Editable {
            window.request_virtual_keyboard();
        }
        let caret = self.layout.as_ref().map_or_else(Caret::default, |layout| {
            layout.hit(&self.document, event.position)
        });
        self.drag = Some(Drag {
            position: event.position,
            scroll: None,
        });
        let masked = self.is_masked();
        let token = self
            .layout
            .as_ref()
            .and_then(|layout| layout.token_at(event.position));
        self.edit(window, cx, |doc| {
            doc.commit();
            match event.click_count {
                0 | 1 => doc.move_to(caret.index, event.modifiers.shift),
                2 if !masked => {
                    if let Some(token) = token {
                        doc.select(token);
                        return;
                    }
                    // The index past a wrapped row belongs to the word on the next row.
                    let inside = caret.index.saturating_sub(usize::from(caret.upstream));
                    doc.select(doc.word_at(doc.snap(inside)));
                }
                _ => doc.select(doc.paragraph_at(caret.index)),
            }
        });
        self.upstream = caret.upstream && event.click_count < 2;
        cx.stop_propagation();
    }

    fn drag_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = &self.layout else {
            return;
        };
        let viewport = layout.viewport;
        let outside = self.document.is_multiline()
            && (position.y < viewport.top() || position.y > viewport.bottom());
        let caret = layout.hit(&self.document, position);
        if let Some(drag) = &mut self.drag {
            drag.position = position;
            if !outside {
                drag.scroll = None;
            } else if drag.scroll.is_none() {
                drag.scroll = Some(Self::autoscroll(window, cx));
            }
        }
        if caret != self.caret() {
            self.move_to(caret, true, window, cx);
        }
    }

    fn autoscroll(window: &Window, cx: &Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |editor, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let tick = editor.update_in(cx, |this, window, cx| {
                    if let Some(position) = this.drag.as_ref().map(|drag| drag.position) {
                        this.drag_to(position, window, cx);
                    }
                });
                if tick.is_err() {
                    break;
                }
            }
        })
    }

    pub(super) fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(layout) = &mut self.layout else {
            return;
        };
        let delta = event.delta.pixel_delta(layout.row_height).y;
        if layout.scroll_to(layout.scroll.y - delta) {
            cx.notify();
            cx.stop_propagation();
        }
    }
}

pub(super) fn capture_drag(editor: &Entity<Editor>, window: &mut Window) {
    let drag = editor.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.capture() && drag.read(cx).drag.is_some() {
            drag.update(cx, |editor, cx| {
                if event.dragging() {
                    editor.drag_to(event.position, window, cx);
                } else {
                    editor.drag = None;
                }
            });
        }
    });
    let release = editor.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.capture() && event.button == MouseButton::Left && release.read(cx).drag.is_some() {
            release.update(cx, |editor, _| editor.drag = None);
        }
    });
}
