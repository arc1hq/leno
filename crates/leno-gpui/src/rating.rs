//! Pick a score by pointing at stars. [`bind`] gives this render what to draw,
//! and [`Rating::control`] attaches the pointer, the keys and the value.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AccessibleAction, App, Bounds, DispatchPhase, Div, ElementId, Entity, FocusHandle, Hitbox,
    HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, SharedString, Stateful, TouchDragEvent, TouchPhase, Window,
    canvas, prelude::*,
};
use leno::pattern::rating::{self as pattern, Input, Key, Row};
pub use leno::pattern::rating::{Scale, fill, value_text};

use crate::slider::{key, number};

struct Store {
    rating: pattern::Rating,
    focus: FocusHandle,
    row: Rc<Cell<Bounds<Pixels>>>,
    /// The preview that the app knows of.
    told: Option<f32>,
}

type Send = Rc<dyn Fn(&Option<f32>, &mut Window, &mut App)>;

/// A rating in one render.
#[derive(Clone)]
#[must_use]
pub struct Rating {
    store: Entity<Store>,
    scale: Scale,
    value: Option<f32>,
    rtl: bool,
    disabled: bool,
    shown: f32,
    focus: FocusHandle,
    preview: Option<Send>,
}

/// `value` is the saved score, and `None` is no score. `rtl` puts the first
/// star at the right.
pub fn bind(
    id: impl Into<ElementId>,
    scale: Scale,
    value: Option<f32>,
    rtl: bool,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> Rating {
    let store = window.use_keyed_state((id.into(), "rating"), cx, |_, cx| Store {
        rating: pattern::Rating::new(scale),
        focus: cx.focus_handle(),
        row: Rc::default(),
        told: None,
    });
    let (shown, focus) = store.update(cx, |store, _| {
        store.rating.set_scale(scale);
        if disabled {
            store.rating.on(Input::Cancel, value);
            store.rating.on(Input::Leave, value);
        }
        (store.rating.shown(value), store.focus.clone())
    });
    Rating {
        store,
        scale,
        value,
        rtl,
        disabled,
        shown,
        focus,
        preview: None,
    }
}

impl Rating {
    /// The score to draw: the one under the pointer, or else the saved one.
    /// [`fill`] says how much of each star it covers.
    pub fn shown(&self) -> f32 {
        self.shown
    }

    /// Hear which score the pointer previews, and `None` once it previews none. Call
    /// this before [`control`](Self::control).
    pub fn on_preview(
        mut self,
        on_preview: impl Fn(&Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.preview = Some(Rc::new(on_preview));
        self
    }

    /// Whether it has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.focus.is_focused(window)
    }

    /// Bind the row of stars. They must share its width evenly, so put the space
    /// between two stars inside them. Give the element an accessible name.
    /// `words` say the saved score, such as [`value_text`]. `on_change` receives
    /// each new score.
    pub fn control(
        &self,
        element: Stateful<Div>,
        words: impl Into<SharedString>,
        on_change: impl Fn(&Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let element = element
            .role(Role::Slider)
            .aria_numeric_value(self.value.unwrap_or(0.).into())
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(self.scale.max().into())
            .aria_numeric_value_step(self.scale.step().into())
            .aria_value(words);
        if self.disabled {
            return element.aria_description("Disabled").child(self.settle());
        }
        let send: Send = Rc::new(on_change);
        let act = |input: Input| {
            let (rating, send) = (self.clone(), send.clone());
            move |_: Option<&_>, window: &mut Window, cx: &mut App| {
                rating.on(input, &send, window, cx);
            }
        };
        let (keyed, set, drawn) = (self.clone(), self.clone(), self.clone());
        let (on_key, on_set, on_pointer) = (send.clone(), send.clone(), send.clone());
        let row = self.store.clone();
        let place = move |bounds, window: &mut Window, cx: &mut App| {
            row.read(cx).row.set(bounds);
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        element
            .child(self.settle())
            .track_focus(&self.focus.clone().tab_stop(true))
            .on_key_down(move |event, window, cx| keyed.key(event, &on_key, window, cx))
            .on_a11y_action(AccessibleAction::Increment, act(Input::Key(Key::More)))
            .on_a11y_action(AccessibleAction::Decrement, act(Input::Key(Key::Less)))
            .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                if let Some(score) = data.and_then(number) {
                    set.on(Input::Set(score), &on_set, window, cx);
                }
            })
            .child(
                canvas(place, move |_, area, window, _| {
                    drawn.point(&area, &on_pointer, window);
                    drawn.follow(&on_pointer, window);
                })
                .absolute()
                .inset_0()
                .size_full(),
            )
    }

    fn on(&self, input: Input, send: &Send, window: &mut Window, cx: &mut App) {
        let (change, moved) = self.store.update(cx, |store, _| {
            let before = store.rating.clone();
            let change = store.rating.on(input, self.value);
            (change, before != store.rating)
        });
        if moved {
            window.refresh();
        }
        if let Some(change) = change {
            send(&change.score, window, cx);
        }
        self.tell(window, cx);
    }

    fn tell(&self, window: &mut Window, cx: &mut App) {
        let Some(preview) = &self.preview else {
            return;
        };
        let news = self.store.update(cx, |store, _| {
            let now = store.rating.previewing();
            (std::mem::replace(&mut store.told, now) != now).then_some(now)
        });
        if let Some(now) = news {
            preview(&now, window, cx);
        }
    }

    /// A render can end a preview, such as one that disables the rating.
    fn settle(&self) -> impl IntoElement + use<> {
        let rating = self.clone();
        canvas(
            |_, _, _| {},
            move |_, (), window, cx| {
                let store = rating.store.read(cx);
                if store.told != store.rating.previewing() {
                    window.defer(cx, move |window, cx| rating.tell(window, cx));
                }
            },
        )
        .absolute()
        .size_0()
    }

    fn row(&self, cx: &App) -> Row {
        let bounds = self.store.read(cx).row.get();
        let [x, y] = at(bounds.origin);
        let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
        Row {
            bounds: [x, y, width, height],
            rtl: self.rtl,
        }
    }

    fn held(&self, cx: &App) -> bool {
        self.store.read(cx).rating.dragging()
    }

    fn key(&self, event: &KeyDownEvent, send: &Send, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let plain = !stroke.modifiers.modified();
        let input = match stroke.key.as_str() {
            "escape" if plain && self.held(cx) => Input::Cancel,
            "delete" | "backspace" if plain && self.scale.is_clearable() => Input::Clear,
            _ => match key(stroke, self.rtl) {
                Some(key) => Input::Key(key),
                None => return,
            },
        };
        self.on(input, send, window, cx);
        window.prevent_default();
        cx.stop_propagation();
    }

    /// Preview under the pointer, and start a press.
    fn point(&self, area: &Hitbox, send: &Send, window: &mut Window) {
        let begin = {
            let (rating, send, area) = (self.clone(), send.clone(), area.clone());
            move |position, window: &mut Window, cx: &mut App| {
                // A touch may follow a key, which leaves nothing hovered.
                if !area.should_handle_scroll(window) {
                    return;
                }
                let (at, row) = (at(position), rating.row(cx));
                rating.focus.focus(window, cx);
                rating.on(Input::Down { at, row }, &send, window, cx);
                window.prevent_default();
                cx.stop_propagation();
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
        window.on_mouse_event({
            let (rating, send, area) = (self.clone(), send.clone(), area.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button.is_some() {
                    return;
                }
                let input = if area.is_hovered(window) {
                    let (at, row) = (at(event.position), rating.row(cx));
                    Input::Hover { at, row }
                } else {
                    Input::Leave
                };
                rating.on(input, &send, window, cx);
            }
        });
        let (rating, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                rating.on(Input::Leave, &send, window, cx);
            }
        });
    }

    /// Follow a press anywhere, including outside the window.
    fn follow(&self, send: &Send, window: &mut Window) {
        window.on_mouse_event({
            let (rating, send) = (self.clone(), send.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !rating.held(cx) {
                    return;
                }
                let at = at(event.position);
                let input = if event.dragging() {
                    Input::Move(at)
                } else {
                    Input::Up(at)
                };
                rating.on(input, &send, window, cx);
            }
        });
        window.on_mouse_event({
            let (rating, send) = (self.clone(), send.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    rating.on(Input::Up(at(event.position)), &send, window, cx);
                }
            }
        });
        let (rating, send) = (self.clone(), send.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let at = at(event.position);
            let input = match event.phase {
                TouchPhase::Started => return,
                TouchPhase::Moved => Input::Move(at),
                TouchPhase::Ended => Input::Up(at),
                TouchPhase::Cancelled => Input::Cancel,
            };
            rating.on(input, &send, window, cx);
        });
    }
}

fn at(point: Point<Pixels>) -> [f32; 2] {
    [point.x.as_f32(), point.y.as_f32()]
}
