//! One or more thumbs on a track. Keep a [`Slider`] in the view. Bind the
//! track with [`Slider::control`] and place a [`Slider::thumb`] at each
//! [`Slider::fraction`] of its travel.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AccessibleAction, App, Bounds, DispatchPhase, Div, FocusHandle, Hitbox, HitboxBehavior,
    KeyDownEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Role, SharedString, Stateful, TouchDragEvent, TouchPhase, Window, accesskit::ActionData,
    canvas, prelude::*,
};
pub use leno::behavior::roving::Orientation;
pub use leno::pattern::slider::Steps;
use leno::pattern::slider::{Key, nearest, travel};

/// What happened to the values passed to a slider's handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// They moved, and a drag may still move them or put them back.
    Live,
    /// A drag, key or assistive action settled on them.
    Commit,
}

struct Held {
    at: usize,
    original: Vec<f32>,
    /// Where a thumb was grabbed, and its fraction then. None follows the pointer.
    grab: Option<(Point<Pixels>, f32)>,
}

struct State {
    id: SharedString,
    steps: Cell<Steps>,
    values: RefCell<Vec<f32>>,
    orientation: Cell<Orientation>,
    inset: Cell<f32>,
    rtl: Cell<bool>,
    disabled: Cell<bool>,
    read_only: Cell<bool>,
    thumbs: RefCell<Vec<FocusHandle>>,
    held: RefCell<Option<Held>>,
    track: Cell<Bounds<Pixels>>,
    /// Each thumb's hit area from the last frame.
    areas: RefCell<Vec<Option<Hitbox>>>,
}

/// A clonable handle to one slider's values and drag.
#[derive(Clone)]
pub struct Slider(Rc<State>);

type Handler = Rc<dyn Fn(Change, &[f32], &mut Window, &mut App)>;

impl Slider {
    /// `values` holds one sorted number per thumb.
    pub fn new(
        id: impl Into<SharedString>,
        steps: Steps,
        values: impl Into<Vec<f32>>,
        cx: &App,
    ) -> Self {
        let values = values.into();
        let slider = Self(Rc::new(State {
            id: id.into(),
            steps: Cell::new(steps),
            values: RefCell::default(),
            orientation: Cell::new(Orientation::Horizontal),
            inset: Cell::default(),
            rtl: Cell::default(),
            disabled: Cell::default(),
            read_only: Cell::default(),
            thumbs: RefCell::default(),
            held: RefCell::default(),
            track: Cell::default(),
            areas: RefCell::default(),
        }));
        slider.set_values(values, cx);
        slider
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    pub fn values(&self) -> Vec<f32> {
        self.0.values.borrow().clone()
    }

    /// The first value, for a slider with one thumb.
    pub fn value(&self) -> f32 {
        self.0.values.borrow().first().copied().unwrap_or_default()
    }

    /// Replace the values without calling the handler. This ends a drag.
    pub fn set_values(&self, values: impl Into<Vec<f32>>, cx: &App) {
        let values = values.into();
        self.0.held.take();
        self.0
            .thumbs
            .borrow_mut()
            .resize_with(values.len(), || cx.focus_handle().tab_stop(true));
        self.0.values.replace(values);
    }

    pub fn steps(&self) -> Steps {
        self.0.steps.get()
    }

    pub fn set_steps(&self, steps: Steps) {
        self.0.steps.set(steps);
    }

    pub fn orientation(&self) -> Orientation {
        self.0.orientation.get()
    }

    /// A vertical slider grows upward.
    pub fn set_orientation(&self, orientation: Orientation) {
        self.0.orientation.set(orientation);
    }

    pub fn is_rtl(&self) -> bool {
        self.0.rtl.get()
    }

    /// Mirror a horizontal slider and its arrow keys.
    pub fn set_rtl(&self, rtl: bool) {
        self.0.rtl.set(rtl);
    }

    /// Whether the slider is disabled or has no usable range.
    pub fn is_disabled(&self) -> bool {
        self.0.disabled.get()
            || !self.steps().valid()
            || self.0.values.borrow().iter().any(|v| !v.is_finite())
    }

    /// Disabling during a drag restores the values at the next pointer event.
    pub fn set_disabled(&self, disabled: bool) {
        self.0.disabled.set(disabled);
    }

    pub fn is_read_only(&self) -> bool {
        self.0.read_only.get()
    }

    /// Keep the thumbs focusable and ignore changes.
    pub fn set_read_only(&self, read_only: bool) {
        self.0.read_only.set(read_only);
    }

    /// Space that each end of the track keeps free, in pixels. Pass half a
    /// thumb when the thumbs stop at the edges.
    pub fn set_inset(&self, inset: f32) {
        self.0.inset.set(inset);
    }

    /// The thumb being dragged.
    pub fn active(&self) -> Option<usize> {
        self.0.held.borrow().as_ref().map(|held| held.at)
    }

    pub fn focus_handle(&self, at: usize) -> Option<FocusHandle> {
        self.0.thumbs.borrow().get(at).cloned()
    }

    /// Whether the thumb has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, at: usize, window: &Window) -> bool {
        window.last_input_was_keyboard()
            && self
                .focus_handle(at)
                .is_some_and(|focus| focus.is_focused(window))
    }

    /// Where a thumb sits, as a fraction of its travel from the left or top.
    pub fn fraction(&self, at: usize) -> Option<f32> {
        let value = self.0.values.borrow().get(at).copied()?;
        let fraction = self.steps().fraction(value);
        Some(if self.reversed() {
            1. - fraction
        } else {
            fraction
        })
    }

    fn vertical(&self) -> bool {
        self.orientation() == Orientation::Vertical
    }

    fn reversed(&self) -> bool {
        self.vertical() || self.is_rtl()
    }

    fn locked(&self) -> bool {
        self.is_disabled() || self.is_read_only()
    }

    fn limit(&self, at: usize, end: Key) -> f32 {
        let values = self.0.values.borrow();
        self.steps()
            .key(&values, at, end)
            .map_or(values[at], |moved| moved[at])
    }

    /// The value at a pointer position, before snapping.
    fn value_at(&self, position: Point<Pixels>, grab: Option<(Point<Pixels>, f32)>) -> f32 {
        let track = self.0.track.get();
        let along = |p: Point<Pixels>| {
            if self.vertical() {
                (p.y - track.top()).as_f32()
            } else {
                (p.x - track.left()).as_f32()
            }
        };
        let length = if self.vertical() {
            track.size.height.as_f32()
        } else {
            track.size.width.as_f32()
        };
        let travel = |p| travel(along(p), length, self.0.inset.get());
        let fraction = match grab {
            Some((from, start)) => start + travel(position) - travel(from),
            None => travel(position),
        };
        let fraction = if self.reversed() {
            1. - fraction
        } else {
            fraction
        };
        let steps = self.steps();
        steps.moved_by(steps.first(), fraction)
    }

    fn focus(&self, at: usize, window: &mut Window, cx: &mut App) {
        if let Some(focus) = self.focus_handle(at) {
            focus.focus(window, cx);
        }
    }

    /// Start a drag from the thumb at `at`, or from the track.
    fn press(
        &self,
        at: Option<usize>,
        position: Point<Pixels>,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.locked() {
            return;
        }
        let original = self.values();
        let (held, values) = if let Some(at) = at {
            let grab = self.fraction(at).map(|fraction| (position, fraction));
            (at, grab.map(|grab| (Some(grab), original.clone())))
        } else {
            let value = self.value_at(position, None);
            match self.steps().press(&original, &[], value) {
                Some((at, moved)) => (at, Some((None, moved))),
                None => return,
            }
        };
        let Some((grab, values)) = values else {
            return;
        };
        self.0.held.replace(Some(Held {
            at: held,
            original,
            grab,
        }));
        self.focus(held, window, cx);
        self.show(&values, send, window, cx);
        window.refresh();
    }

    fn drag(&self, position: Point<Pixels>, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.locked() {
            self.cancel(send, window, cx);
            return;
        }
        let mut next = None;
        let moved = {
            let mut held = self.0.held.borrow_mut();
            let Some(held) = held.as_mut() else {
                return;
            };
            let value = self.value_at(position, held.grab);
            let values = self.0.values.borrow();
            // Stacked thumbs separate toward the side the pointer moves to.
            if *values == held.original
                && let Some(near) = nearest(&held.original, &[], value)
                && near != held.at
                && held.original.get(near) == held.original.get(held.at)
            {
                held.at = near;
                next = Some(near);
            }
            self.steps().drag(&values, held.at, value)
        };
        if let Some(next) = next {
            self.focus(next, window, cx);
        }
        self.show(&moved, send, window, cx);
    }

    fn release(&self, send: &Handler, window: &mut Window, cx: &mut App) {
        let Some(held) = self.0.held.take() else {
            return;
        };
        window.refresh();
        let values = self.values();
        if held.original != values {
            send(Change::Commit, &values, window, cx);
        }
    }

    fn cancel(&self, send: &Handler, window: &mut Window, cx: &mut App) {
        if let Some(held) = self.0.held.take() {
            window.refresh();
            self.show(&held.original, send, window, cx);
        }
    }

    /// Apply values and report them if they changed.
    fn show(&self, values: &[f32], send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        if *self.0.values.borrow() == *values {
            return false;
        }
        self.0.values.replace(values.to_vec());
        window.refresh();
        send(Change::Live, values, window, cx);
        true
    }

    fn commit(&self, values: &[f32], send: &Handler, window: &mut Window, cx: &mut App) {
        if self.show(values, send, window, cx) {
            send(Change::Commit, values, window, cx);
        }
    }

    fn step(&self, at: usize, key: Key, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.locked() || self.active().is_some() {
            return;
        }
        let moved = self.steps().key(&self.0.values.borrow(), at, key);
        if let Some(values) = moved {
            self.commit(&values, send, window, cx);
        }
    }

    fn set(&self, at: usize, value: f32, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.locked() || self.active().is_some() {
            return;
        }
        let moved = self.steps().drag(&self.0.values.borrow(), at, value);
        self.commit(&moved, send, window, cx);
    }

    fn key(
        &self,
        at: usize,
        event: &KeyDownEvent,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) {
        let stroke = &event.keystroke;
        if stroke.key == "escape" && !stroke.modifiers.modified() && self.active().is_some() {
            self.cancel(send, window, cx);
        } else if let Some(key) = key(stroke, self.is_rtl() && !self.vertical()) {
            self.step(at, key, send, window, cx);
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    /// Bind the pressable track. Its size sets how far the thumbs travel, so
    /// it must span the whole slider. Give it an ID and an accessible name.
    pub fn control(
        &self,
        element: Stateful<Div>,
        on_change: impl Fn(Change, &[f32], &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let send: Handler = Rc::new(on_change);
        let slider = self.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            slider.0.track.set(bounds);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let slider = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            slider.start(hitbox, &send, window);
            slider.follow(&send, window);
        };
        described(element.role(Role::Group), self)
            .child(canvas(place, listen).absolute().inset_0().size_full())
    }

    /// Bind one thumb. The element is its hit area and focus stop. Give it an
    /// ID and an accessible name. Pass the track's handler here too.
    pub fn thumb(
        &self,
        element: Stateful<Div>,
        at: usize,
        on_change: impl Fn(Change, &[f32], &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let element = described(element.role(Role::Slider), self);
        let (Some(&value), Some(focus)) = (self.0.values.borrow().get(at), self.focus_handle(at))
        else {
            return element;
        };
        let element = element
            .aria_numeric_value(value.into())
            .aria_min_numeric_value(self.limit(at, Key::Home).into())
            .aria_max_numeric_value(self.limit(at, Key::End).into())
            .aria_numeric_value_step(self.steps().increment().into())
            .aria_orientation(match self.orientation() {
                Orientation::Horizontal => gpui::Orientation::Horizontal,
                Orientation::Vertical => gpui::Orientation::Vertical,
            });
        if self.is_disabled() {
            return element;
        }
        let element = element.track_focus(&focus);
        if self.is_read_only() {
            return element;
        }
        let send: Handler = Rc::new(on_change);
        let nudge = |key| {
            let (slider, send) = (self.clone(), send.clone());
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                slider.step(at, key, &send, window, cx);
            }
        };
        let element = element
            .on_a11y_action(AccessibleAction::Increment, nudge(Key::More))
            .on_a11y_action(AccessibleAction::Decrement, nudge(Key::Less))
            .on_a11y_action(AccessibleAction::SetValue, {
                let (slider, send) = (self.clone(), send.clone());
                move |data, window, cx| {
                    if let Some(value) = data.and_then(number) {
                        slider.set(at, value, &send, window, cx);
                    }
                }
            })
            .on_key_down({
                let (slider, send) = (self.clone(), send.clone());
                move |event, window, cx| slider.key(at, event, &send, window, cx)
            });
        let slider = self.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            let area = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let mut areas = slider.0.areas.borrow_mut();
            if areas.len() <= at {
                areas.resize(at + 1, None);
            }
            areas[at] = Some(area);
        };
        element.child(
            canvas(place, |_, (), _, _| {})
                .absolute()
                .inset_0()
                .size_full(),
        )
    }

    fn start(&self, track: Hitbox, send: &Handler, window: &mut Window) {
        if self.locked() {
            return;
        }
        let begin = {
            let (slider, send) = (self.clone(), send.clone());
            move |position, window: &mut Window, cx: &mut App| {
                // A touch may follow a key, which leaves nothing hovered.
                let over = |area: &Option<Hitbox>| {
                    area.as_ref()
                        .is_some_and(|a| a.should_handle_scroll(window))
                };
                let thumb = slider.0.areas.borrow().iter().rposition(over);
                if thumb.is_some() || track.should_handle_scroll(window) {
                    slider.press(thumb, position, &send, window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }
        };
        window.on_mouse_event({
            let begin = begin.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    begin(event.position, window, cx);
                }
            }
        });
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && event.phase == TouchPhase::Started {
                begin(event.start_position, window, cx);
            }
        });
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, send: &Handler, window: &mut Window) {
        window.on_mouse_event({
            let (slider, send) = (self.clone(), send.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || slider.active().is_none() {
                    return;
                }
                if event.dragging() {
                    slider.drag(event.position, &send, window, cx);
                } else {
                    slider.release(&send, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (slider, send) = (self.clone(), send.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    slider.release(&send, window, cx);
                }
            }
        });
        let (slider, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => slider.drag(event.position, &send, window, cx),
                TouchPhase::Ended => slider.release(&send, window, cx),
                TouchPhase::Cancelled => slider.cancel(&send, window, cx),
            }
        });
    }
}

fn described(element: Stateful<Div>, slider: &Slider) -> Stateful<Div> {
    if slider.is_disabled() {
        element.aria_description("Disabled")
    } else if slider.is_read_only() {
        element.aria_description("Read only")
    } else {
        element
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "AccessKit uses f64 and Leno uses f32"
)]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the other payloads belong to other actions"
)]
pub(crate) fn number(data: &ActionData) -> Option<f32> {
    match data {
        ActionData::NumericValue(value) => Some(*value as f32),
        ActionData::Value(text) => text.trim().parse().ok(),
        _ => None,
    }
}

pub(crate) fn key(stroke: &Keystroke, rtl: bool) -> Option<Key> {
    let modifiers = stroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform {
        return None;
    }
    let more = match stroke.key.as_str() {
        "home" => return Some(Key::Home),
        "end" => return Some(Key::End),
        "pageup" => return Some(Key::MoreLarge),
        "pagedown" => return Some(Key::LessLarge),
        "up" => true,
        "down" => false,
        "right" => !rtl,
        "left" => rtl,
        _ => return None,
    };
    Some(match (more, modifiers.shift) {
        (true, false) => Key::More,
        (false, false) => Key::Less,
        (true, true) => Key::MoreLarge,
        (false, true) => Key::LessLarge,
    })
}
