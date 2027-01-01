//! Items that people drag, or move with the arrow keys. Keep a [`Movement`] in
//! the view, describe every item with [`Movement::layout`], bind each with
//! [`Movement::item`], and draw it at [`Movement::rect`].

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    App, Bounds, CursorStyle, Div, FocusHandle, Hitbox, HitboxBehavior, KeyDownEvent, Modifiers,
    Pixels, SharedString, Stateful, Window, canvas, prelude::*,
};
pub use leno::behavior::movement::{Change, Grid, Guide};
use leno::{
    Point, Rect,
    behavior::movement::{self as core, Movement as Core},
};

use crate::{
    announcer::Announcer,
    pointer::{Button, Event, Phase, Pointer, Take},
    viewport::arrow,
};

/// An item that people can move, or that others line up with.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub name: SharedString,
    /// Left, top, width and height in the units of your data.
    pub rect: Rect,
    pub disabled: bool,
}

impl Item {
    pub fn new(key: impl Into<String>, name: impl Into<SharedString>, rect: Rect) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            rect,
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// The step to snap to, the step with Shift, and the zoom as its scale.
    pub grid: Grid,
    /// How near an edge or center of another item pulls, in screen units. Zero
    /// turns guides off. Alt ignores them for one drag.
    pub align: f32,
    /// Keeps items inside a box.
    pub bounds: Option<Rect>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            align: 6.,
            bounds: None,
        }
    }
}

/// What an item holds on to between renders.
#[derive(Clone)]
pub(crate) struct Grip {
    pub focus: FocusHandle,
    pub pointer: Pointer,
}

impl Grip {
    pub fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            pointer: Pointer::default(),
        }
    }
}

#[derive(Default)]
struct State {
    core: RefCell<Core<String>>,
    items: RefCell<Vec<Item>>,
    selected: RefCell<Vec<String>>,
    options: Cell<Options>,
    grips: RefCell<HashMap<String, Grip>>,
    held: RefCell<Option<String>>,
    announcer: Announcer,
}

/// A clonable handle to a group of items that move.
#[derive(Clone, Default)]
pub struct Movement(Rc<State>);

/// Receives the new top left corner of every item that moved. Return whether
/// you accept it.
pub type Handler = Rc<dyn Fn(&Change<String>, &mut Window, &mut App) -> bool>;

impl Movement {
    pub fn new() -> Self {
        Self::default()
    }

    /// Match the model to the items of this render. The selected ones move
    /// together. A drag ends when its item goes away.
    pub fn layout(&self, items: &[Item], selected: &[String], options: Options) {
        let state = &self.0;
        let lives = |key: &String| items.iter().any(|item| &item.key == key && !item.disabled);
        let gone = state.held.borrow().as_ref().is_some_and(|key| !lives(key));
        if gone {
            self.stop();
        }
        state.grips.borrow_mut().retain(|key, grip| {
            let lives = lives(key);
            if !lives {
                grip.pointer.end();
            }
            lives
        });
        state.items.replace(items.to_vec());
        state.selected.replace(selected.to_vec());
        state.options.set(options);
        state.core.borrow_mut().grid = options.grid;
    }

    /// Where an item shows now. A dragged item is where the pointer has it.
    pub fn rect(&self, item: &Item) -> Rect {
        let [x, y, w, h] = item.rect;
        let [dx, dy] = self.0.core.borrow().offset(&item.key).unwrap_or_default();
        [x + dx, y + dy, w, h]
    }

    pub fn is_dragging(&self, key: &str) -> bool {
        self.0.core.borrow().offset(&key.to_owned()).is_some()
    }

    /// The lines that the moving items are on.
    pub fn guides(&self) -> Vec<Guide> {
        let core = self.0.core.borrow();
        core.draft().map_or_default(|draft| draft.guides.clone())
    }

    /// The focus of an item that [`item`](Self::item) bound.
    pub fn focus_handle(&self, key: &str) -> Option<FocusHandle> {
        Some(self.0.grips.borrow().get(key)?.focus.clone())
    }

    fn movers(&self, key: &String) -> Vec<core::Item<String>> {
        let items = self.0.items.borrow();
        let selected = self.0.selected.borrow();
        let bounds = self.0.options.get().bounds;
        let group = selected.contains(key);
        let mut movers: Vec<_> = items
            .iter()
            .filter(|item| !item.disabled)
            .filter(|item| &item.key == key || (group && selected.contains(&item.key)))
            .map(|item| {
                let [x, y, w, h] = item.rect;
                let mut mover = core::Item::new(item.key.clone(), [x, y]);
                mover.bounds = bounds.map(|[left, top, bw, bh]| [left, top, bw - w, bh - h]);
                mover
            })
            .collect();
        if let Some(at) = movers.iter().position(|item| &item.key == key) {
            movers.swap(0, at);
        }
        movers
    }

    /// Bind an item. Call it before adding children, so that they take presses
    /// first.
    pub fn item(
        &self,
        element: Stateful<Div>,
        key: &str,
        on_move: &Handler,
        cx: &App,
    ) -> Stateful<Div> {
        let state = &self.0;
        let item = state.items.borrow().iter().find(|i| i.key == key).cloned();
        let Some(item) = item else {
            return element;
        };
        let [x, y, ..] = self.rect(&item).map(round);
        let element = element
            .aria_label(item.name.clone())
            .aria_value(format!("{x}, {y}"));
        if item.disabled {
            return element.aria_description("Disabled");
        }
        let grip = state
            .grips
            .borrow_mut()
            .entry(key.to_owned())
            .or_insert_with(|| Grip::new(cx))
            .clone();
        let (this, send, own) = (self.clone(), on_move.clone(), grip.focus.clone());
        let name = item.key.clone();
        let keys = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            if own.is_focused(window) && this.key(&name, event, &send, window, cx) {
                window.prevent_default();
                cx.stop_propagation();
            }
        };
        element
            .track_focus(&grip.focus)
            .on_key_down(keys)
            .child(self.probe(item.key, grip, on_move))
            .children(
                // One item speaks for all of them.
                (state.items.borrow().iter().find(|i| !i.disabled))
                    .is_some_and(|first| first.key == key)
                    .then(|| state.announcer.node())
                    .flatten(),
            )
    }

    fn probe(
        &self,
        key: String,
        Grip { focus, pointer }: Grip,
        on_move: &Handler,
    ) -> impl IntoElement + use<> {
        let place = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        };
        let (this, send) = (self.clone(), on_move.clone());
        let held = key.clone();
        let take: Take = Rc::new(move |event, window, cx| {
            if matches!(event.phase, Phase::Down(_)) {
                focus.focus(window, cx);
            }
            this.pointer(&key, event, &send, window, cx)
        });
        let this = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            if pointer.is_down() && this.is_dragging(&held) {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            } else {
                window.set_cursor_style(CursorStyle::OpenHand, &hitbox);
            }
            pointer.listen(&hitbox, &take, window);
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    fn pointer(
        &self,
        key: &String,
        event: Event,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        match event.phase {
            Phase::Down(Button::Middle) => return false,
            Phase::Down(Button::Primary | Button::Touch) => {
                let began = self.0.core.borrow_mut().begin(event.at, &self.movers(key));
                if began {
                    self.0.held.replace(Some(key.clone()));
                }
                return began;
            }
            Phase::Move => self.drag(key, event.at, event.modifiers.alt),
            Phase::Up => self.drop_items(key, send, window, cx),
            Phase::Cancel => self.stop(),
            Phase::Escape => {
                if self.is_dragging(key) {
                    self.0.announcer.say("Cancelled.", window);
                }
                self.stop();
            }
        }
        true
    }

    fn stop(&self) {
        self.0.core.borrow_mut().cancel();
        self.0.held.take();
    }

    fn drag(&self, key: &String, at: Point, free: bool) {
        let movers = self.movers(key);
        let items = self.0.items.borrow();
        let (held, others): (Vec<_>, Vec<_>) = items
            .iter()
            .partition(|item| movers.iter().any(|at| at.key == item.key));
        let [held, others] = [held, others].map(|items| items.into_iter().map(|item| item.rect));
        let Options { grid, align, .. } = self.0.options.get();
        let within = if free {
            0.
        } else {
            align / grid.scale.max(0.001)
        };
        self.0.core.borrow_mut().snap(at, |_, offset| {
            core::land(&movers, held, others, offset, grid, within)
        });
    }

    fn drop_items(&self, key: &String, send: &Handler, window: &mut Window, cx: &mut App) {
        self.0.held.take();
        let movers = self.movers(key);
        let change = self.0.core.borrow_mut().release(&movers);
        let Some(change) = change else {
            return;
        };
        if send(&change, window, cx) {
            let items = self.0.items.borrow();
            let name = items.iter().find(|item| &item.key == key);
            let name = name.map_or("", |item| item.name.as_str());
            if let Some(words) = change.message(name) {
                self.0.announcer.say(words, window);
            }
        }
        window.refresh();
    }

    fn key(
        &self,
        key: &String,
        event: &KeyDownEvent,
        send: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Modifiers {
            control,
            platform,
            shift,
            ..
        } = event.keystroke.modifiers;
        let Some(arrow) = arrow(&event.keystroke.key).filter(|_| !control && !platform) else {
            return false;
        };
        let grid = self.0.options.get().grid;
        let movers = self.movers(key);
        if self.0.core.borrow_mut().begin([0.; 2], &movers) {
            let by = core::together(&movers, grid.nudge(arrow, shift), grid);
            self.0.core.borrow_mut().push(by);
            self.drop_items(key, send, window, cx);
        }
        true
    }
}

/// At most one decimal, for speech.
pub(crate) fn round(n: f32) -> f32 {
    (n * 10.).round() / 10. + 0.
}
