//! Wheels of options, such as hours and minutes, where the one at the center is
//! selected. Keep a [`WheelPicker`] in the view for each wheel and bind it with
//! [`WheelPicker::control`]. Put wheels that belong together in a [`group`].

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AccessibleAction, AnyElement, App, Bounds, DispatchPhase, Div, FocusHandle, Hitbox,
    HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Role, ScrollDelta, ScrollEvent, ScrollSource, SharedString, Stateful,
    TouchDragEvent, TouchPhase, Window, accesskit::ActionData, canvas, div, prelude::*,
};
use leno::{
    Ms,
    behavior::wheel_picker::{Effect, Input, Nav, Typed, WheelPicker as Wheel},
};
use web_time::Instant;

use crate::{listbox::typed, slider::number};

/// What happened to the option passed to a wheel's handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It is selected now. A dragged wheel reports each option it passes, and a
    /// released one where it will rest.
    Live,
    /// The wheel came to rest on it.
    Commit,
}

/// One option to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub index: usize,
    pub label: SharedString,
    /// Its distance from the center, in rows.
    pub offset: f32,
    pub enabled: bool,
}

struct State {
    id: SharedString,
    labels: RefCell<Vec<SharedString>>,
    off: RefCell<Vec<usize>>,
    wheel: RefCell<Wheel>,
    typed: RefCell<Typed>,
    looping: Cell<bool>,
    disabled: Cell<bool>,
    animated: Cell<bool>,
    focus: FocusHandle,
    area: Cell<Bounds<Pixels>>,
    held: Cell<bool>,
    /// A step of a mouse wheel that is not whole yet.
    notch: Cell<f32>,
    origin: Instant,
}

/// A clonable handle to one wheel.
#[derive(Clone)]
pub struct WheelPicker(Rc<State>);

type Handler = Rc<dyn Fn(Change, usize, &mut Window, &mut App)>;

impl WheelPicker {
    /// A wheel with one option for each label.
    pub fn new<L: Into<SharedString>>(
        id: impl Into<SharedString>,
        labels: impl IntoIterator<Item = L>,
        selected: usize,
        cx: &App,
    ) -> Self {
        let labels: Vec<SharedString> = labels.into_iter().map(Into::into).collect();
        Self(Rc::new(State {
            id: id.into(),
            wheel: RefCell::new(Wheel::new(labels.len(), selected)),
            labels: RefCell::new(labels),
            off: RefCell::default(),
            typed: RefCell::default(),
            looping: Cell::default(),
            disabled: Cell::default(),
            animated: Cell::new(true),
            focus: cx.focus_handle().tab_stop(true),
            area: Cell::default(),
            held: Cell::default(),
            notch: Cell::default(),
            origin: cx.background_executor().now(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    /// The option at the center, or `None` without options.
    pub fn selected(&self) -> Option<usize> {
        self.0.wheel.borrow().selected()
    }

    /// Turn to an option without calling the handler. This lets go of the wheel,
    /// so a handler that calls it refuses an option.
    pub fn set_selected(&self, index: usize, cx: &App) {
        let now = self.now(cx);
        let mut wheel = self.0.wheel.borrow_mut();
        self.0.held.set(false);
        wheel.on(Input::Cancel, now);
        wheel.set(index, now);
    }

    pub fn label(&self, index: usize) -> Option<SharedString> {
        self.0.labels.borrow().get(index).cloned()
    }

    /// Replace the options, such as the days when the month changes. Returns the
    /// option it moved to if the selected one is gone.
    pub fn set_labels<L: Into<SharedString>>(
        &self,
        labels: impl IntoIterator<Item = L>,
        cx: &App,
    ) -> Option<usize> {
        self.0
            .labels
            .replace(labels.into_iter().map(Into::into).collect());
        self.update(cx)
    }

    /// Skip these options. They stay in view.
    pub fn set_disabled_options(&self, off: impl Into<Vec<usize>>, cx: &App) {
        self.0.off.replace(off.into());
        self.update(cx);
    }

    fn update(&self, cx: &App) -> Option<usize> {
        let count = self.0.labels.borrow().len();
        let off = self.0.off.borrow();
        let now = self.now(cx);
        let mut wheel = self.0.wheel.borrow_mut();
        wheel.set_options(count, |index| !off.contains(&index), now)
    }

    /// Go around from the last option to the first. A wheel that shows all its
    /// options at once has ends.
    pub fn set_looping(&self, looping: bool) {
        if self.0.looping.replace(looping) != looping {
            let wheel = self.0.wheel.borrow().clone().looping(looping);
            self.0.wheel.replace(wheel);
        }
    }

    pub fn is_disabled(&self) -> bool {
        self.0.disabled.get()
    }

    /// A wheel without options is as good as disabled.
    fn is_inert(&self) -> bool {
        self.is_disabled() || self.selected().is_none()
    }

    /// Disabling a wheel lets go of it.
    pub fn set_disabled(&self, disabled: bool, cx: &App) {
        let was = self.0.disabled.replace(disabled);
        if disabled && !was {
            self.0.held.set(false);
            self.0.wheel.borrow_mut().on(Input::Cancel, self.now(cx));
        }
    }

    /// Without animation, or with reduced motion, a wheel jumps to its place. The
    /// default is `true`.
    pub fn set_animated(&self, animated: bool) {
        self.0.animated.set(animated);
    }

    pub fn is_dragging(&self) -> bool {
        self.0.wheel.borrow().dragging()
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Whether the wheel has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Whether a drag or a scroll is under way.
    fn is_handled(&self) -> bool {
        self.0.held.get() || self.0.wheel.borrow().wake_at().is_some()
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.saturating_duration_since(self.0.origin).as_secs_f64())
    }

    /// Where a pointer is, from the center of the wheel.
    fn along(&self, at: Point<Pixels>) -> f32 {
        (at.y - self.0.area.get().center().y).as_f32()
    }

    fn send(&self, input: Input, to: &Handler, window: &mut Window, cx: &mut App) {
        if self.is_disabled() && input != Input::Tick {
            return;
        }
        let now = self.now(cx);
        let effects = self.0.wheel.borrow_mut().on(input, now);
        for effect in effects {
            let (change, index) = match effect {
                Effect::Select(index) => (Change::Live, index),
                Effect::Commit(index) => (Change::Commit, index),
            };
            // A handler before this one may have turned the wheel elsewhere.
            if self.selected() == Some(index) {
                to(change, index, window, cx);
            }
        }
        window.refresh();
    }

    fn press(&self, at: Point<Pixels>, to: &Handler, window: &mut Window, cx: &mut App) {
        self.0.focus.focus(window, cx);
        self.0.held.set(true);
        self.send(Input::Down { at: self.along(at) }, to, window, cx);
        window.prevent_default();
        cx.stop_propagation();
    }

    fn release(&self, input: Input, to: &Handler, window: &mut Window, cx: &mut App) {
        if self.0.held.replace(false) {
            self.send(input, to, window, cx);
        }
    }

    fn scroll(&self, event: &ScrollEvent, to: &Handler, window: &mut Window, cx: &mut App) {
        let Point { x, y } = event.delta.pixel_delta(gpui::px(1.));
        // Leave a scroll across the wheel to what is around it.
        if y.as_f32() == 0. || x.abs() > y.abs() {
            return;
        }
        match event.delta {
            ScrollDelta::Pixels(by) => {
                let delta = -by.y.as_f32();
                self.send(Input::Wheel { delta }, to, window, cx);
            }
            ScrollDelta::Lines(by) => {
                // Some wheels turn by parts of a notch. A turn the other way
                // starts over.
                let begun = self.0.notch.get();
                let sum = if begun * by.y > 0. { 0. } else { begun } - by.y;
                let whole = sum.trunc().clamp(-100., 100.);
                self.0.notch.set(sum - sum.trunc());
                #[expect(clippy::cast_possible_truncation, reason = "at most 100 rows")]
                let steps = whole as isize;
                if steps != 0 {
                    self.send(Input::Step(steps), to, window, cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn key(&self, event: &KeyDownEvent, to: &Handler, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let modifiers = stroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let nav = match stroke.key.as_str() {
            "down" => Some(Nav::Next),
            "up" => Some(Nav::Previous),
            "home" => Some(Nav::First),
            "end" => Some(Nav::Last),
            "pagedown" => Some(Nav::PageDown),
            "pageup" => Some(Nav::PageUp),
            _ => None,
        };
        let input = if let Some(nav) = nav {
            Input::Key(nav)
        } else if stroke.key == "escape" && self.is_handled() {
            self.0.held.set(false);
            self.send(Input::Cancel, to, window, cx);
            window.prevent_default();
            cx.stop_propagation();
            return;
        } else if let Some(index) = typed(event).and_then(|c| self.find(c, cx)) {
            Input::Pick(index)
        } else {
            return;
        };
        self.send(input, to, window, cx);
        window.prevent_default();
        cx.stop_propagation();
    }

    fn find(&self, c: char, cx: &App) -> Option<usize> {
        let labels = self.0.labels.borrow();
        let wheel = self.0.wheel.borrow();
        let labels: Vec<Option<&str>> = labels
            .iter()
            .enumerate()
            .map(|(at, label)| wheel.is_enabled(at).then_some(label.as_ref()))
            .collect();
        let now = self.now(cx);
        let mut typed = self.0.typed.borrow_mut();
        typed.key(c, now, &labels, wheel.selected())
    }

    /// The option that assistive technology asks for, by its text or its place.
    fn asked(&self, data: &ActionData) -> Option<usize> {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "the other payloads belong to other actions"
        )]
        let named = match data {
            ActionData::Value(text) => {
                let text = text.trim();
                self.0.labels.borrow().iter().position(|l| l == text)
            }
            _ => None,
        };
        let place = || {
            let count = self.0.labels.borrow().len();
            let at = number(data)?;
            (0..count).find(|index| (place_of(*index) - f64::from(at)).abs() < 0.5)
        };
        named.or_else(place)
    }

    /// Bind a wheel that shows `rows` options of this height, an odd number. Its
    /// element gets that height. Give it an ID and the name of what it sets, such
    /// as “Hour”. `row` draws one option.
    ///
    /// Up and Down turn it by one option, Page Up and Page Down by almost what it
    /// shows, Home and End go to the ends, and typing goes to an option.
    pub fn control(
        &self,
        element: Stateful<Div>,
        (height, rows): (Pixels, usize),
        row: impl Fn(Row) -> AnyElement,
        on_change: impl Fn(Change, usize, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Stateful<Div> {
        let to: Handler = Rc::new(on_change);
        {
            let mut wheel = self.0.wheel.borrow_mut();
            wheel.measure(height.as_f32(), rows);
            wheel.set_animated(self.0.animated.get() && !cx.reduce_motion());
        }
        let length = height * (0..rows).map(|_| 1.).sum::<f32>();
        let strip = self.shown().into_iter().map(|option| {
            let top = (length - height) / 2. + height * option.offset;
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(top)
                .h(height)
                .child(row(option))
        });
        let element = element
            .relative()
            .h(length)
            .role(Role::SpinButton)
            .child(div().absolute().inset_0().overflow_hidden().children(strip))
            .child(self.sensor(&to));
        let element = self.describe(element);
        if self.is_inert() {
            return element.aria_description("Disabled");
        }
        let nudge = |by| {
            let (wheel, to) = (self.clone(), to.clone());
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                wheel.send(Input::Step(by), &to, window, cx);
            }
        };
        let (keyed, key) = (self.clone(), to.clone());
        let wheel = self.clone();
        element
            .track_focus(&self.0.focus)
            .on_a11y_action(AccessibleAction::Increment, nudge(1))
            .on_a11y_action(AccessibleAction::Decrement, nudge(-1))
            .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                if let Some(index) = data.and_then(|data| wheel.asked(data)) {
                    wheel.send(Input::Pick(index), &to, window, cx);
                }
            })
            .on_key_down(move |event, window, cx| keyed.key(event, &key, window, cx))
    }

    fn shown(&self) -> Vec<Row> {
        let wheel = self.0.wheel.borrow();
        let labels = self.0.labels.borrow();
        wheel
            .visible()
            .filter_map(|option| {
                Some(Row {
                    index: option.index,
                    label: labels.get(option.index)?.clone(),
                    offset: option.offset,
                    enabled: !self.is_disabled() && wheel.is_enabled(option.index),
                })
            })
            .collect()
    }

    fn describe(&self, element: Stateful<Div>) -> Stateful<Div> {
        let Some(at) = self.selected() else {
            return element;
        };
        let last = self.0.labels.borrow().len().saturating_sub(1);
        element
            .aria_numeric_value(place_of(at))
            .aria_min_numeric_value(place_of(0))
            .aria_max_numeric_value(place_of(last))
            .aria_numeric_value_step(1.)
            .aria_value(self.label(at).unwrap_or_default())
    }

    /// Hears the pointer, and turns the wheel while it moves by itself.
    fn sensor(&self, to: &Handler) -> impl IntoElement + use<> {
        let (wheel, drawn, to) = (self.clone(), self.clone(), to.clone());
        canvas(
            move |bounds, window, _| {
                wheel.0.area.set(bounds);
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                drawn.turn(&to, window);
                if !drawn.is_inert() {
                    drawn.start(&hitbox, &to, window);
                    drawn.follow(&to, window);
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    fn turn(&self, to: &Handler, window: &Window) {
        let wheel = self.0.wheel.borrow();
        if wheel.moving() || wheel.wake_at().is_some() {
            let (wheel, to) = (self.clone(), to.clone());
            window.on_next_frame(move |window, cx| wheel.send(Input::Tick, &to, window, cx));
        }
    }

    fn start(&self, area: &Hitbox, to: &Handler, window: &mut Window) {
        window.on_mouse_event({
            let (wheel, to, area) = (self.clone(), to.clone(), area.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && area.should_handle_scroll(window)
                {
                    wheel.press(event.position, &to, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (wheel, to, area) = (self.clone(), to.clone(), area.clone());
            move |event: &TouchDragEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.phase == TouchPhase::Started
                    && area.should_handle_scroll(window)
                {
                    wheel.press(event.start_position, &to, window, cx);
                }
            }
        });
        let (wheel, to, area) = (self.clone(), to.clone(), area.clone());
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.source == ScrollSource::Pointer
                && area.should_handle_scroll(window)
            {
                wheel.scroll(event, &to, window, cx);
            }
        });
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, to: &Handler, window: &mut Window) {
        window.on_mouse_event({
            let (wheel, to) = (self.clone(), to.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !wheel.0.held.get() {
                    return;
                }
                if event.dragging() {
                    let at = wheel.along(event.position);
                    wheel.send(Input::Move { at }, &to, window, cx);
                } else {
                    wheel.release(Input::Up, &to, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (wheel, to) = (self.clone(), to.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    wheel.release(Input::Up, &to, window, cx);
                }
            }
        });
        let (wheel, to) = (self.clone(), to.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !wheel.0.held.get() {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => {
                    let at = wheel.along(event.position);
                    wheel.send(Input::Move { at }, &to, window, cx);
                }
                TouchPhase::Ended => wheel.release(Input::Up, &to, window, cx),
                TouchPhase::Cancelled => wheel.release(Input::Cancel, &to, window, cx),
            }
        });
    }
}

/// An option's place for assistive technology, which counts from one.
fn place_of(index: usize) -> f64 {
    f64::from(u32::try_from(index).unwrap_or(u32::MAX)) + 1.
}

/// Bind the element around wheels that belong together, such as hours and
/// minutes. Left and Right move between them in the order of `wheels`, mirrored
/// with `rtl`. Give it an ID and a name.
pub fn group(element: Stateful<Div>, wheels: &[WheelPicker], rtl: bool) -> Stateful<Div> {
    let wheels = wheels.to_vec();
    element
        .role(Role::Group)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let later = match event.keystroke.key.as_str() {
                "right" => !rtl,
                "left" => rtl,
                _ => return,
            };
            if event.keystroke.modifiers.modified() {
                return;
            }
            let open: Vec<_> = wheels.iter().filter(|w| !w.is_inert()).collect();
            let at = open.iter().position(|w| w.0.focus.is_focused(window));
            let next = at.and_then(|at| {
                if later {
                    at.checked_add(1)
                } else {
                    at.checked_sub(1)
                }
            });
            if let Some(wheel) = next.and_then(|at| open.get(at)) {
                wheel.0.focus.focus(window, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
        })
}
