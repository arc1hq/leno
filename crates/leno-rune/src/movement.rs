//! Items that people drag, or move with the arrow keys. Keep a [`Model`] in the
//! state, bind each item with [`Area::item`], and draw it at [`Model::rect`].

use std::rc::Rc;

use leno::{
    Point, Rect,
    behavior::{
        movement::{self as core, Movement},
        roving::Arrow,
    },
    pattern::canvas::Button,
};
use rune::{Cursor, Drag, El, KeyEvent, Tx};

pub use leno::behavior::movement::{Grid, Guide};

use crate::gesture::{self, Gesture, Phase, Proposal, arrow, round, say};

/// The new top left corner of every item that moved.
pub type Change = core::Change<String>;

/// An item that people can move, or that others line up with.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub name: String,
    /// Left, top, width and height in the units of your data.
    pub rect: Rect,
    pub disabled: bool,
}

impl Item {
    pub fn new(key: impl Into<String>, name: impl Into<String>, rect: Rect) -> Self {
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
            align: 6.0,
            bounds: None,
        }
    }
}

/// What an item reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    key: String,
    options: Options,
    input: Input,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Press(Gesture),
    Arrow(Arrow, bool),
}

/// The drag of one group of items.
#[derive(Clone, Debug, Default)]
pub struct Model {
    core: Movement<String>,
    held: Option<String>,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where an item shows now. A dragged item is where the pointer has it.
    pub fn rect(&self, item: &Item) -> Rect {
        let [x, y, w, h] = item.rect;
        let [dx, dy] = self.core.offset(&item.key).unwrap_or_default();
        [x + dx, y + dy, w, h]
    }

    pub fn is_dragging(&self, key: &str) -> bool {
        self.core
            .draft()
            .is_some_and(|draft| draft.keys.iter().any(|at| at == key))
    }

    /// The lines that the moving items are on.
    pub fn guides(&self) -> &[Guide] {
        self.core.draft().map_or(&[], |draft| &draft.guides)
    }

    /// Apply an event. The selected items move together. Returns where they
    /// should go.
    pub fn on(
        &mut self,
        event: Event,
        items: &[Item],
        selected: &[String],
        tx: &mut Tx,
    ) -> Option<Proposal<Change>> {
        tx.instant();
        let Event {
            key,
            options,
            input,
        } = event;
        self.core.grid = options.grid;
        let movers = movers(&key, items, selected, options.bounds);
        match input {
            Input::Arrow(arrow, large) => {
                if !self.core.begin([0.0; 2], &movers) {
                    return None;
                }
                let by = options.grid.nudge(arrow, large);
                let by = core::together(&movers, by, options.grid);
                self.core.push(by);
                self.finish(&key, items, &movers)
            }
            Input::Press(gesture) => {
                let Gesture {
                    phase, window, alt, ..
                } = gesture;
                if !matches!(phase, Phase::Down(_)) && self.held.as_ref() != Some(&key) {
                    return None;
                }
                match phase {
                    Phase::Down(Button::Middle) => {}
                    Phase::Down(Button::Primary | Button::Touch) => {
                        if self.core.begin(window, &movers) {
                            self.held = Some(key);
                        }
                    }
                    Phase::Move if movers.is_empty() => self.stop(),
                    Phase::Move => {
                        let align = if alt { 0.0 } else { options.align };
                        self.drag(window, items, &movers, align);
                    }
                    Phase::Up => return self.finish(&key, items, &movers),
                    Phase::Cancel => self.stop(),
                    Phase::Escape => {
                        if self.core.draft().is_some() {
                            say("Cancelled.", tx);
                        }
                        self.stop();
                    }
                }
                None
            }
        }
    }

    fn stop(&mut self) {
        self.core.cancel();
        self.held = None;
    }

    fn drag(&mut self, at: Point, items: &[Item], movers: &[core::Item<String>], align: f32) {
        let (held, others): (Vec<_>, Vec<_>) = items
            .iter()
            .partition(|item| movers.iter().any(|at| at.key == item.key));
        let [held, others] = [held, others].map(|items| items.into_iter().map(|item| item.rect));
        let grid = self.core.grid;
        let within = align / grid.scale.max(0.001);
        self.core.snap(at, |_, offset| {
            core::land(movers, held, others, offset, grid, within)
        });
    }

    fn finish(
        &mut self,
        key: &str,
        items: &[Item],
        movers: &[core::Item<String>],
    ) -> Option<Proposal<Change>> {
        self.held = None;
        let change = self.core.release(movers)?;
        let name = items.iter().find(|item| item.key == key);
        let words = change.message(name.map_or("", |item| &item.name));
        Some(Proposal::new(change, words))
    }
}

/// The items that move with `key`, which comes first to land on the grid.
fn movers(
    key: &str,
    items: &[Item],
    selected: &[String],
    bounds: Option<Rect>,
) -> Vec<core::Item<String>> {
    let has = |key: &str| selected.iter().any(|at| at == key);
    let group = has(key);
    let mut movers: Vec<_> = items
        .iter()
        .filter(|item| !item.disabled)
        .filter(|item| item.key == key || (group && has(&item.key)))
        .map(|item| {
            let [x, y, w, h] = item.rect;
            let mut mover = core::Item::new(item.key.clone(), [x, y]);
            mover.bounds = bounds.map(|[left, top, bw, bh]| [left, top, bw - w, bh - h]);
            mover
        })
        .collect();
    match movers.iter().position(|item| item.key == key) {
        Some(at) => movers.swap(0, at),
        None => movers.clear(),
    }
    movers
}

/// The name and options that a group of items shares.
#[derive(Clone, Debug)]
pub struct Area {
    id: Rc<str>,
    options: Options,
}

impl Area {
    pub fn new(id: &str, options: Options) -> Self {
        Self {
            id: id.into(),
            options,
        }
    }

    pub fn item_key(&self, key: &str) -> String {
        gesture::inner(&self.id, "item", key)
    }

    /// Bind an item. Elements in it that take presses and keys keep them.
    pub fn item<S: 'static>(
        &self,
        element: El,
        item: &Item,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [x, y, ..] = model.rect(item).map(round);
        let own = self.item_key(&item.key);
        let element = element
            .key(own.clone())
            .role("group")
            .label(item.name.as_str())
            .a11y_value(format!("{x}, {y}"));
        if item.disabled {
            return element.disabled(true);
        }
        let options = self.options;
        let event = {
            let key = item.key.clone();
            move |input| Event {
                key: key.clone(),
                options,
                input,
            }
        };
        let (press, pressed) = (send.clone(), event.clone());
        let target = own.clone();
        element
            .focusable(true)
            .cursor(if model.is_dragging(&item.key) {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
                let gesture = Gesture::read(drag, tx);
                if matches!(gesture.phase, Phase::Down(_)) {
                    tx.focus(target.clone(), false);
                }
                press(s, pressed(Input::Press(gesture)), tx);
            })
            .chain_on_key(move |s: &mut S, key: &KeyEvent, tx| {
                let mods = key.mods;
                let held = mods.cmd || mods.ctrl || mods.logo || tx.focused() != Some(&own);
                let Some(arrow) = arrow(&key.key).filter(|_| !held) else {
                    return false;
                };
                send(s, event(Input::Arrow(arrow, mods.shift)), tx);
                true
            })
    }
}
