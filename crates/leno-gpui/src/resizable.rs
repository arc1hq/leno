//! Panes that people resize by the dividers between them. Keep a [`Resizable`]
//! in the view. Pass it the limits with [`Resizable::layout`], size the panes
//! with [`Resizable::sizes`], and bind each divider with [`Resizable::divider`]
//! and [`Resizable::handle`].

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AccessibleAction, AnyElement, App, Bounds, CursorStyle, DispatchPhase, Div, FocusHandle,
    Hitbox, HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, SharedString, Stateful, TouchDragEvent, TouchPhase, Window,
    accesskit::ActionData, canvas, prelude::*,
};
use leno::pattern::panes::{Key, STEP};
pub use leno::pattern::panes::{Pane, Panes, Value};

use crate::scope::Scope;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Stack the panes. Up and Down then move a divider.
    pub vertical: bool,
    pub rtl: bool,
    /// Keep the panes at their sizes. Their content stays usable.
    pub disabled: bool,
}

struct State {
    id: SharedString,
    limits: RefCell<Vec<Pane>>,
    panes: RefCell<Panes>,
    saved: Option<Vec<f32>>,
    options: Cell<Options>,
    total: Cell<f32>,
    dividers: RefCell<Vec<FocusHandle>>,
    scopes: RefCell<Vec<FocusHandle>>,
    held: Cell<Option<Point<Pixels>>>,
}

/// A clonable handle to the sizes of one row or column of panes.
#[derive(Clone)]
pub struct Resizable(Rc<State>);

/// Receives every pane's share of the total when a change is worth saving.
pub type Handler = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

impl Resizable {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self::with(id.into(), None)
    }

    /// Start from shares that an earlier [`shares`](Self::shares) returned.
    pub fn restored(id: impl Into<SharedString>, shares: Vec<f32>) -> Self {
        Self::with(id.into(), Some(shares))
    }

    fn with(id: SharedString, saved: Option<Vec<f32>>) -> Self {
        Self(Rc::new(State {
            id,
            limits: RefCell::default(),
            panes: RefCell::new(Panes::new([])),
            saved,
            options: Cell::default(),
            total: Cell::default(),
            dividers: RefCell::default(),
            scopes: RefCell::default(),
            held: Cell::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    /// Each pane's share of the total, for saving a layout. Empty before the
    /// first layout unless restored.
    pub fn shares(&self) -> Vec<f32> {
        let panes = self.0.panes.borrow();
        if panes.is_empty() {
            self.0.saved.clone().unwrap_or_default()
        } else {
            panes.shares().to_vec()
        }
    }

    pub fn is_collapsed(&self, pane: usize) -> bool {
        self.0.panes.borrow().collapsed(pane)
    }

    /// The divider that a pointer holds.
    pub fn dragging(&self) -> Option<usize> {
        self.0.panes.borrow().dragging()
    }

    /// Collapse a collapsible pane, or bring it back to its last size. Focus
    /// inside a pane that collapses moves to its divider.
    pub fn toggle(&self, pane: usize, window: &mut Window) -> bool {
        let changed = self.dragging().is_none() && {
            let total = self.0.total.get();
            self.0.panes.borrow_mut().toggle(pane, total)
        };
        if changed {
            window.refresh();
        }
        changed
    }

    /// Whether the divider has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, divider: usize, window: &Window) -> bool {
        window.last_input_was_keyboard()
            && self
                .0
                .dividers
                .borrow()
                .get(divider)
                .is_some_and(|focus| focus.is_focused(window))
    }

    /// Match the model to the panes of this render. Shares and a drag carry
    /// over while the number of panes stays the same.
    pub fn layout(&self, limits: &[Pane], options: Options, cx: &mut App) {
        self.0.options.set(options);
        let mut panes = self.0.panes.borrow_mut();
        if options.disabled {
            panes.cancel();
        }
        for handles in [&self.0.dividers, &self.0.scopes] {
            handles
                .borrow_mut()
                .resize_with(limits.len(), || cx.focus_handle());
        }
        if *self.0.limits.borrow() == limits {
            return;
        }
        if panes.is_empty() {
            *panes = Panes::new(limits.iter().copied());
            panes.set_shares(self.0.saved.as_deref().unwrap_or_default());
        } else {
            panes.limit(limits);
        }
        self.0.limits.replace(limits.to_vec());
    }

    /// The size of each pane when they share `total`, the length that the
    /// dividers leave.
    pub fn sizes(&self, total: f32) -> Vec<f32> {
        self.0.total.set(total);
        self.0.panes.borrow().sizes(total)
    }

    /// The size and limits of the pane before a divider.
    pub fn value(&self, divider: usize) -> Option<Value> {
        let total = self.0.total.get();
        self.0.panes.borrow().value(divider, total)
    }

    /// Bind a pane's content. A collapsed pane has none.
    pub fn pane(
        &self,
        pane: usize,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<impl IntoElement + use<>> {
        let scope = self.0.scopes.borrow().get(pane).cloned()?;
        if !self.is_collapsed(pane) {
            return Some(Scope::new(&scope, content));
        }
        if scope.contains_focused(window, cx) {
            let dividers = self.0.dividers.borrow();
            let at = pane.min(dividers.len().saturating_sub(2));
            if let Some(focus) = dividers.get(at) {
                focus.focus(window, cx);
            }
        }
        None
    }

    fn locked(&self) -> bool {
        self.0.options.get().disabled
    }

    fn change(
        &self,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
        change: impl FnOnce(&mut Panes, f32) -> bool,
    ) {
        if self.locked() || self.dragging().is_some() {
            return;
        }
        let changed = change(&mut self.0.panes.borrow_mut(), self.0.total.get());
        if changed {
            window.refresh();
            send(&self.shares(), window, cx);
        }
    }

    /// Bind the focus stop of the divider after pane `divider`. Give it an ID
    /// and the name of that pane.
    pub fn divider(
        &self,
        element: Stateful<Div>,
        divider: usize,
        on_change: &Handler,
    ) -> Stateful<Div> {
        let options = self.0.options.get();
        let mut element = element
            .role(Role::Splitter)
            .aria_orientation(if options.vertical {
                gpui::Orientation::Horizontal
            } else {
                gpui::Orientation::Vertical
            });
        if let Some(Value { now, min, max }) = self.value(divider) {
            element = element
                .aria_numeric_value(now.round().into())
                .aria_min_numeric_value(min.min(now).round().into())
                .aria_max_numeric_value(max.max(now).round().into())
                .aria_numeric_value_step(STEP.into());
        }
        if options.disabled {
            return element.aria_description("Disabled");
        }
        let Some(focus) = self.0.dividers.borrow().get(divider).cloned() else {
            return element;
        };
        let nudge = |key| {
            let (model, send) = (self.clone(), on_change.clone());
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                model.change(&send, window, cx, |panes, total| {
                    panes.key(divider, key, total)
                });
            }
        };
        element
            .track_focus(&focus.tab_stop(true))
            .on_a11y_action(
                AccessibleAction::Increment,
                nudge(Key::Forward { large: false }),
            )
            .on_a11y_action(
                AccessibleAction::Decrement,
                nudge(Key::Back { large: false }),
            )
            .on_a11y_action(AccessibleAction::SetValue, {
                let (model, send) = (self.clone(), on_change.clone());
                move |data, window, cx| {
                    let Some(size) = data.and_then(crate::slider::number) else {
                        return;
                    };
                    model.change(&send, window, cx, |panes, total| {
                        let now = panes.sizes(total).get(divider).copied();
                        panes.begin(divider, total) && {
                            let moved = panes.drag(size - now.unwrap_or_default());
                            panes.finish();
                            moved
                        }
                    });
                }
            })
            .on_key_down({
                let (model, send) = (self.clone(), on_change.clone());
                move |event, window, cx| model.key(divider, event, &send, window, cx)
            })
    }

    fn key(
        &self,
        divider: usize,
        event: &KeyDownEvent,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) {
        let stroke = &event.keystroke;
        if stroke.key == "escape" && !stroke.modifiers.modified() && self.dragging().is_some() {
            self.cancel(window);
        } else if let Some(key) = key(event, self.0.options.get()) {
            if key != Key::Toggle || !event.is_held {
                self.change(send, window, cx, |panes, total| {
                    panes.key(divider, key, total)
                });
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn press(&self, divider: usize, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        if let Some(focus) = self.0.dividers.borrow().get(divider) {
            focus.focus(window, cx);
        }
        let total = self.0.total.get();
        if self.0.panes.borrow_mut().begin(divider, total) {
            self.0.held.set(Some(at));
            window.refresh();
        }
    }

    fn drag(&self, to: Point<Pixels>, window: &mut Window) {
        let Some(from) = self.0.held.get() else {
            return;
        };
        let options = self.0.options.get();
        let by = if options.vertical {
            to.y - from.y
        } else if options.rtl {
            from.x - to.x
        } else {
            to.x - from.x
        };
        if self.0.panes.borrow_mut().drag(by.as_f32()) {
            window.refresh();
        }
    }

    fn release(&self, send: &Handler, window: &mut Window, cx: &mut App) {
        let moved = {
            let mut panes = self.0.panes.borrow_mut();
            if panes.dragging().is_none() {
                return;
            }
            let after = panes.clone();
            panes.cancel();
            let moved = panes.shares() != after.shares();
            *panes = after;
            panes.finish();
            moved
        };
        self.0.held.set(None);
        window.refresh();
        if moved {
            send(&self.shares(), window, cx);
        }
    }

    fn cancel(&self, window: &mut Window) {
        self.0.panes.borrow_mut().cancel();
        self.0.held.set(None);
        window.refresh();
    }

    /// Let the pointer drag a divider by `element`. Place it after the panes so
    /// that it covers their edges.
    pub fn handle(&self, element: Div, divider: usize, on_change: &Handler) -> Div {
        if self.locked() {
            return element;
        }
        let place = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (model, send) = (self.clone(), on_change.clone());
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let cursor = if model.0.options.get().vertical {
                CursorStyle::ResizeRow
            } else {
                CursorStyle::ResizeColumn
            };
            window.set_cursor_style(cursor, &hitbox);
            if model.dragging() == Some(divider) {
                window.set_window_cursor_style(cursor);
            }
            model.start(divider, &hitbox, &send, window);
            model.follow(divider, &send, window);
        };
        element.child(canvas(place, listen).absolute().inset_0().size_full())
    }

    fn start(&self, divider: usize, hitbox: &Hitbox, send: &Handler, window: &mut Window) {
        window.on_mouse_event({
            let (model, hitbox, send) = (self.clone(), hitbox.clone(), send.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                model.press(divider, event.position, window, cx);
                if event.click_count == 2 {
                    model.cancel(window);
                    model.change(&send, window, cx, |panes, total| {
                        panes.key(divider, Key::Toggle, total)
                    });
                }
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        let (model, hitbox) = (self.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            // A touch may follow a key, which leaves nothing hovered.
            if phase == DispatchPhase::Bubble
                && event.phase == TouchPhase::Started
                && hitbox.should_handle_scroll(window)
            {
                model.press(divider, event.start_position, window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        });
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, divider: usize, send: &Handler, window: &mut Window) {
        window.on_mouse_event({
            let (model, send) = (self.clone(), send.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || model.dragging() != Some(divider) {
                    return;
                }
                if event.dragging() {
                    model.drag(event.position, window);
                } else {
                    model.release(&send, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (model, send) = (self.clone(), send.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    model.release(&send, window, cx);
                }
            }
        });
        let (model, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || model.dragging() != Some(divider) {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => model.drag(event.position, window),
                TouchPhase::Ended => model.release(&send, window, cx),
                TouchPhase::Cancelled => model.cancel(window),
            }
        });
    }
}

fn key(event: &KeyDownEvent, options: Options) -> Option<Key> {
    let modifiers = event.keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform {
        return None;
    }
    let large = modifiers.shift;
    let across = !options.vertical;
    let forward = match event.keystroke.key.as_str() {
        "home" if !large => return Some(Key::Min),
        "end" if !large => return Some(Key::Max),
        "enter" if !large => return Some(Key::Toggle),
        "up" if options.vertical => false,
        "down" if options.vertical => true,
        "left" if across => options.rtl,
        "right" if across => !options.rtl,
        _ => return None,
    };
    Some(if forward {
        Key::Forward { large }
    } else {
        Key::Back { large }
    })
}
