//! What a list and a tree share while people move their rows: a pointer that
//! holds a row, scrolling near the edges, and a voice for announcements.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Div, Hitbox, HitboxBehavior, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, SharedString,
    TouchDragEvent, TouchPhase, Window, accesskit::Live, canvas, div, prelude::*,
};
use leno::behavior::{
    auto_scroll::{AutoScroll, Inset, Scroller},
    drag::{THRESHOLD, threshold},
    reorder::Key,
    roving::Orientation,
};

use crate::scroll_area::ScrollArea;

pub(crate) fn pair(at: Point<Pixels>) -> leno::Point {
    [at.x.as_f32(), at.y.as_f32()]
}

pub(crate) fn rect(bounds: Bounds<Pixels>) -> leno::Rect {
    let [x, y] = pair(bounds.origin);
    [
        x,
        y,
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    ]
}

pub(crate) fn key(name: &str) -> Key {
    match name {
        "space" => Key::Space,
        "enter" => Key::Enter,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "escape" => Key::Escape,
        "tab" => Key::Tab,
        _ => Key::Other,
    }
}

/// What a held pointer did. A press that never moves reports nothing.
pub(crate) enum Drag {
    /// The press at this point became a drag of this row.
    Start(String, Point<Pixels>),
    Move(Point<Pixels>),
    Drop,
    Cancel,
}

pub(crate) type Send = Rc<dyn Fn(Drag, &mut Window, &mut App)>;

struct Press {
    key: String,
    from: Point<Pixels>,
    at: Point<Pixels>,
    live: bool,
}

/// The row under a pressed pointer.
#[derive(Clone, Default)]
pub(crate) struct Hold(Rc<RefCell<Option<Press>>>);

impl Hold {
    fn press(&self, key: &str, at: Point<Pixels>) {
        self.0.replace(Some(Press {
            key: key.to_owned(),
            from: at,
            at,
            live: false,
        }));
    }

    /// The pointer of a drag.
    pub fn at(&self) -> Option<Point<Pixels>> {
        let press = self.0.borrow();
        press
            .as_ref()
            .filter(|press| press.live)
            .map(|press| press.at)
    }

    pub fn end(&self) {
        self.0.take();
    }

    /// Let a mouse drag the row `key` by `element`.
    pub fn mouse<E: InteractiveElement>(&self, element: E, key: &str) -> E {
        let (hold, key) = (self.clone(), key.to_owned());
        element.on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, _| {
                if !window.default_prevented() {
                    hold.press(&key, event.position);
                }
            },
        )
    }

    /// Let a finger drag the row `key` by `element` too. The finger then no
    /// longer scrolls from there.
    pub fn handle(&self, element: Div, key: &str) -> Div {
        let (hold, key) = (self.clone(), key.to_owned());
        let place = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            window.set_cursor_style(CursorStyle::OpenHand, &hitbox);
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                // A touch may follow a key, which leaves nothing hovered.
                if phase == DispatchPhase::Bubble
                    && event.phase == TouchPhase::Started
                    && hitbox.should_handle_scroll(window)
                {
                    hold.press(&key, event.start_position);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        };
        let element = element.child(canvas(place, listen).absolute().inset_0().size_full());
        element.relative()
    }

    /// Follow the pointer anywhere, including outside the window. Call this
    /// after the rows are painted, so that they see a release before the end
    /// of a drag hides it from them.
    pub fn follow(&self, send: &Send, window: &mut Window) {
        if self.at().is_some() {
            window.set_window_cursor_style(CursorStyle::ClosedHand);
        }
        window.on_mouse_event({
            let (hold, send) = (self.clone(), send.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                if event.dragging() {
                    hold.moved(event.position, &send, window, cx);
                } else {
                    hold.release(&send, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (hold, send) = (self.clone(), send.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                if hold.at().is_some() {
                    hold.moved(event.position, &send, window, cx);
                    // The press was a drag, so nothing below it is clicked.
                    cx.stop_propagation();
                }
                hold.release(&send, window, cx);
            }
        });
        let (hold, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => hold.moved(event.position, &send, window, cx),
                TouchPhase::Ended => hold.release(&send, window, cx),
                TouchPhase::Cancelled => {
                    if hold.0.take().is_some_and(|press| press.live) {
                        send(Drag::Cancel, window, cx);
                    }
                }
            }
        });
    }

    fn moved(&self, to: Point<Pixels>, send: &Send, window: &mut Window, cx: &mut App) {
        let started = {
            let mut press = self.0.borrow_mut();
            let Some(press) = press.as_mut() else {
                return;
            };
            press.at = to;
            if !press.live && !threshold(pair(press.from), pair(to), THRESHOLD) {
                return;
            }
            let first = !std::mem::replace(&mut press.live, true);
            first.then(|| (press.key.clone(), press.from))
        };
        if let Some((key, from)) = started {
            send(Drag::Start(key, from), window, cx);
        }
        send(Drag::Move(to), window, cx);
    }

    fn release(&self, send: &Send, window: &mut Window, cx: &mut App) {
        if self.0.take().is_some_and(|press| press.live) {
            send(Drag::Drop, window, cx);
        }
    }
}

/// Scroll while a drag is held near an edge. Returns whether the rows moved.
pub(crate) fn pull(
    scroll: &mut AutoScroll<()>,
    area: &ScrollArea,
    orientation: Orientation,
    at: Point<Pixels>,
) -> bool {
    let bounds = area.handle().bounds();
    let [left, top, width, height] = rect(bounds);
    let [mut x, mut y] = pair(at);
    let (offset, reach) = (area.offset(orientation), area.bar(orientation).reach());
    // A pointer beside the rows still pulls them along.
    let (offset, limit) = match orientation {
        Orientation::Vertical => {
            x = x.clamp(left, left + width.max(0.));
            ([0., offset], [0., reach])
        }
        Orientation::Horizontal => {
            y = y.clamp(top, top + height.max(0.));
            ([offset, 0.], [reach, 0.])
        }
    };
    scroll.update([x, y]);
    let view = Scroller {
        key: (),
        parent: None,
        bounds: [left, top, width, height],
        inset: Inset::default(),
        offset,
        limit,
    };
    let steps = scroll.tick(Some(&()), &[view]);
    let Some(step) = steps.first() else {
        return false;
    };
    let to = match orientation {
        Orientation::Vertical => offset[1] + step.by[1],
        Orientation::Horizontal => offset[0] + step.by[0],
    };
    area.set_offset(orientation, to);
    true
}

/// Text that a screen reader speaks at once.
#[derive(Default)]
pub(crate) struct Voice {
    said: RefCell<Option<SharedString>>,
    serial: Cell<u64>,
}

impl Voice {
    pub fn say(&self, words: String) {
        self.said.replace(Some(words.into()));
        // Another node, so that the same words are spoken again.
        self.serial.set(self.serial.get() + 1);
    }

    pub fn node(&self) -> Option<impl IntoElement + use<>> {
        let words = self.said.borrow().clone()?;
        Some(
            div()
                .id(("announcement", self.serial.get()))
                .absolute()
                .role(Role::Alert)
                .aria_label(words.clone())
                .aria_value(words)
                .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Assertive)),
        )
    }
}
