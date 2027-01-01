//! A box that people resize by its edges and corners, or move. Keep a
//! [`Resize`] in the view for each box, describe the box with
//! [`Resize::layout`], draw it at [`Resize::rect`], and bind each handle with
//! [`Resize::handle`].

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, Div, FocusHandle, Hitbox, HitboxBehavior, KeyDownEvent, Pixels, Role,
    SharedString, Stateful, Window, canvas, prelude::*,
};
pub use leno::behavior::{
    movement::Grid,
    resize::{Cursor, Handle, Limits},
};
use leno::{
    Rect,
    behavior::{
        resize::Resize as Core,
        roving::{Key, KeyEvent, Modifiers},
    },
};

use crate::{
    announcer::Announcer,
    movement::{Grip, round},
    pointer::{Button, Event, Phase, Take},
    viewport::arrow,
};

pub type Change = leno::behavior::resize::Change<()>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    /// The step to snap to, the step with Shift, and the zoom as its scale.
    pub grid: Grid,
    /// The smallest and largest size, a box to stay in, and a fixed ratio. Shift
    /// keeps the ratio of the box for one drag.
    pub limits: Limits,
    pub disabled: bool,
}

#[derive(Default)]
struct State {
    core: RefCell<Core<()>>,
    name: RefCell<SharedString>,
    rect: Cell<Rect>,
    grips: RefCell<Vec<(Handle, Grip)>>,
    announcer: Announcer,
}

/// A clonable handle to the size of one box.
#[derive(Clone, Default)]
pub struct Resize(Rc<State>);

/// Receives the new box. Return whether you accept it.
pub type Handler = Rc<dyn Fn(&Change, &mut Window, &mut App) -> bool>;

pub(crate) fn style(cursor: Cursor) -> CursorStyle {
    // GPUI names its diagonal cursors by the other corner than CSS does.
    match cursor {
        Cursor::Vertical => CursorStyle::ResizeUpDown,
        Cursor::Horizontal => CursorStyle::ResizeLeftRight,
        Cursor::NorthEastSouthWest => CursorStyle::ResizeUpLeftDownRight,
        Cursor::NorthWestSouthEast => CursorStyle::ResizeUpRightDownLeft,
        Cursor::Move => CursorStyle::OpenHand,
    }
}

impl Resize {
    pub fn new() -> Self {
        Self::default()
    }

    /// Match the model to the box of this render.
    pub fn layout(&self, name: impl Into<SharedString>, rect: Rect, options: Options) {
        let state = &self.0;
        state.name.replace(name.into());
        state.rect.set(rect);
        let mut core = state.core.borrow_mut();
        core.grid = options.grid;
        core.limits = options.limits;
        core.disabled = options.disabled;
        if options.disabled {
            core.cancel();
            for (_, grip) in state.grips.borrow().iter() {
                grip.pointer.end();
            }
        }
    }

    /// Where the box shows now, with a drag applied.
    pub fn rect(&self) -> Rect {
        let rect = self.0.rect.get();
        (self.0.core.borrow())
            .shown(&(), Some(rect))
            .unwrap_or(rect)
    }

    /// The handle that a pointer drags.
    pub fn dragging(&self) -> Option<Handle> {
        self.0.core.borrow().draft().map(|draft| draft.handle)
    }

    /// The focus of a handle that [`handle`](Self::handle) bound.
    pub fn focus_handle(&self, handle: Handle) -> Option<FocusHandle> {
        let grips = self.0.grips.borrow();
        let (_, grip) = grips.iter().find(|(at, _)| *at == handle)?;
        Some(grip.focus.clone())
    }

    fn grip(&self, handle: Handle, cx: &App) -> Grip {
        let mut grips = self.0.grips.borrow_mut();
        if let Some((_, grip)) = grips.iter().find(|(at, _)| *at == handle) {
            return grip.clone();
        }
        let grip = Grip::new(cx);
        grips.push((handle, grip.clone()));
        grip
    }

    /// Bind a handle. Place it over [`Handle::area`]. [`Handle::Move`] binds
    /// the box itself, which the arrow keys then move.
    pub fn handle(
        &self,
        element: Stateful<Div>,
        handle: Handle,
        on_resize: &Handler,
        cx: &App,
    ) -> Stateful<Div> {
        let [x, y, w, h] = self.rect().map(round);
        let element = if handle == Handle::Move {
            element
                .role(Role::Group)
                .aria_label(self.0.name.borrow().clone())
                .aria_value(format!("{x}, {y}, {w} by {h}"))
        } else {
            element
                .role(Role::Button)
                .aria_label(handle.label())
                .aria_value(format!("{w} by {h}"))
        };
        if self.0.core.borrow().disabled {
            return element.aria_description("Disabled");
        }
        let grip = self.grip(handle, cx);
        let (this, send, own) = (self.clone(), on_resize.clone(), grip.focus.clone());
        let speaks = self.0.grips.borrow().first().map(|(at, _)| *at) == Some(handle);
        element
            .track_focus(&grip.focus)
            .on_key_down(move |event, window, cx| {
                if own.is_focused(window) && this.key(handle, event, &send, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(self.probe(handle, grip, on_resize))
            // One handle speaks for all of them.
            .children(speaks.then(|| self.0.announcer.node()).flatten())
    }

    fn probe(
        &self,
        handle: Handle,
        Grip { focus, pointer }: Grip,
        on_resize: &Handler,
    ) -> impl IntoElement + use<> {
        let place = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (this, send) = (self.clone(), on_resize.clone());
        let take: Take = Rc::new(move |event, window, cx| {
            let taken = this.pointer(handle, event, &send, window, cx);
            if taken && matches!(event.phase, Phase::Down(_)) {
                focus.focus(window, cx);
            }
            taken
        });
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            let cursor = style(handle.cursor());
            if pointer.is_down() {
                window.set_window_cursor_style(if handle == Handle::Move {
                    CursorStyle::ClosedHand
                } else {
                    cursor
                });
            } else {
                window.set_cursor_style(cursor, &hitbox);
            }
            pointer.listen(&hitbox, &take, window);
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn pointer(
        &self,
        handle: Handle,
        event: Event,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let mut core = self.0.core.borrow_mut();
        match event.phase {
            Phase::Down(Button::Middle) => return false,
            Phase::Down(Button::Primary | Button::Touch) => {
                return core.begin((), self.0.rect.get(), handle, event.at);
            }
            Phase::Move => {
                if core.update(event.at, event.modifiers.shift) {
                    core.settle();
                }
            }
            Phase::Up => {
                let change = core.finish();
                drop(core);
                if let Some(change) = change {
                    self.propose(&change, send, window, cx);
                }
            }
            Phase::Cancel => core.cancel(),
            Phase::Escape => {
                if core.draft().is_some() {
                    self.0.announcer.say("Cancelled.", window);
                }
                core.cancel();
            }
        }
        true
    }

    fn propose(&self, change: &Change, send: &Handler, window: &mut Window, cx: &mut App) {
        if send(change, window, cx) {
            let words = change.message(&self.0.name.borrow());
            self.0.announcer.say(words, window);
        }
        window.refresh();
    }

    fn key(
        &self,
        handle: Handle,
        event: &KeyDownEvent,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let stroke = &event.keystroke;
        let key = match stroke.key.as_str() {
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "home" => Key::Home,
            "end" => Key::End,
            other => match arrow(other) {
                Some(arrow) => Key::Arrow(arrow),
                None => return false,
            },
        };
        let gpui::Modifiers {
            control,
            alt,
            shift,
            platform,
            ..
        } = stroke.modifiers;
        let event = KeyEvent {
            modifiers: Modifiers {
                shift,
                command: control || platform,
                alt,
            },
            ..KeyEvent::new(key)
        };
        let change = {
            let core = self.0.core.borrow();
            if core.active() {
                return true;
            }
            core.key((), self.0.rect.get(), handle, event)
        };
        if let Some(change) = change {
            self.propose(&change, send, window, cx);
            return true;
        }
        // At its limit, a handle still keeps the arrow from scrolling the page.
        let [dx, dy] = match key {
            Key::Arrow(arrow) => Grid::default().nudge(arrow, false),
            Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Other => return false,
        };
        let off_axis = match handle.cursor() {
            Cursor::Vertical => dx != 0.,
            Cursor::Horizontal => dy != 0.,
            Cursor::NorthEastSouthWest | Cursor::NorthWestSouthEast | Cursor::Move => false,
        };
        !off_axis && !alt && !control && !platform
    }
}
