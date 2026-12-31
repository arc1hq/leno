use std::cell::Cell;

use rune::{AnyPressHandler, El, OverlayTarget, PointerEvent, Transition, Tx, el};

const TARGET: OverlayTarget = OverlayTarget::new("leno-overlays");

thread_local! {
    static LISTED: Cell<Option<[u64; 3]>> = const { Cell::new(None) };
}

pub fn root(element: El) -> El {
    element.overlay_target(TARGET)
}

pub fn mount(owner: El, surface: El) -> El {
    owner.portal(TARGET, surface)
}

pub(crate) fn surface(id: &str, content: El) -> El {
    mount(owner(id), content)
}

fn owner(id: &str) -> El {
    el().key(format!("{id}:portal"))
        .absolute(0.0, 0.0)
        .size(0.0, 0.0)
}

/// [`surface`] for content that enters and leaves by `transition`, with
/// nothing of its own around it.
pub(crate) fn moving(id: &str, content: El, transition: Transition) -> El {
    mount(owner(id).transition(around(transition)), content)
}

/// The transition of an element that only holds what moves by `transition`. A
/// new element would fade in otherwise, whatever its content does.
pub(crate) fn around(transition: Transition) -> Transition {
    Transition::identity()
        .springs(transition.springs)
        .fade_last(0.01)
}

/// Remember a press that lands on this list. Observers above run first, so a
/// panel that owns the list can tell the press from one outside. Hover says
/// this for a mouse and nothing for touch.
pub(crate) fn listed(list: El) -> El {
    list.on_any_press_handler(AnyPressHandler::any(|_, p: PointerEvent, tx: &mut Tx| {
        if inside(p) {
            LISTED.set(Some(mark(p, tx)));
        }
        tx.live_only();
    }))
}

pub(crate) fn on_list(p: PointerEvent, tx: &Tx) -> bool {
    LISTED.get() == Some(mark(p, tx))
}

pub(crate) fn inside(p: PointerEvent) -> bool {
    p.x >= 0.0 && p.y >= 0.0 && p.x <= p.w && p.y <= p.h
}

fn mark(p: PointerEvent, tx: &Tx) -> [u64; 3] {
    [
        f64::from(p.window_x).to_bits(),
        f64::from(p.window_y).to_bits(),
        tx.clock().to_bits(),
    ]
}
