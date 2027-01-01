//! What everything that people drag shares: a pointer that holds something and
//! goes anywhere, a finger that rests, and scrolling near the edges.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Div, Hitbox, HitboxBehavior, LongPressEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, TouchDragEvent,
    TouchPhase, Window, canvas, prelude::*,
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

/// What the pointer does after a press, wherever it is.
pub(crate) enum Pointer {
    Move(Point<Pixels>),
    Up(Point<Pixels>),
    /// It was let go where the window could not hear it.
    Lost,
    Cancel,
}

/// Follow the mouse, or a finger that rested, anywhere, including outside the
/// window.
pub(crate) fn follow(window: &mut Window, hear: impl Fn(Pointer, &mut Window, &mut App) + 'static) {
    let hear = Rc::new(hear);
    let moved = hear.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            let pointer = if event.dragging() {
                Pointer::Move(event.position)
            } else {
                Pointer::Lost
            };
            moved(pointer, window, cx);
        }
    });
    let up = hear.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
            up(Pointer::Up(event.position), window, cx);
        }
    });
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        let pointer = match event.phase {
            TouchPhase::Started => return,
            TouchPhase::Moved => Pointer::Move(event.position),
            TouchPhase::Ended => Pointer::Up(event.position),
            TouchPhase::Cancelled => Pointer::Cancel,
        };
        hear(pointer, window, cx);
    });
}

/// Take a finger that rests on a hitbox. One that moves before that scrolls.
pub(crate) fn rest(
    hitbox: Hitbox,
    window: &mut Window,
    start: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
) {
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        // A touch may follow a key, which leaves nothing hovered.
        if phase == DispatchPhase::Bubble
            && event.phase == TouchPhase::Started
            && !window.default_prevented()
            && hitbox.should_handle_scroll(window)
        {
            start(event.start_position, window, cx);
            window.prevent_default();
            cx.stop_propagation();
        }
    });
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

    /// Let a mouse drag the row `key` by the whole `element`, and a finger that
    /// rests on it.
    pub fn whole<E: InteractiveElement + ParentElement>(
        &self,
        element: E,
        key: &str,
        send: &Send,
    ) -> E {
        let (hold, name, send) = (self.clone(), key.to_owned(), send.clone());
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            rest(hitbox, window, move |at, window, cx| {
                hold.press(&name, at);
                hold.start(&send, window, cx);
            });
        };
        let listen = canvas(place, listen).absolute().inset_0().size_full();
        self.mouse(element, key).child(listen)
    }

    /// Let a finger drag the row `key` by `element` too. The finger then no
    /// longer scrolls from there.
    pub fn handle(&self, element: Div, key: &str) -> Div {
        let (hold, key) = (self.clone(), key.to_owned());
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
        let (hold, told) = (self.clone(), send.clone());
        follow(window, move |pointer, window, cx| match pointer {
            Pointer::Move(at) => hold.moved(at, &told, window, cx),
            Pointer::Up(at) => {
                if hold.at().is_some() {
                    hold.moved(at, &told, window, cx);
                    // The press was a drag, so nothing below it is clicked.
                    cx.stop_propagation();
                }
                hold.release(&told, window, cx);
            }
            Pointer::Lost => hold.release(&told, window, cx),
            Pointer::Cancel => hold.cancel(&told, window, cx),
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
                TouchPhase::Cancelled => hold.cancel(&send, window, cx),
            }
        });
    }

    fn moved(&self, to: Point<Pixels>, send: &Send, window: &mut Window, cx: &mut App) {
        {
            let mut press = self.0.borrow_mut();
            let Some(press) = press.as_mut() else {
                return;
            };
            press.at = to;
            if !press.live && !threshold(pair(press.from), pair(to), THRESHOLD) {
                return;
            }
        }
        self.start(send, window, cx);
        send(Drag::Move(to), window, cx);
    }

    /// Pick the pressed row up, unless it already is.
    fn start(&self, send: &Send, window: &mut Window, cx: &mut App) {
        let started = {
            let mut press = self.0.borrow_mut();
            let press = press.as_mut().filter(|press| !press.live);
            press.map(|press| {
                press.live = true;
                (press.key.clone(), press.from)
            })
        };
        if let Some((key, from)) = started {
            send(Drag::Start(key, from), window, cx);
        }
    }

    fn release(&self, send: &Send, window: &mut Window, cx: &mut App) {
        if self.0.take().is_some_and(|press| press.live) {
            send(Drag::Drop, window, cx);
        }
    }

    fn cancel(&self, send: &Send, window: &mut Window, cx: &mut App) {
        if self.0.take().is_some_and(|press| press.live) {
            send(Drag::Cancel, window, cx);
        }
    }
}

fn place(bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) -> Hitbox {
    window.insert_hitbox(bounds, HitboxBehavior::Normal)
}

/// A scroll area for [`AutoScroll`], in the window.
pub(crate) fn scroller<K>(key: K, parent: Option<K>, area: &ScrollArea) -> Scroller<K> {
    Scroller {
        key,
        parent,
        bounds: rect(area.handle().bounds()),
        inset: Inset::default(),
        offset: [
            area.offset(Orientation::Horizontal),
            area.offset(Orientation::Vertical),
        ],
        limit: [
            area.bar(Orientation::Horizontal).reach(),
            area.bar(Orientation::Vertical).reach(),
        ],
    }
}

/// Carry out a step of [`AutoScroll`].
pub(crate) fn scroll(area: &ScrollArea, by: leno::Point) {
    for (orientation, by) in [Orientation::Horizontal, Orientation::Vertical]
        .into_iter()
        .zip(by)
    {
        if by != 0. {
            area.set_offset(orientation, area.offset(orientation) + by);
        }
    }
}

/// Scroll while a drag is held near an edge. Returns whether the rows moved.
pub(crate) fn pull(
    steps: &mut AutoScroll<()>,
    area: &ScrollArea,
    orientation: Orientation,
    at: Point<Pixels>,
) -> bool {
    let mut view = scroller((), None, area);
    let [left, top, width, height] = view.bounds;
    let [mut x, mut y] = pair(at);
    // A pointer beside the rows still pulls them along.
    match orientation {
        Orientation::Vertical => {
            x = x.clamp(left, left + width.max(0.));
            view.limit[0] = 0.;
        }
        Orientation::Horizontal => {
            y = y.clamp(top, top + height.max(0.));
            view.limit[1] = 0.;
        }
    }
    steps.update([x, y]);
    let steps = steps.tick(Some(&()), &[view]);
    let Some(step) = steps.first() else {
        return false;
    };
    scroll(area, step.by);
    true
}
