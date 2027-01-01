//! An image with a frame around the part to keep. Keep an [`ImageCropper`] in
//! the view and the crop in your own data. Describe both with
//! [`ImageCropper::layout`], bind the surface with [`ImageCropper::bind`], and
//! draw the image and the frame where [`ImageCropper::image`] and
//! [`ImageCropper::frame`] say.
//!
//! The surface is one Tab stop and takes every press, so draw the frame and its
//! handles without binding them.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, Div, FocusHandle, Hitbox, HitboxBehavior, KeyDownEvent,
    MouseMoveEvent, Pixels, Role, SharedString, Stateful, Window, canvas, prelude::*,
};
use leno::Rect;
pub use leno::pattern::image_cropper::{Change, Crop, Options, Reason, Zoom};
use leno::pattern::image_cropper::{Cropper, Cursor, Input, Key, Modifiers};

use crate::{
    announcer::Announcer,
    pointer::{self, Event, Phase, Pointer, Take},
    resize::style,
    viewport::{arrow, measured, typed, wheel},
};

const KEYS: &str = "Arrow keys move the frame, and with Alt resize it. Plus and minus zoom.";

struct State {
    focus: FocusHandle,
    core: RefCell<Cropper>,
    crop: Cell<Crop>,
    pointer: Pointer,
    announcer: Announcer,
}

/// A clonable handle to the zoom and the drag of one image.
#[derive(Clone)]
pub struct ImageCropper(Rc<State>);

/// Receives the crop that people asked for. Return whether you accept it.
pub type Handler = Rc<dyn Fn(&Change, &mut Window, &mut App) -> bool>;

/// Ends a drag when the surface goes away, which would miss the release.
struct Shown(ImageCropper);

impl Drop for Shown {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

impl ImageCropper {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            core: RefCell::new(Cropper::new(Options::new([0; 2]))),
            crop: Cell::default(),
            pointer: Pointer::default(),
            announcer: Announcer::default(),
        }))
    }

    /// Match the model to the crop and the image of this render.
    pub fn layout(&self, crop: Crop, options: Options) {
        let state = &self.0;
        state.crop.set(crop);
        state.core.borrow_mut().options = options;
        if options.disabled {
            self.let_go();
        }
    }

    fn let_go(&self) {
        let state = &self.0;
        state.pointer.end();
        for input in [Input::Cancel, Input::SpaceUp] {
            state.core.borrow_mut().on(input, state.crop.get());
        }
    }

    /// The crop to show now, which a drag may be changing.
    pub fn crop(&self) -> Crop {
        self.0.core.borrow().crop(self.0.crop.get())
    }

    /// Where the frame is, relative to the surface. `None` until the surface was
    /// drawn once.
    pub fn frame(&self) -> Option<Rect> {
        self.0.core.borrow().frame(self.0.crop.get())
    }

    /// Where the whole image is, relative to the surface. It may reach outside.
    pub fn image(&self) -> Option<Rect> {
        self.0.core.borrow().image(self.0.crop.get())
    }

    /// The zoom, where 1 shows the whole image.
    pub fn zoom(&self) -> f32 {
        self.0.core.borrow().zoom(self.0.crop.get())
    }

    /// How far the image zooms in now.
    pub fn max_zoom(&self) -> f32 {
        self.0.core.borrow().max_zoom()
    }

    /// Whether a pointer changes the crop now. Show lines at the thirds.
    pub fn is_dragging(&self) -> bool {
        self.0.core.borrow().is_dragging()
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Whether the surface has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Zoom from the app, such as from a slider or a button.
    pub fn zoom_to(&self, zoom: Zoom, on_change: &Handler, window: &mut Window, cx: &mut App) {
        self.on(Input::Zoom(zoom), on_change, window, cx);
    }

    /// Ask for the largest crop, and show the whole image.
    pub fn reset(&self, on_change: &Handler, window: &mut Window, cx: &mut App) {
        self.on(Input::Reset, on_change, window, cx);
    }

    fn on(&self, input: Input, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let state = &self.0;
        let reply = state.core.borrow_mut().on(input, state.crop.get());
        window.refresh();
        let accepted = reply
            .change
            .is_none_or(|change| self.propose(&change, send, window, cx));
        if let Some(words) = reply.say.filter(|_| accepted) {
            state.announcer.say(words, window);
        }
        reply.handled
    }

    fn propose(&self, change: &Change, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let accepted = send(change, window, cx);
        if accepted {
            // More input may come before the next render.
            self.0.crop.set(change.crop);
        }
        accepted
    }

    /// Bind the surface. Call it before adding children, so that they take
    /// presses first.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        name: impl Into<SharedString>,
        on_change: &Handler,
        window: &Window,
    ) -> Stateful<Div> {
        let state = &self.0;
        let disabled = state.core.borrow().options.disabled;
        let element = element
            .relative()
            .overflow_hidden()
            .role(Role::Group)
            .aria_label(name)
            .aria_value(self.crop().to_string())
            .aria_description(if disabled { "Disabled" } else { KEYS })
            .child(self.probe(on_change))
            .children(state.announcer.node());
        if disabled {
            return element;
        }
        if !state.focus.is_focused(window) {
            self.let_go_of_space();
        }
        element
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
                let this = self.clone();
                move |event, window, _| {
                    if event.keystroke.key == "space" {
                        this.let_go_of_space();
                        window.refresh();
                    }
                }
            })
            .on_scroll({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    let (delta, unit) = wheel(event);
                    let at = pointer::spot(event.position);
                    if this.on(Input::Wheel { delta, unit, at }, &send, window, cx) {
                        cx.stop_propagation();
                    }
                }
            })
            .on_pinch({
                let (this, send) = (self.clone(), on_change.clone());
                move |event, window, cx| {
                    let input = Input::Magnify {
                        factor: 1. + event.delta,
                        at: pointer::spot(event.position),
                    };
                    if this.on(input, &send, window, cx) {
                        cx.stop_propagation();
                    }
                }
            })
    }

    fn let_go_of_space(&self) {
        let state = &self.0;
        (state.core.borrow_mut()).on(Input::SpaceUp, state.crop.get());
    }

    fn probe(&self, on_change: &Handler) -> impl IntoElement + use<> {
        let this = self.clone();
        let place = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            window.with_global_id("shown".into(), |id, window| {
                window.with_element_state(id, |shown: Option<Shown>, _| {
                    let same = shown.filter(|shown| Rc::ptr_eq(&shown.0.0, &this.0));
                    ((), same.unwrap_or_else(|| Shown(this.clone())))
                });
            });
            let state = &this.0;
            let mut core = state.core.borrow_mut();
            let (before, rect) = (core.surface(), measured(bounds));
            core.on(Input::Surface(rect), state.crop.get());
            let size = |rect: Rect| [rect[2], rect[3]].map(f32::to_bits);
            if size(before) != size(rect) {
                // The image and the frame were placed for another size.
                window.defer(cx, |window, _| window.refresh());
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (this, send) = (self.clone(), on_change.clone());
        let take: Take = Rc::new(move |event, window, cx| this.pointer(event, &send, window, cx));
        let this = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let cursor = this.cursor(pointer::spot(window.mouse_position()));
            if let Some(style) = shape(cursor) {
                if this.0.pointer.is_down() {
                    window.set_window_cursor_style(style);
                } else {
                    window.set_cursor_style(style, &hitbox);
                }
            }
            this.0.pointer.listen(&hitbox, &take, window);
            // The cursor follows what is under the pointer, which is no element.
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                let now = this.cursor(pointer::spot(event.position));
                if now != cursor && hitbox.is_hovered(window) {
                    window.refresh();
                }
            });
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn cursor(&self, at: leno::Point) -> Cursor {
        self.0.core.borrow().cursor(at, self.0.crop.get())
    }

    fn pointer(&self, event: Event, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let Event {
            phase,
            at,
            modifiers,
        } = event;
        let input = match phase {
            Phase::Down(button) => Input::Down { at, button },
            Phase::Move => Input::Move {
                at,
                even: modifiers.shift,
            },
            Phase::Up => Input::Up,
            Phase::Cancel => Input::Cancel,
            Phase::Escape => Input::Key(Key::Escape, Modifiers::default()),
        };
        let handled = self.on(input, send, window, cx);
        if handled && matches!(phase, Phase::Down(_)) {
            self.0.focus.focus(window, cx);
        }
        handled
    }

    fn key(&self, event: &KeyDownEvent, send: &Handler, window: &mut Window, cx: &mut App) -> bool {
        let stroke = &event.keystroke;
        if !self.0.focus.is_focused(window) {
            return false;
        }
        let key = match stroke.key.as_str() {
            "home" => Key::Home,
            "space" => Key::Space,
            other => match (arrow(other), typed(event)) {
                (Some(arrow), _) => Key::Arrow(arrow),
                (None, Some(char)) => Key::Char(char),
                (None, None) => return false,
            },
        };
        let gpui::Modifiers {
            control,
            alt,
            shift,
            platform,
            ..
        } = stroke.modifiers;
        let modifiers = Modifiers {
            shift,
            command: control || platform,
            alt,
        };
        self.on(Input::Key(key, modifiers), send, window, cx)
    }
}

fn shape(cursor: Cursor) -> Option<CursorStyle> {
    Some(match cursor {
        Cursor::Arrow => return None,
        Cursor::Grab => CursorStyle::OpenHand,
        Cursor::Grabbing => CursorStyle::ClosedHand,
        Cursor::Cross => CursorStyle::Crosshair,
        Cursor::Resize(cursor) => style(cursor),
    })
}
