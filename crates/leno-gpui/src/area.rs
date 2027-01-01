//! One thumb that moves on two axes, such as saturation and brightness, or
//! pan and gain. Keep an [`Area`] in the view. Bind the surface with
//! [`Area::control`] and place its [`Area::thumb`] at [`Area::position`].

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
use leno::behavior::area::{Area as Model, Arrow, Effect, Input, Key, KeyEvent};

use crate::slider::number;
pub use crate::slider::{Change, Steps};

struct State {
    id: SharedString,
    model: RefCell<Model>,
    /// The value before the drag.
    original: Cell<Option<[f32; 2]>>,
    read_only: Cell<bool>,
    focus: FocusHandle,
    surface: Cell<Bounds<Pixels>>,
    /// The thumb's hit area from the last frame.
    thumb: RefCell<Option<Hitbox>>,
}

/// A clonable handle to one area's value and drag.
#[derive(Clone)]
pub struct Area(Rc<State>);

type Handler = Rc<dyn Fn(Change, [f32; 2], &mut Window, &mut App)>;

impl Area {
    /// `value` is the horizontal and the vertical number. The first grows to
    /// the right and the second upward.
    pub fn new(id: impl Into<SharedString>, value: [f32; 2], x: Steps, y: Steps, cx: &App) -> Self {
        Self(Rc::new(State {
            id: id.into(),
            model: RefCell::new(Model::new(value, x, y)),
            original: Cell::default(),
            read_only: Cell::default(),
            focus: cx.focus_handle().tab_stop(true),
            surface: Cell::default(),
            thumb: RefCell::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    pub fn value(&self) -> [f32; 2] {
        self.0.model.borrow().value()
    }

    /// Replace the value without calling the handler. Call this from the
    /// handler to refuse or adjust a change. A drag goes on.
    pub fn set_value(&self, value: [f32; 2]) {
        self.apply(Input::Set(value));
    }

    /// The range of each axis.
    pub fn steps(&self) -> [Steps; 2] {
        let model = self.0.model.borrow();
        [model.x, model.y]
    }

    pub fn is_rtl(&self) -> bool {
        self.0.model.borrow().rtl
    }

    /// Mirror the horizontal axis and its arrow keys.
    pub fn set_rtl(&self, rtl: bool) {
        self.0.model.borrow_mut().rtl = rtl;
    }

    /// Whether the area is disabled or an axis has no usable range.
    pub fn is_disabled(&self) -> bool {
        let model = self.0.model.borrow();
        model.disabled() || !model.x.valid() || !model.y.valid()
    }

    /// Disabling during a drag restores the value at the next pointer event.
    pub fn set_disabled(&self, disabled: bool) {
        self.apply(Input::Disabled(disabled));
    }

    pub fn is_read_only(&self) -> bool {
        self.0.read_only.get()
    }

    /// Keep the thumb focusable and ignore changes.
    pub fn set_read_only(&self, read_only: bool) {
        self.0.read_only.set(read_only);
    }

    pub fn is_dragging(&self) -> bool {
        self.0.original.get().is_some()
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Whether the thumb has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Where the thumb's center sits, as fractions from the left and the top.
    pub fn position(&self) -> [f32; 2] {
        self.0.model.borrow().thumb([0., 0., 1., 1.])
    }

    fn apply(&self, input: Input) -> Vec<Effect> {
        self.0.model.borrow_mut().on(input)
    }

    fn locked(&self) -> bool {
        self.is_disabled() || self.is_read_only()
    }

    fn rect(&self) -> [f32; 4] {
        let bounds = self.0.surface.get();
        [
            bounds.left().as_f32(),
            bounds.top().as_f32(),
            bounds.size.width.as_f32(),
            bounds.size.height.as_f32(),
        ]
    }

    /// Hand an input to the model and report a change as `Live`.
    fn show(&self, input: Input, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let mut changed = None;
        for effect in self.apply(input) {
            match effect {
                Effect::FocusThumb => self.0.focus.focus(window, cx),
                Effect::Changed(value, _) => changed = Some(value),
                // The binding commits only what differs from the start.
                Effect::Commit(..) => {}
            }
        }
        window.refresh();
        if let Some(value) = changed {
            send(Change::Live, value, window, cx);
        }
        changed.is_some()
    }

    fn press(&self, at: Point<Pixels>, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.locked() || self.is_dragging() {
            return;
        }
        self.0.original.set(Some(self.value()));
        let (at, bounds) = (pair(at), self.rect());
        self.show(Input::Down { at, bounds }, send, window, cx);
    }

    fn drag(&self, at: Point<Pixels>, send: &Handler, window: &mut Window, cx: &mut App) {
        if !self.is_dragging() {
            return;
        }
        if self.locked() {
            self.cancel(send, window, cx);
            return;
        }
        let (at, bounds) = (pair(at), self.rect());
        self.show(Input::Move { at, bounds }, send, window, cx);
    }

    fn release(&self, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.is_dragging() && self.locked() {
            self.cancel(send, window, cx);
            return;
        }
        let Some(original) = self.0.original.take() else {
            return;
        };
        self.show(Input::Up, send, window, cx);
        let value = self.value();
        if !value.eq(&original) {
            send(Change::Commit, value, window, cx);
        }
    }

    fn cancel(&self, send: &Handler, window: &mut Window, cx: &mut App) {
        if let Some(original) = self.0.original.take() {
            self.apply(Input::Dispose);
            self.show(Input::Set(original), send, window, cx);
        }
    }

    fn settle(&self, input: Input, send: &Handler, window: &mut Window, cx: &mut App) {
        if self.locked() || self.is_dragging() {
            return;
        }
        let before = self.value();
        if self.show(input, send, window, cx) {
            let value = self.value();
            // The handler may have put the old value back.
            if !value.eq(&before) {
                send(Change::Commit, value, window, cx);
            }
        }
    }

    fn key(&self, event: &KeyDownEvent, send: &Handler, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        if stroke.key == "escape" && !stroke.modifiers.modified() && self.is_dragging() {
            self.cancel(send, window, cx);
        } else if let Some(key) = key(stroke) {
            self.settle(Input::Key(key), send, window, cx);
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    /// Bind the pressable surface. The thumb's center reaches its edges. Give
    /// it an ID and an accessible name.
    pub fn control(
        &self,
        element: Stateful<Div>,
        on_change: impl Fn(Change, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let send: Handler = Rc::new(on_change);
        let area = self.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            area.0.surface.set(bounds);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let area = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            area.start(hitbox, &send, window);
            area.follow(&send, window);
        };
        described(element.role(Role::Group), self)
            .child(canvas(place, listen).absolute().inset_0().size_full())
    }

    /// Bind the thumb, the one focus stop. Give it an ID, an accessible name,
    /// and the handler of the surface. `text` says both numbers, because
    /// assistive technology reads and steps only the horizontal one.
    pub fn thumb(
        &self,
        element: Stateful<Div>,
        text: impl Into<SharedString>,
        on_change: impl Fn(Change, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let [x, _] = self.steps();
        let element = described(element.role(Role::Slider), self)
            .aria_value(text)
            .aria_numeric_value(self.value()[0].into())
            .aria_min_numeric_value(x.first().into())
            .aria_max_numeric_value(x.last().into())
            .aria_numeric_value_step(x.increment().into());
        if self.is_disabled() {
            return element;
        }
        let element = element.track_focus(&self.0.focus);
        if self.is_read_only() {
            return element;
        }
        let send: Handler = Rc::new(on_change);
        let nudge = |arrow: Arrow| {
            let (area, send) = (self.clone(), send.clone());
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                // More is to the left when the surface is mirrored.
                let key = Key::Arrow(arrow.inline(area.is_rtl()));
                area.settle(Input::Key(KeyEvent::new(key)), &send, window, cx);
            }
        };
        let element = element
            .on_a11y_action(AccessibleAction::Increment, nudge(Arrow::Right))
            .on_a11y_action(AccessibleAction::Decrement, nudge(Arrow::Left))
            .on_a11y_action(AccessibleAction::SetValue, {
                let (area, send) = (self.clone(), send.clone());
                move |data, window, cx| {
                    if let Some(x) = data.and_then(number) {
                        let [_, y] = area.value();
                        area.settle(Input::Set([x, y]), &send, window, cx);
                    }
                }
            })
            .on_key_down({
                let area = self.clone();
                move |event, window, cx| area.key(event, &send, window, cx)
            });
        let area = self.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            area.0.thumb.replace(Some(hitbox));
        };
        element.child(
            canvas(place, |_, (), _, _| {})
                .absolute()
                .inset_0()
                .size_full(),
        )
    }

    fn start(&self, surface: Hitbox, send: &Handler, window: &mut Window) {
        if self.locked() {
            return;
        }
        let begin = {
            let (area, send) = (self.clone(), send.clone());
            move |position, window: &mut Window, cx: &mut App| {
                // A touch may follow a key, which leaves nothing hovered.
                let on_thumb = area
                    .0
                    .thumb
                    .borrow()
                    .as_ref()
                    .is_some_and(|thumb| thumb.should_handle_scroll(window));
                // The thumb reaches past the edges of the surface.
                if on_thumb || surface.should_handle_scroll(window) {
                    area.press(position, &send, window, cx);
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
            let (area, send) = (self.clone(), send.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !area.is_dragging() {
                    return;
                }
                if event.dragging() {
                    area.drag(event.position, &send, window, cx);
                } else {
                    area.release(&send, window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (area, send) = (self.clone(), send.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    area.release(&send, window, cx);
                }
            }
        });
        let (area, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => area.drag(event.position, &send, window, cx),
                TouchPhase::Ended => area.release(&send, window, cx),
                TouchPhase::Cancelled => area.cancel(&send, window, cx),
            }
        });
    }
}

fn pair(point: Point<Pixels>) -> [f32; 2] {
    [point.x.as_f32(), point.y.as_f32()]
}

fn described(element: Stateful<Div>, area: &Area) -> Stateful<Div> {
    if area.is_disabled() {
        element.aria_description("Disabled")
    } else if area.is_read_only() {
        element.aria_description("Read only")
    } else {
        element
    }
}

fn key(stroke: &Keystroke) -> Option<KeyEvent> {
    let modifiers = stroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform {
        return None;
    }
    let mut event = KeyEvent::new(match stroke.key.as_str() {
        "left" => Key::Arrow(Arrow::Left),
        "right" => Key::Arrow(Arrow::Right),
        "up" => Key::Arrow(Arrow::Up),
        "down" => Key::Arrow(Arrow::Down),
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => return None,
    });
    event.modifiers.shift = modifiers.shift;
    Some(event)
}
