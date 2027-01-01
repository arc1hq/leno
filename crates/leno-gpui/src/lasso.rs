//! A box that people draw over a surface to select what it touches. Keep a
//! [`Lasso`] in the view, bind the surface with [`Lasso::bind`], and draw
//! [`Lasso::rect`]. Give people another way to select with the keyboard, such
//! as a [`listbox`](crate::listbox).

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{App, Bounds, Div, Hitbox, HitboxBehavior, Pixels, Window, canvas, prelude::*};
use leno::{
    Rect,
    behavior::lasso::{Effect, Input, Lasso as Core},
};

use crate::{
    announcer::Announcer,
    pointer::{self, Button, Event, Phase, Pointer, Take},
    viewport::measured,
};

#[derive(Default)]
struct State {
    core: RefCell<Core<String>>,
    surface: Cell<Rect>,
    pointer: Pointer,
    announcer: Announcer,
}

/// A clonable handle to the box of one surface.
#[derive(Clone, Default)]
pub struct Lasso(Rc<State>);

/// Receives the new selection. Return whether you accept it.
pub type Handler = Rc<dyn Fn(&[String], &mut Window, &mut App) -> bool>;

impl Lasso {
    pub fn new() -> Self {
        Self::default()
    }

    /// The box being drawn, relative to the surface.
    pub fn rect(&self) -> Option<Rect> {
        self.0.core.borrow().draft().map(|draft| draft.rect)
    }

    /// What the box would select, or `None` when there is no box.
    pub fn touches(&self, key: &str) -> Option<bool> {
        let core = self.0.core.borrow();
        let draft = core.draft()?;
        Some(draft.keys.iter().any(|at| at == key))
    }

    /// Bind the surface. Each item is a key and its rectangle relative to the
    /// surface, and takes its own presses. Shift, or Command on a Mac and
    /// Control elsewhere, adds to `selected`.
    pub fn bind(
        &self,
        element: Div,
        items: Vec<(String, Rect)>,
        selected: &[String],
        on_select: &Handler,
    ) -> Div {
        let (this, selected, send) = (self.clone(), selected.to_vec(), on_select.clone());
        let take: Take = Rc::new(move |event, window, cx| {
            this.pointer(event, &items, &selected, &send, window, cx)
        });
        let this = self.clone();
        let place = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            this.0.surface.set(measured(bounds));
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let this = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            this.0.pointer.listen(&hitbox, &take, window);
        };
        element
            .relative()
            .child(canvas(place, listen).absolute().inset_0().size_full())
            .children(self.0.announcer.node())
    }

    fn pointer(
        &self,
        event: Event,
        items: &[(String, Rect)],
        selected: &[String],
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Event {
            phase,
            at,
            modifiers,
        } = event;
        let add = modifiers.shift || modifiers.secondary(cx);
        let pointer = pointer::ID;
        let input = match phase {
            Phase::Down(Button::Touch | Button::Middle) => return false,
            Phase::Down(Button::Primary) => {
                let [left, top, ..] = self.0.surface.get();
                let placed = items
                    .iter()
                    .map(|(key, [x, y, w, h])| (key.clone(), [x + left, y + top, *w, *h]));
                let placed: Vec<(String, Rect)> = placed.collect();
                let over = |(_, rect): &(String, Rect)| {
                    (0..2).all(|i| at[i] >= rect[i] && at[i] < rect[i] + rect[i + 2])
                };
                return !placed.iter().any(over)
                    && self.0.core.borrow_mut().begin(
                        pointer,
                        [left, top],
                        at,
                        placed,
                        selected,
                        add,
                    );
            }
            Phase::Move => Input::Move { pointer, at },
            Phase::Up => Input::Up(pointer),
            Phase::Cancel => Input::Cancel(pointer),
            Phase::Escape => Input::Escape,
        };
        let effect = self.0.core.borrow_mut().on(input);
        let keys = match effect {
            Effect::Select(keys) => keys,
            Effect::Click if !add && !selected.is_empty() => Vec::new(),
            Effect::Cancelled if phase == Phase::Escape => {
                self.0.announcer.say("Cancelled.", window);
                return true;
            }
            Effect::Click
            | Effect::Pass
            | Effect::Capture(_)
            | Effect::Drawing
            | Effect::Cancelled
            | Effect::Rejected => return true,
        };
        if send(&keys, window, cx) {
            let words = match keys.len() {
                0 => "Nothing selected.".to_owned(),
                count => format!("{count} selected."),
            };
            self.0.announcer.say(words, window);
        }
        true
    }
}
