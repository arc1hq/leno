//! The element that watches one control and draws its bubble.

use std::{
    cell::{Cell, RefCell},
    mem,
    rc::{Rc, Weak},
};

use gpui::{
    Anchor, AnyElement, App, AvailableSpace, Bounds, DispatchPhase, Display, Div, Element,
    ElementId, FocusHandle, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    KeyDownEvent, LayoutId, MouseDownEvent, MouseExitEvent, MouseMoveEvent, Overflow, Pixels,
    Point, SharedString, Stateful, StyleRefinement, Subscription, Window, div, prelude::*, px,
};
use leno::{Reason, pattern::tooltip::Input};

use super::{State, Tooltip, spot};
use crate::panels::{MARGIN, attached};

/// Above every popup, whose layers count up from 1, and the menus at 100.
const LAYER: usize = 10_000;

/// Move the outer layout of a `Div` control onto a wrapper that it then fills.
pub(crate) fn hoist(mut control: AnyElement) -> (Div, AnyElement) {
    let mut wrapper = div().flex().flex_col();
    let style = if let Some(element) = control.downcast_mut::<Stateful<Div>>() {
        Some(element.style())
    } else {
        control.downcast_mut::<Div>().map(Styled::style)
    };
    if let Some(inner) = style {
        let outer = wrapper.style();
        if inner.display == Some(Display::None) {
            outer.display = inner.display;
        }
        outer.position = inner.position.take();
        outer.inset = mem::take(&mut inner.inset);
        outer.margin = mem::take(&mut inner.margin);
        outer.size = mem::take(&mut inner.size);
        outer.min_size = mem::take(&mut inner.min_size);
        outer.max_size = mem::take(&mut inner.max_size);
        outer.aspect_ratio = inner.aspect_ratio.take();
        outer.flex_grow = inner.flex_grow.take();
        outer.flex_shrink = inner.flex_shrink.take();
        outer.flex_basis = inner.flex_basis.take();
        outer.align_self = inner.align_self.take();
        outer.grid_location = inner.grid_location.take();
        shrinkable(inner, outer);
        inner.flex_grow = Some(1.);
        inner.min_size.width = Some(px(0.).into());
        inner.min_size.height = Some(px(0.).into());
    }
    (wrapper, control)
}

/// A flex item that clips may shrink below its content. Keep that true.
fn shrinkable(inner: &StyleRefinement, outer: &mut StyleRefinement) {
    let clips = |overflow: Option<Overflow>| {
        overflow.is_some_and(|overflow| !matches!(overflow, Overflow::Visible | Overflow::Clip))
    };
    if clips(inner.overflow.x) && outer.min_size.width.is_none() {
        outer.min_size.width = Some(px(0.).into());
    }
    if clips(inner.overflow.y) && outer.min_size.height.is_none() {
        outer.min_size.height = Some(px(0.).into());
    }
}

/// What a trigger remembers between frames. GPUI drops it on unmount.
pub(super) struct Slot {
    tooltip: Weak<State>,
    key: SharedString,
    scope: FocusHandle,
    over: Cell<bool>,
    active: Cell<bool>,
    /// The window became active in the latest frame.
    resumed: Cell<bool>,
    focus: RefCell<Vec<Subscription>>,
}

impl Slot {
    fn new(tooltip: &Tooltip, key: &SharedString, window: &mut Window, cx: &mut App) -> Rc<Self> {
        let slot = Rc::new(Self {
            tooltip: Rc::downgrade(&tooltip.0),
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
        // The control may have mounted with focus.
        enter(window, cx);
        slot.focus.replace(vec![
            window.on_focus_in(&slot.scope, cx, enter),
            window.on_focus_out(&slot.scope, cx, move |_, window, cx| leave(window, cx)),
        ]);
        slot
    }

    fn tooltip(&self) -> Option<Tooltip> {
        self.tooltip.upgrade().map(Tooltip)
    }

    fn send(&self, input: Input<SharedString, ()>, window: &mut Window, cx: &mut App) {
        if let Some(tooltip) = self.tooltip() {
            tooltip.send(input, window, cx);
        }
    }

    fn focused(&self, window: &mut Window, cx: &mut App) {
        if window.last_input_was_keyboard()
            && window.is_window_active()
            && !self.resumed.get()
            && self.scope.contains_focused(window, cx)
        {
            self.send(Input::Focus(self.key.clone(), ()), window, cx);
        }
    }

    fn blurred(&self, window: &mut Window, cx: &mut App) {
        self.send(Input::Blur(self.key.clone()), window, cx);
    }

    fn pointer(&self, inside: bool, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(tooltip) = self.tooltip() else {
            return;
        };
        match (self.over.replace(inside), inside) {
            (false, true) => {
                tooltip.send(Input::Enter(self.key.clone(), ()), window, cx);
                tooltip.send(Input::Move(spot(at)), window, cx);
            }
            (true, false) => {
                tooltip.send(Input::Move(spot(at)), window, cx);
                tooltip.send(Input::Leave(self.key.clone()), window, cx);
            }
            (true, true) => tooltip.send(Input::Move(spot(at)), window, cx),
            (false, false) if tooltip.shows(&self.key) => {
                tooltip.send(Input::Move(spot(at)), window, cx);
            }
            (false, false) => {}
        }
    }

    /// React to what changed without an event: the window's activation, and
    /// the control moving or being covered under a still pointer.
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
            if lost && let Some(tooltip) = slot.tooltip() {
                tooltip.close(Reason::FocusOut, window, cx);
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
                        && !slot.covered(window);
                    slot.pointer(inside, event.position, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let slot = self.clone();
            move |event: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && slot.over.get() {
                    slot.pointer(false, event.position, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (slot, hitbox) = (self.clone(), hitbox.clone());
            move |_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
                    slot.send(Input::Press, window, cx);
                }
            }
        });
        let slot = self.clone();
        window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && matches!(event.keystroke.key.as_str(), "enter" | "space")
            {
                slot.send(Input::Press, window, cx);
            }
        });
    }

    /// Whether the pointer is on another trigger's bubble that overlaps this one.
    fn covered(&self, window: &Window) -> bool {
        self.tooltip().is_some_and(|tooltip| {
            tooltip.is_open()
                && !tooltip.shows(&self.key)
                && tooltip
                    .0
                    .hitbox
                    .get()
                    .is_some_and(|hitbox| hitbox.is_hovered(window))
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(tooltip) = self.tooltip() {
            tooltip.unmounted(&self.key);
        }
    }
}

pub(super) struct Bubble {
    pub body: Stateful<Div>,
    pub edge: Anchor,
    pub gap: Pixels,
}

pub(super) struct Trigger {
    tooltip: Tooltip,
    key: SharedString,
    control: AnyElement,
    bubble: Option<Bubble>,
}

impl Trigger {
    pub fn new(
        tooltip: &Tooltip,
        key: SharedString,
        control: AnyElement,
        bubble: Option<Bubble>,
    ) -> Self {
        Self {
            tooltip: tooltip.clone(),
            key,
            control,
            bubble,
        }
    }
}

impl Element for Trigger {
    type RequestLayoutState = ();
    type PrepaintState = Option<(Rc<Slot>, Hitbox)>;

    fn id(&self) -> Option<ElementId> {
        Some(format!("{}:{}", self.tooltip.0.id, self.key).into())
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
                .filter(|slot| slot.tooltip.as_ptr() == Rc::as_ptr(&self.tooltip.0))
                .unwrap_or_else(|| Slot::new(&self.tooltip, &self.key, window, cx));
            (slot.clone(), slot)
        });
        window.set_focus_handle(&slot.scope, cx);
        self.control.prepaint(window, cx);
        if let Some(Bubble { body, edge, gap }) = self.bubble.take() {
            self.tooltip.0.trigger.set(bounds);
            let viewport = window.viewport_size();
            let fitted = div()
                .flex()
                .max_w(viewport.width - MARGIN * 2.)
                .child(body.min_w_0());
            let mut layer = attached(bounds, edge, gap).child(fitted).into_any_element();
            let room = viewport.map(AvailableSpace::Definite);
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
        _: Bounds<Pixels>,
        (): &mut (),
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((slot, hitbox)) = prepaint.take() {
            slot.sync(&hitbox, window, cx);
            slot.listen(&hitbox, window);
        }
        self.control.paint(window, cx);
    }
}
