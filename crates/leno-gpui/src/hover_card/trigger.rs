//! The element that watches one trigger and draws its card.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, DispatchPhase, Element, ElementId, FocusHandle,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, KeyDownEvent, LayoutId, Modifiers,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, Pixels, Point, Role, SharedString,
    Subscription, Window, canvas, div, prelude::*,
};
use leno::{
    Reason,
    pattern::card::{DELAYS, Input},
};

use super::{HoverCard, State, Surface, spot};
use crate::{cover::is_covered, panels::attached, scope::Scope};

/// Above every popup, whose layers count up from 1, and below the menus at 100.
const LAYER: usize = 99;

/// What a trigger remembers between frames. GPUI drops it on unmount.
pub(super) struct Slot {
    card: Weak<State>,
    key: SharedString,
    scope: FocusHandle,
    over: Cell<bool>,
    active: Cell<bool>,
    /// The window became active in the latest frame.
    resumed: Cell<bool>,
    focus: RefCell<Vec<Subscription>>,
}

impl Slot {
    fn new(card: &HoverCard, key: &SharedString, window: &mut Window, cx: &mut App) -> Rc<Self> {
        card.0.card.borrow_mut().register(key.clone(), ());
        let slot = Rc::new(Self {
            card: Rc::downgrade(&card.0),
            key: key.clone(),
            scope: cx.focus_handle(),
            over: Cell::default(),
            active: Cell::new(window.is_window_active()),
            resumed: Cell::default(),
            focus: RefCell::default(),
        });
        let later = |slot: &Rc<Self>, run: fn(&Self, &mut Window, &mut App)| {
            let slot = Rc::downgrade(slot);
            move |window: &mut Window, cx: &mut App| {
                // Focus listeners run inside a draw, where a refresh is lost.
                let slot = slot.clone();
                window.defer(cx, move |window, cx| {
                    if let Some(slot) = slot.upgrade() {
                        run(&slot, window, cx);
                    }
                });
            }
        };
        let enter = later(&slot, Self::focused);
        let leave = later(&slot, Self::blurred);
        let (into, out) = (
            later(&slot, Self::card_focus),
            later(&slot, Self::card_focus),
        );
        slot.focus.replace(vec![
            window.on_focus_in(&slot.scope, cx, enter),
            window.on_focus_out(&slot.scope, cx, move |_, window, cx| leave(window, cx)),
            window.on_focus_in(&card.0.scope, cx, into),
            window.on_focus_out(&card.0.scope, cx, move |_, window, cx| out(window, cx)),
        ]);
        slot
    }

    fn card(&self) -> Option<HoverCard> {
        self.card.upgrade().map(HoverCard)
    }

    fn send(&self, input: Input<SharedString>, window: &mut Window, cx: &mut App) {
        if let Some(card) = self.card() {
            card.send(input, window, cx);
        }
    }

    fn focused(&self, window: &mut Window, cx: &mut App) {
        if window.last_input_was_keyboard()
            && window.is_window_active()
            && !self.resumed.get()
            && self.scope.contains_focused(window, cx)
        {
            self.send(Input::Focus(self.key.clone(), DELAYS), window, cx);
        }
    }

    fn blurred(&self, window: &mut Window, cx: &mut App) {
        self.send(Input::Blur(self.key.clone()), window, cx);
    }

    fn card_focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(card) = self.card().filter(|card| card.shows(&self.key)) {
            card.reach(None, window, cx);
        }
    }

    fn pointer(&self, inside: bool, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(card) = self.card() else {
            return;
        };
        match (self.over.replace(inside), inside) {
            (false, true) => {
                card.send(Input::Enter(self.key.clone(), DELAYS), window, cx);
                card.send(Input::Move(spot(at)), window, cx);
            }
            (true, false) => {
                card.send(Input::Move(spot(at)), window, cx);
                card.send(Input::Leave(self.key.clone()), window, cx);
            }
            (true, true) => card.send(Input::Move(spot(at)), window, cx),
            (false, false) if card.shows(&self.key) => {
                card.send(Input::Move(spot(at)), window, cx);
            }
            (false, false) => {}
        }
    }

    /// React to what changed without an event: the window's activation, and
    /// the trigger moving or being covered under a still pointer.
    fn sync(self: &Rc<Self>, hitbox: &Hitbox, window: &mut Window, cx: &mut App) {
        let active = window.is_window_active();
        let was = self.active.replace(active);
        self.resumed.set(active && !was);
        let lost = was && !active;
        let left = self.over.get() && !hitbox.id.should_handle_scroll(window);
        if !lost && !left {
            return;
        }
        if left {
            self.over.set(false);
        }
        let slot = self.clone();
        window.defer(cx, move |window, cx| {
            if left {
                slot.send(Input::Leave(slot.key.clone()), window, cx);
            }
            if lost && let Some(card) = slot.card() {
                card.close(Reason::FocusOut, window, cx);
            }
        });
    }

    fn listen(self: &Rc<Self>, hitbox: &Hitbox, window: &mut Window) {
        window.on_mouse_event({
            let (slot, hitbox) = (self.clone(), hitbox.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let inside = hitbox.is_hovered(window)
                        && (slot.over.get() || event.pressed_button.is_none())
                        && !slot.covered(event.position);
                    slot.pointer(inside, event.position, window, cx);
                }
            }
        });
        let slot = self.clone();
        window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && slot.over.get() {
                slot.pointer(false, event.position, window, cx);
            }
        });
    }

    /// Whether the pointer is on another trigger's card that overlaps this one.
    fn covered(&self, at: Point<Pixels>) -> bool {
        self.card().is_some_and(|card| {
            card.is_open() && !card.shows(&self.key) && card.0.bounds.get().contains(&at)
        })
    }

    /// Close on a press elsewhere, and let Tab reach what the card holds.
    fn listen_open(self: &Rc<Self>, bounds: Bounds<Pixels>, window: &mut Window) {
        let slot = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let Some(card) = slot.card().filter(|_| phase == DispatchPhase::Capture) else {
                return;
            };
            if card.0.bounds.get().contains(&event.position) {
                // The press may move focus into the card.
                if !card.0.scope.contains_focused(window, cx) {
                    card.0.from.replace(window.focused(cx));
                }
            } else if !bounds.contains(&event.position) && !is_covered(event.position, window, cx) {
                card.close(Reason::OutsidePress, window, cx);
            }
        });
        let slot = self.clone();
        window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if phase == DispatchPhase::Capture
                && event.keystroke.key == "tab"
                && (!modifiers.modified() || modifiers == Modifiers::shift())
                && slot.tab(modifiers.shift, window, cx)
            {
                window.prevent_default();
                cx.stop_propagation();
            }
        });
    }

    /// Place the card between its trigger and the next Tab stop.
    fn tab(&self, backwards: bool, window: &mut Window, cx: &mut App) -> bool {
        let Some(card) = self.card() else {
            return false;
        };
        let scope = &card.0.scope;
        let Some(from) = window.focused(cx) else {
            return false;
        };
        let step = if backwards {
            Window::focus_prev
        } else {
            Window::focus_next
        };
        if !scope.contains_focused(window, cx) {
            if backwards || !self.scope.contains_focused(window, cx) {
                return false;
            }
            card.0.from.replace(Some(from.clone()));
            if seek(step, true, scope, window, cx) {
                return true;
            }
            // Nothing in the card takes focus.
            from.focus(window, cx);
            return false;
        }
        step(window, cx);
        if scope.contains_focused(window, cx) {
            return true;
        }
        let origin = card.0.from.take();
        if let Some(origin) = origin {
            origin.focus(window, cx);
        }
        if !backwards {
            seek(step, false, scope, window, cx);
        }
        true
    }
}

/// Step along the Tab order until focus is inside or outside the card.
fn seek(
    step: fn(&mut Window, &mut App),
    inside: bool,
    scope: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    step(window, cx);
    let first = window.focused(cx);
    while scope.contains_focused(window, cx) != inside {
        step(window, cx);
        if window.focused(cx) == first {
            return false;
        }
    }
    true
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(card) = self.card() {
            card.unmounted(&self.key);
        }
    }
}

pub(super) struct Trigger {
    card: HoverCard,
    key: SharedString,
    control: AnyElement,
    surface: Option<(Surface, f32)>,
}

impl Trigger {
    pub fn new(
        card: &HoverCard,
        key: SharedString,
        control: AnyElement,
        surface: Option<(Surface, f32)>,
    ) -> Self {
        Self {
            card: card.clone(),
            key,
            control,
            surface,
        }
    }

    /// Watches the pointer over the card.
    fn sensor(&self) -> impl IntoElement + use<> {
        let card = self.card.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            card.0.bounds.set(bounds);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let card = self.card.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let exit = card.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let inside = hitbox.is_hovered(window);
                    card.point(inside, event.position, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    exit.0.pointed.set(false);
                    exit.reach(Some(event.position), window, cx);
                }
            });
        };
        canvas(place, listen).absolute().inset_0()
    }
}

impl Element for Trigger {
    type RequestLayoutState = ();
    type PrepaintState = Option<(Rc<Slot>, Hitbox)>;

    fn id(&self) -> Option<ElementId> {
        Some(format!("{}:{}", self.card.0.id, self.key).into())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.control.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let slot = window.with_element_state(id?, |slot: Option<Rc<Slot>>, window| {
            let slot = slot
                .filter(|slot| slot.card.as_ptr() == Rc::as_ptr(&self.card.0))
                .unwrap_or_else(|| Slot::new(&self.card, &self.key, window, cx));
            (slot.clone(), slot)
        });
        let mut triggers = self.card.0.triggers.borrow_mut();
        triggers.insert(self.key.clone(), bounds);
        drop(triggers);
        window.set_focus_handle(&slot.scope, cx);
        self.control.prepaint(window, cx);
        let open = self.card.shows(&self.key);
        if let Some((surface, opacity)) = self.surface.take() {
            let body = surface
                .body
                .role(Role::Group)
                .occlude()
                .opacity(opacity)
                .when(open, |body| body.child(self.sensor()));
            let body = Scope::new(&self.card.0.scope, body);
            // A closing card no longer takes the pointer.
            let body = div()
                .child(body)
                .when(!open, |el| el.child(div().absolute().inset_0().occlude()));
            let layer = attached(bounds, surface.edge, surface.gap).child(body);
            let mut layer = layer.into_any_element();
            let room = window.viewport_size().map(AvailableSpace::Definite);
            layer.layout_as_root(room, window, cx);
            let offset = window.element_offset();
            window.defer_draw(layer, offset, LAYER, None);
        }
        // Last, so a control that blocks the pointer does not hide it from this.
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        Some((slot, hitbox))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((slot, hitbox)) = prepaint.take() {
            slot.sync(&hitbox, window, cx);
            slot.listen(&hitbox, window);
            if self.card.shows(&self.key) {
                slot.listen_open(bounds, window);
            }
        }
        self.control.paint(window, cx);
    }
}
