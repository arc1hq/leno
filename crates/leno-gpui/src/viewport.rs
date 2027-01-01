//! A surface that people pan and zoom. Keep a [`Viewport`] in the view, bind
//! the surface with [`Viewport::bind`], and place what is on it with
//! [`Viewport::item`].
//!
//! GPUI draws no element larger or smaller, so an item gets the size it has on
//! screen and its content follows [`Transform::zoom`] on its own.

use std::{
    cell::{Cell, Ref, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, Div, ElementId, FocusHandle, Hitbox, HitboxBehavior, KeyDownEvent,
    Modifiers, Pixels, Role, ScrollDelta, ScrollEvent, SharedString, Stateful, Window, canvas, div,
    prelude::*, px,
};
pub use leno::behavior::viewport::{Change, Fit, Input, Padding, Transform, Unit};
use leno::{
    Point, Rect,
    behavior::{
        roving::Arrow,
        viewport::{Effect, Viewport as Core},
    },
};

use crate::{
    announcer::Announcer,
    pointer::{self, Button, Event, Phase, Pointer, Take},
    scope::Scope,
};

struct State {
    focus: FocusHandle,
    core: RefCell<Core>,
    space: Cell<bool>,
    pointer: Pointer,
    announcer: Announcer,
    inside: RefCell<Option<ElementId>>,
}

/// A clonable handle to what one surface shows.
#[derive(Clone)]
pub struct Viewport(Rc<State>);

/// Hears about a view that the surface already shows, such as to save it.
pub type Handler = Rc<dyn Fn(&Change, &mut Window, &mut App)>;

pub(crate) fn measured(bounds: Bounds<Pixels>) -> Rect {
    [
        bounds.origin.x.as_f32(),
        bounds.origin.y.as_f32(),
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    ]
}

/// How far a wheel or trackpad went, positive to the right and down.
pub(crate) fn wheel(event: &ScrollEvent) -> (Point, Unit) {
    match event.delta {
        ScrollDelta::Pixels(by) => ([-by.x.as_f32(), -by.y.as_f32()], Unit::Pixel),
        ScrollDelta::Lines(by) => ([-by.x, -by.y], Unit::Line),
    }
}

/// Control zooms everywhere, and Command does on a Mac.
pub(crate) fn zooms(modifiers: Modifiers) -> bool {
    modifiers.control || modifiers.platform
}

pub(crate) fn arrow(key: &str) -> Option<Arrow> {
    Some(match key {
        "left" => Arrow::Left,
        "right" => Arrow::Right,
        "up" => Arrow::Up,
        "down" => Arrow::Down,
        _ => return None,
    })
}

/// The character a key types, with Shift applied.
pub(crate) fn typed(event: &KeyDownEvent) -> Option<char> {
    let stroke = &event.keystroke;
    let text = stroke.key_char.as_deref().unwrap_or(&stroke.key);
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

impl Viewport {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            core: RefCell::new(Core::new([0.; 4])),
            space: Cell::default(),
            pointer: Pointer::default(),
            announcer: Announcer::default(),
            inside: RefCell::default(),
        }))
    }

    /// Zoom between these factors. The default is from 0.1 to 4.
    #[must_use]
    pub fn limits(self, min: f32, max: f32) -> Self {
        self.0.core.borrow_mut().set_limits(min, max);
        self
    }

    /// The offset, the zoom and the conversions between both spaces.
    pub fn view(&self) -> Ref<'_, Core> {
        self.0.core.borrow()
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Change the view from the app, such as with [`Input::Fit`] or
    /// [`Input::Reveal`].
    pub fn send(&self, input: Input, on_change: &Handler, window: &mut Window, cx: &mut App) {
        self.on(input, on_change, window, cx);
    }

    fn on(&self, input: Input, on_change: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let effect = self.0.core.borrow_mut().on(input);
        window.refresh();
        if let Effect::Changed(change) = effect {
            if let Some(percent) = change.announce_percent() {
                self.0.announcer.say(format!("{percent}%"), window);
            }
            on_change(&change, window, cx);
        }
        effect != Effect::Pass
    }

    /// Bind the surface. Call it before adding children, so that they take
    /// presses first. Elements that should not pan stop the press.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        name: impl Into<SharedString>,
        on_change: &Handler,
        window: &Window,
    ) -> Stateful<Div> {
        let state = &self.0;
        if !state.focus.is_focused(window) && state.space.replace(false) {
            state.core.borrow_mut().on(Input::Space {
                held: false,
                claimed: false,
            });
        }
        let percent = (self.view().transform().zoom * 100.).round();
        element
            .relative()
            .overflow_hidden()
            .role(Role::Group)
            .aria_label(name)
            .aria_value(format!("{percent}%"))
            .track_focus(&state.focus)
            .on_key_down({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| this.key(event, &send, window, cx)
            })
            .on_key_up({
                let this = self.clone();
                move |event, window, _| {
                    if event.keystroke.key == "space" && this.0.space.replace(false) {
                        this.0.core.borrow_mut().on(Input::Space {
                            held: false,
                            claimed: false,
                        });
                        window.refresh();
                    }
                }
            })
            .on_scroll({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    let (delta, unit) = wheel(event);
                    let input = Input::Wheel {
                        delta,
                        unit,
                        zoom: zooms(event.modifiers),
                        at: pointer::spot(event.position),
                    };
                    this.on(input, &send, window, cx);
                    cx.stop_propagation();
                }
            })
            .on_pinch({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    let input = Input::Magnify {
                        factor: 1. + event.delta,
                        at: pointer::spot(event.position),
                    };
                    this.on(input, &send, window, cx);
                    cx.stop_propagation();
                }
            })
            .child(self.probe(on_change))
            .children(state.announcer.node())
    }

    fn key(&self, event: &KeyDownEvent, send: &Handler, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let Modifiers {
            control,
            alt,
            platform,
            shift,
            ..
        } = stroke.modifiers;
        // Keys typed into a field on the surface belong to the field.
        if !self.0.focus.is_focused(window) || control || alt || platform {
            return;
        }
        let input = if let Some(arrow) = arrow(&stroke.key) {
            Input::Arrow { arrow, page: shift }
        } else {
            match stroke.key.as_str() {
                "pageup" => Input::Arrow {
                    arrow: if shift { Arrow::Left } else { Arrow::Up },
                    page: true,
                },
                "pagedown" => Input::Arrow {
                    arrow: if shift { Arrow::Right } else { Arrow::Down },
                    page: true,
                },
                "space" => {
                    self.0.space.set(true);
                    Input::Space {
                        held: true,
                        claimed: false,
                    }
                }
                _ => match typed(event) {
                    Some(key) => Input::Key { key, at: None },
                    None => return,
                },
            }
        };
        if self.on(input, send, window, cx) {
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    fn probe(&self, on_change: &Handler) -> impl IntoElement + use<> {
        let (this, send) = (self.clone(), on_change.clone());
        let place = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            this.0.core.borrow_mut().set_surface(measured(bounds));
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let this = self.clone();
        let take: Take = Rc::new(move |event, window, cx| this.pointer(event, &send, window, cx));
        let this = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            if this.0.pointer.is_down() {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            } else if this.0.space.get() {
                window.set_cursor_style(CursorStyle::OpenHand, &hitbox);
            }
            this.0.pointer.listen(&hitbox, &take, window);
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn pointer(&self, event: Event, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let Event { phase, at, .. } = event;
        let id = pointer::ID;
        let input = match phase {
            // The system turns a touch into scrolling, which keeps its momentum.
            Phase::Down(Button::Touch) => return false,
            Phase::Down(button) => {
                self.0.focus.focus(window, cx);
                Input::Down {
                    id,
                    at,
                    middle: button == Button::Middle,
                    over_item: false,
                }
            }
            Phase::Move => Input::Move { id, at },
            Phase::Up => Input::Up(id),
            Phase::Cancel | Phase::Escape => Input::Cancel(id),
        };
        self.on(input, send, window, cx)
    }

    /// Place content at `rect` on the surface. It comes into view when a key
    /// moves focus into it.
    pub fn item(
        &self,
        id: impl Into<ElementId>,
        rect: Rect,
        content: impl IntoElement,
        on_change: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let id = id.into();
        let scope = window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle());
        let scope = scope.read(cx).clone();
        let within = scope.contains_focused(window, cx);
        let was = self.0.inside.borrow().as_ref() == Some(&id);
        if within && !was {
            self.0.inside.replace(Some(id.clone()));
            if window.last_input_was_keyboard() {
                let (this, send) = (self.clone(), on_change.clone());
                window.defer(cx, move |window, cx| {
                    this.on(Input::reveal(rect), &send, window, cx);
                });
            }
        } else if was && !within {
            self.0.inside.take();
        }
        let Transform { offset, zoom } = self.view().transform();
        let [x, y, w, h] = rect;
        div()
            .id(id)
            .absolute()
            .left(px(x * zoom + offset[0]))
            .top(px(y * zoom + offset[1]))
            .w(px(w * zoom))
            .h(px(h * zoom))
            .child(Scope::new(&scope, content))
    }
}
