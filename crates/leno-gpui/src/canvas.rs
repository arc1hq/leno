//! An infinite surface with items that people arrange, resize and link. Keep a
//! [`Canvas`] in the view, describe every item with [`Canvas::layout`], bind
//! the surface with [`Canvas::bind`], and place the items that
//! [`visible`](leno::pattern::canvas::Canvas::visible) returns with
//! [`Canvas::item`].
//!
//! The surface is one Tab stop and sends each press to one behavior, so draw
//! its handles and ports without binding them. Controls inside an item keep
//! their own presses and keys. An element that takes no focus keeps its press by
//! stopping it.
//!
//! GPUI draws no element larger or smaller, so an item gets the size it has on
//! screen and its content follows the zoom on its own.

use std::{
    cell::{Cell, Ref, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    AccessibleAction, App, Bounds, CursorStyle, DispatchPhase, Div, FocusHandle, Hitbox,
    HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role,
    SharedString, Stateful, Window, canvas, div, prelude::*, px,
};
use leno::Rect;
pub use leno::pattern::canvas::{
    Canvas as Core, Cursor, Curve, Fit, Grid, Guide, Handle, Limits, Mode, Options, Padding, Reach,
    Target, Transform, Zoom,
};
use leno::pattern::canvas::{Input, Key, Modifiers, Press, Scene};
pub use leno::{Side, behavior::connect::Role as PortRole};
use web_time::Instant;

use crate::{
    announcer::Announcer,
    pointer::{self, Button, Event, Phase, Pointer, Take},
    resize::style,
    viewport::{arrow, measured, typed, wheel, zooms},
};

pub type Item = leno::pattern::canvas::Item<String>;
pub type Port = leno::pattern::canvas::Port<String>;
pub type End = leno::pattern::canvas::End<String>;
pub type Change = leno::pattern::canvas::Change<String>;

/// Whether a link may go from the first port, where it was started, to the
/// second.
pub type Joins = Rc<dyn Fn(&End, &End) -> bool>;

/// Receives what people did. Return whether you accept it. A new selection and
/// view already show, and need no answer.
pub type Handler = Rc<dyn Fn(&Change, &mut Window, &mut App) -> bool>;

struct State {
    focus: FocusHandle,
    core: RefCell<Core<String>>,
    items: RefCell<Vec<Item>>,
    joins: RefCell<Joins>,
    scopes: RefCell<HashMap<String, FocusHandle>>,
    inside: RefCell<Option<String>>,
    focused: Cell<bool>,
    pointer: Pointer,
    /// What a press would do where the pointer is.
    cursor: Cell<Cursor>,
    /// The items on screen. Each covers what is behind it.
    covers: RefCell<Vec<Hitbox>>,
    /// A control inside an item took the press that is going through.
    taken: Cell<bool>,
    /// The frame that moves the view is on its way.
    pulling: Cell<bool>,
    pulled: Cell<Option<Instant>>,
    announcer: Announcer,
}

/// A clonable handle to the view, the selection and the gesture of one canvas.
#[derive(Clone)]
pub struct Canvas(Rc<State>);

impl Canvas {
    pub fn new(cx: &App) -> Self {
        Self::with(Core::new(), cx)
    }

    /// Start with everything in view.
    pub fn fitted(cx: &App) -> Self {
        Self::with(Core::new().fitted(), cx)
    }

    /// Start from a view that you saved.
    pub fn viewed(transform: Transform, cx: &App) -> Self {
        Self::with(Core::new().viewed(transform), cx)
    }

    fn with(core: Core<String>, cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            core: RefCell::new(core),
            items: RefCell::default(),
            joins: RefCell::new(Rc::new(|_, _| false)),
            scopes: RefCell::default(),
            inside: RefCell::default(),
            focused: Cell::default(),
            pointer: Pointer::default(),
            cursor: Cell::new(Cursor::Arrow),
            covers: RefCell::default(),
            taken: Cell::default(),
            pulling: Cell::default(),
            pulled: Cell::default(),
            announcer: Announcer::default(),
        }))
    }

    /// What the canvas shows now: where items, ports and links are, the
    /// selection, the lasso and the guides.
    pub fn view(&self) -> Ref<'_, Core<String>> {
        self.0.core.borrow()
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Whether the surface has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Select from the app. The view stays as it is.
    pub fn select(&self, keys: impl IntoIterator<Item = String>, window: &mut Window) {
        self.0.core.borrow_mut().select(keys);
        window.refresh();
    }

    /// Zoom from the app, such as from a button. Announces the percentage.
    pub fn zoom(&self, zoom: Zoom, on_change: &Handler, window: &mut Window, cx: &mut App) {
        self.on(Input::Zoom(zoom), on_change, window, cx);
    }

    /// Match the model to the items of this render. Call it before drawing
    /// anything. Later items are in front.
    pub fn layout(&self, items: &[Item], joins: &Joins, options: Options) {
        let state = &self.0;
        state.items.replace(items.to_vec());
        state.joins.replace(joins.clone());
        let mut core = state.core.borrow_mut();
        core.options = options;
        let scene = Scene {
            items,
            joins: &|from, to| joins(from, to),
        };
        if core.sync(&scene) {
            state.pointer.end();
        }
        let lives = |key: &String| items.iter().any(|item| &item.key == key);
        state.scopes.borrow_mut().retain(|key, _| lives(key));
    }

    fn on(&self, input: Input<String>, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let reply = {
            let items = self.0.items.borrow();
            let joins = self.0.joins.borrow().clone();
            let scene = Scene {
                items: &items,
                joins: &|from, to| joins(from, to),
            };
            self.0.core.borrow_mut().on(input, &scene)
        };
        window.refresh();
        let mut accepted = true;
        for change in &reply.changes {
            let answer = send(change, window, cx);
            accepted &= answer || !change.is_proposal();
        }
        if let Some(words) = reply.say.filter(|_| accepted) {
            self.0.announcer.say(words, window);
        }
        reply.handled
    }

    /// Bind the surface. Call it before adding children, so that they take
    /// presses first.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        name: impl Into<SharedString>,
        on_change: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let state = &self.0;
        let focused = state.focus.is_focused(window);
        if state.focused.replace(focused) != focused {
            let input = if focused { Input::Focus } else { Input::Blur };
            self.on(input, on_change, window, cx);
        }
        if state.inside.borrow().is_some() && !state.focus.contains_focused(window, cx) {
            state.inside.take();
        }
        if self.view().follows(&state.items.borrow()) {
            let (this, send) = (self.clone(), on_change.clone());
            window.defer(cx, move |window, cx| {
                this.on(Input::Follow, &send, window, cx);
            });
        }
        self.pull(on_change, window);
        let read_only = self.view().options.read_only;
        element
            .relative()
            .overflow_hidden()
            .role(Role::ListBox)
            .aria_label(name)
            .when(read_only, |el| el.aria_description("Read only"))
            .track_focus(&state.focus)
            .on_key_down({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    if this.key(event, &send, window, cx) {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                }
            })
            .on_key_up({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    if event.keystroke.key == "space" && this.0.focus.is_focused(window) {
                        this.on(Input::SpaceUp, &send, window, cx);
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

    /// Move the view with each frame while something is held near an edge.
    fn pull(&self, on_change: &Handler, window: &Window) {
        let state = &self.0;
        if !self.view().pulls() {
            state.pulled.take();
            return;
        }
        if state.pulling.replace(true) {
            return;
        }
        let (this, send) = (self.clone(), on_change.clone());
        window.on_next_frame(move |window, cx| {
            this.0.pulling.set(false);
            let now = cx.background_executor().now();
            let last = this.0.pulled.replace(Some(now));
            let frames = last.map_or(1., |last| {
                now.saturating_duration_since(last).as_secs_f32() * 60.
            });
            this.on(Input::Pull { frames }, &send, window, cx);
        });
    }

    fn is_over(&self, surface: &Hitbox, window: &Window) -> bool {
        let covers = self.0.covers.borrow();
        surface.is_hovered(window) || covers.iter().any(|item| item.is_hovered(window))
    }

    fn probe(&self, on_change: &Handler) -> impl IntoElement + use<> {
        let (this, send) = (self.clone(), on_change.clone());
        let place = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            let rect = measured(bounds);
            let before = this.view().surface();
            if before.map(f32::to_bits) != rect.map(f32::to_bits) {
                // What is visible depends on the size, and so does a first fit.
                let (this, send) = (this.clone(), send.clone());
                window.defer(cx, move |window, cx| {
                    this.on(Input::Surface(rect), &send, window, cx);
                });
            }
            this.0.covers.borrow_mut().clear();
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (this, send) = (self.clone(), on_change.clone());
        let take: Take = Rc::new(move |event, window, cx| this.pointer(event, &send, window, cx));
        let this = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let at = pointer::spot(window.mouse_position());
            let cursor = this.view().cursor(at, &this.0.items.borrow());
            this.0.cursor.set(cursor);
            if let Some(style) = shape(cursor) {
                if this.0.pointer.is_down() {
                    window.set_window_cursor_style(style);
                } else {
                    window.set_cursor_style(style, &hitbox);
                }
            }
            let over = {
                let (this, hitbox) = (this.clone(), hitbox.clone());
                move |window: &Window| this.is_over(&hitbox, window)
            };
            let pointer = &this.0.pointer;
            pointer.listen_over(over.clone(), &hitbox, &take, window);
            // The cursor follows what is under the pointer, which is no element.
            let this = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                let at = pointer::spot(event.position);
                let now = this.view().cursor(at, &this.0.items.borrow());
                if now != cursor && over(window) {
                    window.refresh();
                }
            });
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    /// Covers what is behind an item, and notices a press that its content took.
    /// Goes below the content, which hears of the press first.
    fn cover(&self) -> impl IntoElement + use<> {
        let (this, drawn) = (self.clone(), self.clone());
        let place = move |bounds, window: &mut Window, _: &mut App| {
            let behavior = HitboxBehavior::BlockMouseExceptScroll;
            let hitbox = window.insert_hitbox(bounds, behavior);
            this.0.covers.borrow_mut().push(hitbox.clone());
            hitbox
        };
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let state = drawn.0;
            if let Some(style) = shape(state.cursor.get()) {
                window.set_cursor_style(style, &hitbox);
            }
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                {
                    // Whatever takes focus from a press says so this way.
                    state.taken.set(window.default_prevented());
                }
            });
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn pointer(&self, event: Event, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let Event {
            phase,
            at,
            modifiers,
        } = event;
        let id = pointer::ID;
        let input = match phase {
            Phase::Down(button) => {
                if self.0.taken.take() && button == Button::Primary {
                    return false;
                }
                let on_surface = {
                    let items = self.0.items.borrow();
                    let touch = button == Button::Touch;
                    touch && self.view().target(at, touch, &items) == Target::Surface
                };
                if on_surface {
                    // The system turns it into scrolling, which keeps its momentum.
                    return false;
                }
                self.0.focus.focus(window, cx);
                Input::Down(Press {
                    id,
                    at,
                    button,
                    add: modifiers.shift || modifiers.secondary(cx),
                })
            }
            Phase::Move => Input::Move {
                id,
                at,
                even: modifiers.shift,
                free: modifiers.alt,
            },
            Phase::Up => Input::Up(id),
            Phase::Cancel => Input::Cancel(id),
            Phase::Escape => {
                let escape = Input::Key(Key::Escape, Modifiers::default());
                self.on(escape, send, window, cx);
                Input::Cancel(id)
            }
        };
        self.on(input, send, window, cx)
    }

    fn key(&self, event: &KeyDownEvent, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let state = &self.0;
        let stroke = &event.keystroke;
        let plain = !stroke.modifiers.modified();
        if !state.focus.is_focused(window) {
            // A control inside an item passed the key on. Escape leaves the item.
            let leaves = stroke.key == "escape" && plain && state.inside.borrow().is_some();
            if leaves {
                state.focus.focus(window, cx);
                window.refresh();
            }
            return leaves;
        }
        if stroke.key == "f2" && plain {
            return self.enter(window, cx);
        }
        let command = stroke.modifiers.secondary(cx);
        if stroke.modifiers.control && !command {
            return false;
        }
        let key = match stroke.key.as_str() {
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "enter" => Key::Enter,
            "escape" => Key::Escape,
            "tab" => Key::Tab,
            "space" => Key::Space,
            "delete" | "backspace" => Key::Delete,
            other => match (arrow(other), typed(event)) {
                (Some(arrow), _) => Key::Arrow(arrow),
                (None, Some(char)) => Key::Char(char),
                (None, None) => return false,
            },
        };
        let once = matches!(key, Key::Enter | Key::Space | Key::Delete | Key::Escape);
        if event.is_held && once {
            return true;
        }
        let modifiers = Modifiers {
            shift: stroke.modifiers.shift,
            command,
            alt: stroke.modifiers.alt,
        };
        self.on(Input::Key(key, modifiers), send, window, cx)
    }

    /// Move focus to the first control in the current item.
    fn enter(&self, window: &mut Window, cx: &mut App) -> bool {
        let scope = {
            let core = self.view();
            let scopes = self.0.scopes.borrow();
            core.current().and_then(|key| scopes.get(key)).cloned()
        };
        let Some(scope) = scope else {
            return false;
        };
        scope.focus(window, cx);
        window.focus_next(cx);
        if scope.contains_focused(window, cx) && !scope.is_focused(window) {
            return true;
        }
        self.0.focus.focus(window, cx);
        false
    }

    /// Place an item and its content. Only draw the ones that are visible.
    pub fn item(
        &self,
        item: &Item,
        content: impl IntoElement,
        on_change: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let state = &self.0;
        let scope = state
            .scopes
            .borrow_mut()
            .entry(item.key.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        if scope.is_focused(window) {
            // Assistive technology focused the item, which the surface stands for.
            let (this, key) = (self.clone(), item.key.clone());
            let send = on_change.clone();
            window.defer(cx, move |window, cx| {
                this.0.focus.focus(window, cx);
                this.on(Input::Inside { key, reveal: true }, &send, window, cx);
            });
        } else if scope.contains_focused(window, cx)
            && state.inside.borrow().as_ref() != Some(&item.key)
        {
            state.inside.replace(Some(item.key.clone()));
            let input = Input::Inside {
                key: item.key.clone(),
                reveal: window.last_input_was_keyboard(),
            };
            let (this, send) = (self.clone(), on_change.clone());
            window.defer(cx, move |window, cx| {
                this.on(input, &send, window, cx);
            });
        }
        let core = self.view();
        let [x, y, w, h]: Rect = core.frame(core.rect(item));
        let items = state.items.borrow();
        let at = items.iter().position(|at| at.key == item.key);
        let name = format!("canvas:{}", item.key);
        div()
            .id(SharedString::from(item.key.clone()))
            .debug_selector(move || name)
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .track_focus(&scope)
            .role(Role::ListBoxOption)
            .aria_label(item.name.clone())
            .aria_selected(core.is_selected(&item.key))
            .aria_position_in_set(at.map_or(1, |at| at + 1))
            .aria_size_of_set(items.len())
            .when(item.locked, |el| el.aria_description("Locked"))
            .on_a11y_action(AccessibleAction::Click, {
                let (this, key) = (self.clone(), item.key.clone());
                let send = on_change.clone();
                move |_, window, cx| {
                    let key = key.clone();
                    this.on(Input::Inside { key, reveal: true }, &send, window, cx);
                }
            })
            .when(
                core.current() == Some(&item.key),
                Stateful::aria_active_descendant,
            )
            .child(self.cover())
            .child(content)
    }
}

fn shape(cursor: Cursor) -> Option<CursorStyle> {
    Some(match cursor {
        Cursor::Arrow => return None,
        Cursor::Grab => CursorStyle::OpenHand,
        Cursor::Grabbing | Cursor::Move => CursorStyle::ClosedHand,
        Cursor::Resize(cursor) => style(cursor),
        Cursor::Link => CursorStyle::Crosshair,
    })
}
