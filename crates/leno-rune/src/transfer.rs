//! Columns of cards that move by pointer and keyboard. Keep a [`Model`] in app
//! state. It holds the current card, the selection and the move in progress.
//! The app keeps the cards, and saves each [`Event::Move`] it agrees with.
//! [`Model::layout`] gives the parts of one view. Call [`Model::poll`] from
//! Rune's poll hook.
//!
//! A finger that rests on a card picks it up, and one that moves scrolls. Moved
//! sideways on a card, it scrolls the board without a glide at the end.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leno::behavior::auto_scroll::{AutoScroll, Inset, Scroller};
use leno::behavior::drag::{Preview, THRESHOLD, threshold};
use leno::behavior::reorder::{Handling, Key as Press, KeyEvent as Stroke};
use leno::pattern::board::{Board as Core, Event as Step, transfer_message};
use leno::{Ms, Point, Rect};
use rune::{
    Direction, Drag, El, Key, KeyEvent, Live, LiveRegion, Phase, PointerKind, Tx, a11y, col, el,
};

use crate::listbox::{modifiers, selected};
use crate::overlay;
use crate::scroll_area::{Axis, ScrollArea, Side};

/// A finished move. `value` has the keys of every column as they would be.
pub type Change = leno::pattern::board::Change<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Unique across the board.
    pub key: String,
    /// The name that is announced.
    pub label: String,
    pub disabled: bool,
}

impl Card {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub key: String,
    pub title: String,
    pub cards: Vec<Card>,
}

impl Column {
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        cards: impl IntoIterator<Item = Card>,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            cards: cards.into_iter().collect(),
        }
    }
}

/// What the app should do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A card was clicked, or Enter was pressed on it.
    Open(String),
    /// Save a move. Without it in the next columns the cards go back after a
    /// second. [`Model::refuse`] puts them back at once.
    Move(Change),
}

/// Whether a column, the second key, takes a card.
pub type Accepts = Rc<dyn Fn(&str, &str) -> bool>;

pub type Handler<S> = Rc<dyn Fn(&mut S, Event, &mut Tx)>;

/// The board for one view.
pub struct Options<S> {
    /// The key of the element that takes focus. It must be unique in the window.
    pub id: String,
    pub name: String,
    pub columns: Vec<Column>,
    pub disabled: bool,
    /// Without this every column takes every card.
    pub accepts: Option<Accepts>,
    pub on_event: Handler<S>,
}

/// A card that a pointer pressed.
#[derive(Clone, Copy, Debug)]
struct Grip {
    from: Point,
    at: Point,
    preview: Preview,
    dragged: bool,
    /// A finger rested on the card, so a drag of its own follows.
    rested: bool,
    rtl: bool,
}

#[derive(Default)]
struct State {
    id: String,
    core: Core<String, String>,
    columns: Vec<Column>,
    area: ScrollArea,
    view: Rect,
    lanes: HashMap<String, Lane>,
    places: HashMap<String, Rect>,
    press: Option<(String, Grip)>,
    /// Where the board was scrolled when a finger landed on it.
    swiped: f32,
    pull: AutoScroll<Option<String>>,
    pulled: f64,
    /// The last announcement, until it was made. The number makes each a new one.
    said: (usize, Option<String>),
    clock: f64,
}

/// A column and the part of it that scrolls, as laid out.
#[derive(Clone, Default)]
struct Lane {
    area: ScrollArea,
    bounds: Rect,
    view: Rect,
}

/// The current card, the selection and the scrolling of one board. Clones share
/// the same board.
#[derive(Clone)]
pub struct Model {
    state: Rc<RefCell<State>>,
    /// The top left of the card under the pointer.
    at: Live<[f32; 2]>,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Model")
            .field("current", &self.current())
            .field("selected", &self.selected())
            .finish_non_exhaustive()
    }
}

/// The length of the frame that [`AutoScroll`] steps by.
const FRAME: f64 = 1.0 / 60.0;

/// How far a finger may wander and still tap.
const SLOP: f32 = 8.0;

fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The element key of a card.
pub fn card_key(id: &str, card: &str) -> String {
    format!("{id}-card-{}", escaped(card))
}

/// The element key of a column.
pub fn column_key(id: &str, column: &str) -> String {
    format!("{id}-column-{}", escaped(column))
}

/// The element key of the part of a column that scrolls.
pub fn list_key(id: &str, column: &str) -> String {
    format!("{id}-list-{}", escaped(column))
}

/// The element key of the view that scrolls the columns sideways.
pub fn view_key(id: &str) -> String {
    format!("{id}-columns")
}

impl Model {
    pub fn new() -> Self {
        Self {
            state: Rc::default(),
            at: Live::new([0.0; 2]),
        }
    }

    /// The card that the next key acts on.
    pub fn current(&self) -> Option<String> {
        self.state.borrow().core.current().cloned()
    }

    /// The selected cards, which move together.
    pub fn selected(&self) -> Vec<String> {
        self.state.borrow().core.selected().to_vec()
    }

    /// Replace the selection.
    pub fn select<K: Into<String>>(&self, keys: impl IntoIterator<Item = K>) {
        let keys = keys.into_iter().map(Into::into).collect();
        self.state.borrow_mut().core.select(keys);
    }

    /// The sideways scrolling of the board.
    pub fn area(&self) -> ScrollArea {
        self.state.borrow().area.clone()
    }

    /// The scrolling of one column, once it was laid out.
    pub fn column_area(&self, column: &str) -> Option<ScrollArea> {
        let state = self.state.borrow();
        state.lanes.get(column).map(|lane| lane.area.clone())
    }

    /// Put back every move that the app has not saved, in the handler or later.
    pub fn refuse(&self) {
        let mut state = self.state.borrow_mut();
        let steps = state.core.refuse();
        state.note(&steps);
    }

    /// Put back a move that the app left unanswered, and scroll under a finger
    /// that holds a card. Returns whether the view changed.
    pub fn poll(&self, tx: &mut Tx) -> bool {
        let mut state = self.state.borrow_mut();
        state.clock = tx.clock();
        let now = Ms::secs(tx.clock());
        let due = state.core.wake_at().is_some_and(|due| due <= now);
        if due {
            let steps = state.core.wake(now);
            state.note(&steps);
        }
        // Rune repeats the last move of a mouse, but not of a finger that rested.
        let rested = state.press.as_ref().is_some_and(|(_, grip)| grip.rested);
        if !rested || !state.core.dragging() || state.pulled >= tx.clock() {
            return due;
        }
        let before = state.core.lists().to_vec();
        let steps = state.drag();
        state.note(&steps);
        if state.pull(true, tx) {
            tx.wake_after(Duration::ZERO);
        }
        let moved = state.core.lists() != before;
        if moved {
            tx.animated();
        }
        due || moved
    }

    /// Match the model to the columns of this view.
    pub fn layout<S: 'static>(&self, options: Options<S>) -> Parts<S> {
        let Options {
            id,
            name,
            columns,
            disabled,
            accepts,
            on_event,
        } = options;
        let state = &mut *self.state.borrow_mut();
        let lists = columns.iter().map(|column| {
            let keys = column.cards.iter().map(|card| card.key.clone());
            (column.key.clone(), keys.collect())
        });
        let lists = lists.collect();
        let cards = || columns.iter().flat_map(|column| &column.cards);
        let fixed = cards().filter(|card| disabled || card.disabled);
        let fixed = fixed.map(|card| card.key.clone()).collect();
        state
            .places
            .retain(|key, _| cards().any(|card| card.key == *key));
        state
            .lanes
            .retain(|key, _| columns.iter().any(|column| column.key == *key));
        for column in &columns {
            state.lanes.entry(column.key.clone()).or_default();
        }
        state.columns = columns;
        state.id.clone_from(&id);
        state
            .core
            .accept(move |card, column| accepts.as_ref().is_none_or(|takes| takes(card, column)));
        let steps = state.core.sync(lists, fixed, Ms::secs(state.clock));
        state.note(&steps);
        if !state.core.dragging() {
            state.pull.stop();
            // What was held went away.
            state.press.take_if(|(_, grip)| grip.dragged);
        }
        Parts(Rc::new(Bound {
            model: self.clone(),
            id,
            name,
            disabled,
            on_event,
        }))
    }
}

impl State {
    /// Keep what to announce for the next view.
    fn note(&mut self, steps: &[Step<String, String>]) {
        for step in steps {
            let Step::Say(message) = step else { continue };
            let mut cards = self.columns.iter().flat_map(|column| &column.cards);
            let card = cards.find(|card| card.key == message.key);
            let label = card.map_or(&message.key, |card| &card.label);
            let to = &message.place.to;
            let column = self.columns.iter().find(|column| column.key == *to);
            let title = column.map_or(to, |column| &column.title);
            let words = transfer_message(message, label, title);
            self.said = (self.said.0.wrapping_add(1), Some(words));
        }
    }

    /// The enabled card under a point.
    fn card_at(&self, at: Point) -> Option<(String, Rect)> {
        let cards = self.columns.iter().flat_map(|column| &column.cards);
        cards.filter(|card| !card.disabled).find_map(|card| {
            let place = *self.places.get(&card.key)?;
            inside(place, at).then(|| (card.key.clone(), place))
        })
    }

    /// Move what the pointer holds to where it is. The nearest point where the
    /// board shows counts, since columns scrolled out of view take nothing.
    fn drag(&mut self) -> Vec<Step<String, String>> {
        let Some((_, grip)) = &self.press else {
            return Vec::new();
        };
        let at = clamped(self.view, grip.at);
        let (lanes, places) = (&self.lanes, &self.places);
        self.core.drag(
            at,
            |column| lanes.get(column).map(|lane| lane.bounds),
            |card| places.get(card).copied(),
        )
    }

    /// Scroll the column and the board while a card is held near an edge.
    /// Returns whether something scrolled.
    fn pull(&mut self, repeat: bool, tx: &mut Tx) -> bool {
        let Some((_, grip)) = &self.press else {
            return false;
        };
        let (id, rtl) = (&self.id, grip.rtl);
        let at = clamped(self.view, grip.at);
        let now = tx.clock();
        let passed = if repeat { now - self.pulled } else { FRAME };
        self.pulled = now;
        #[expect(clippy::cast_possible_truncation, reason = "a few frames")]
        let frames = (passed / FRAME).clamp(0.0, 3.0) as f32;
        let hit = self.lanes.iter().find(|(_, lane)| {
            let [left, _, width, _] = lane.bounds;
            (left..=left + width).contains(&at[0])
        });
        let hit = hit.map(|(key, _)| key.clone());
        let mut scrollers: Vec<_> = self
            .lanes
            .iter()
            .map(|(key, lane)| Scroller {
                key: Some(key.clone()),
                parent: Some(None),
                bounds: lane.view,
                inset: Inset::default(),
                offset: [0.0, lane.area.offset()[1]],
                limit: [0.0, lane.area.reach(Side::Vertical)],
            })
            .collect();
        // Rune counts from the start of a line, and the core from its left.
        let reach = self.area.reach(Side::Horizontal);
        let start = self.area.offset()[0];
        scrollers.push(Scroller {
            key: None,
            parent: None,
            bounds: self.view,
            inset: Inset::default(),
            offset: [if rtl { reach - start } else { start }, 0.0],
            limit: [reach, 0.0],
        });
        self.pull.update(at);
        let steps = self.pull.tick(Some(&hit), &scrollers);
        for step in &steps {
            let [x, y] = step.by.map(|by| by * frames);
            if let Some(key) = &step.key {
                if let Some(lane) = self.lanes.get(key) {
                    tx.scroll_to_y(list_key(id, key), lane.area.offset()[1] + y);
                }
            } else {
                tx.scroll_to_x(view_key(id), if rtl { start - x } else { start + x });
            }
        }
        !steps.is_empty()
    }
}

struct Bound<S> {
    model: Model,
    id: String,
    name: String,
    disabled: bool,
    on_event: Handler<S>,
}

/// The parts of one view, to bind to elements. A clone is cheap.
pub struct Parts<S>(Rc<Bound<S>>);

impl<S> Clone for Parts<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S: 'static> Parts<S> {
    fn read<T>(&self, get: impl FnOnce(&State) -> T) -> T {
        get(&self.0.model.state.borrow())
    }

    /// The columns to draw with their cards, held cards where they would land.
    pub fn columns(&self) -> Vec<(String, Vec<String>)> {
        self.read(|state| state.core.lists().to_vec())
    }

    /// Whether this card moves now. Under a pointer, draw a gap for it.
    pub fn is_held(&self, card: &str) -> bool {
        self.read(|state| state.core.is_held(&card.to_owned()))
    }

    /// Whether a pointer holds cards, and not the keyboard.
    pub fn is_dragging(&self) -> bool {
        self.read(|state| state.core.dragging())
    }

    /// Whether the next key acts on this card.
    pub fn is_current(&self, card: &str) -> bool {
        self.read(|state| state.core.current().is_some_and(|key| key == card))
    }

    pub fn is_selected(&self, card: &str) -> bool {
        self.read(|state| state.core.selected().iter().any(|key| key == card))
    }

    /// Whether a column would take the held cards. Always `true` while none is held.
    pub fn takes(&self, column: &str) -> bool {
        self.read(|state| state.core.takes(&column.to_owned()))
    }

    /// Bind the element around the [`Self::view`]. It takes focus.
    pub fn root(&self, element: El) -> El {
        let bound = &self.0;
        let element = element
            .key(&bound.id)
            .role("group")
            .role_description_static("board")
            .label(bound.name.as_str())
            .children(self.voice());
        if bound.disabled {
            return element.disabled(true);
        }
        let current = bound.model.current();
        let (keys, focus, act) = (self.clone(), self.clone(), self.clone());
        element
            .active_descendant(current.map_or_else(String::new, |key| card_key(&bound.id, &key)))
            .focusable(true)
            .no_focus_ring()
            .on_focus_change(move |s: &mut S, inside, tx| {
                let steps = {
                    let mut state = focus.0.model.state.borrow_mut();
                    match (inside, tx.focus_visible()) {
                        (false, _) => state.core.blur(),
                        (true, true) => state.core.focus(),
                        // A pointer already picks its own card.
                        (true, false) => Vec::new(),
                    }
                };
                focus.apply(s, steps, tx);
            })
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                tx.focused() == Some(&keys.0.id) && keys.key(s, event, tx)
            })
            .on_a11y_action(move |s: &mut S, key, action, tx| {
                let card = act.read(|state| {
                    let mut cards = state.columns.iter().flat_map(|column| &column.cards);
                    let card = cards.find(|card| card_key(&act.0.id, &card.key) == key);
                    card.map(|card| card.key.clone())
                });
                let Some(card) = card.filter(|_| action == a11y::Action::Click) else {
                    return false;
                };
                tx.focus(act.0.id.clone(), false);
                act.press(s, &card, false, tx);
                true
            })
    }

    /// Announce what happened, also when a new view found it out.
    fn voice(&self) -> Option<El> {
        let serial = self.read(|state| state.said.0);
        let model = self.0.model.clone();
        (serial > 0).then(|| {
            el().key(format!("{}-said-{serial}", self.0.id))
                .absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .a11y_hidden()
                .on_mount(move |_: &mut S, tx: &mut Tx| {
                    if let Some(words) = model.state.borrow_mut().said.1.take() {
                        tx.announce(words, LiveRegion::Polite);
                    }
                    tx.live_only();
                })
        })
    }

    /// Scroll the columns sideways inside `element`, when they do not fit.
    pub fn view(&self, element: El, columns: El) -> El {
        let key = view_key(&self.0.id);
        let model = self.0.model.clone();
        let area = model.area();
        area.viewport(element, &key, Axis::Horizontal, columns)
            .focusable(false)
            .chain_on_layout_tx(move |_: &mut S, rect, tx| {
                model.state.borrow_mut().view = rect;
                tx.live_only();
            })
    }

    /// Bind a column with its heading. It takes a drop anywhere.
    pub fn column(&self, element: El, column: &str) -> El {
        let (model, key) = (self.0.model.clone(), column.to_owned());
        element
            .key(column_key(&self.0.id, column))
            .on_layout_any(move |rect, tx| {
                if let Some(lane) = model.state.borrow_mut().lanes.get_mut(&key) {
                    lane.bounds = rect;
                }
                tx.live_only();
            })
    }

    /// Scroll the cards of a column inside `element`, which needs a bounded
    /// height. Give it the results of [`Self::card`] in `cards`.
    pub fn list(&self, element: El, column: &str, cards: El) -> El {
        let bound = &self.0;
        let key = list_key(&bound.id, column);
        let Some(area) = bound.model.column_area(column) else {
            return element.child(cards);
        };
        let title = self.read(|state| {
            let found = state.columns.iter().find(|each| each.key == column);
            found.map_or_else(|| column.to_owned(), |each| each.title.clone())
        });
        // Around the view it would not be the parent of the cards.
        let cards = cards.key(format!("{key}-cards")).role("list").label(title);
        let cards = if bound.disabled {
            cards
        } else {
            self.draggable(cards)
        };
        let (model, column) = (bound.model.clone(), column.to_owned());
        area.viewport(element, &key, Axis::Vertical, cards)
            .focusable(false)
            .chain_on_layout_tx(move |_: &mut S, rect, tx| {
                if let Some(lane) = model.state.borrow_mut().lanes.get_mut(&column) {
                    lane.view = rect;
                }
                tx.live_only();
            })
    }

    /// The list hears the pointer for its cards, because a card that moves to
    /// another column is a new element there.
    fn draggable(&self, cards: El) -> El {
        let (drag, rest) = (self.clone(), self.clone());
        cards
            // A finger that moves up or down scrolls.
            .touch_drag_axis(true)
            .on_drag(move |s: &mut S, event: &mut Drag, tx| drag.drag(s, event, false, tx))
            .long_press_pointer_kinds([PointerKind::Touch])
            .on_long_press_drag(move |s: &mut S, event: &mut Drag, tx| {
                rest.drag(s, event, true, tx);
            })
    }

    /// Bind a card. An element inside that takes presses keeps them.
    pub fn card(&self, element: El, card: &str) -> El {
        let bound = &self.0;
        let state = bound.model.state.borrow();
        let found = state.core.lists().iter().find_map(|(_, cards)| {
            let row = cards.iter().position(|key| key == card)?;
            Some((row, cards.len()))
        });
        let (row, total) = found.unwrap_or_default();
        let mut cards = state.columns.iter().flat_map(|column| &column.cards);
        let face = cards.find(|each| each.key == card);
        let (model, key) = (bound.model.clone(), card.to_owned());
        let element = element
            .key(card_key(&bound.id, card))
            .role("listitem")
            .label(face.map_or_else(|| card.to_owned(), |face| face.label.clone()))
            .position_in_set(row.saturating_add(1), total)
            .on_layout_any(move |rect, tx| {
                model.state.borrow_mut().places.insert(key.clone(), rect);
                tx.live_only();
            });
        let element = selected(element, state.core.selected().iter().any(|key| key == card));
        if bound.disabled || face.is_none_or(|face| face.disabled) {
            element.disabled(true)
        } else {
            element.a11y_actions(&[a11y::Action::Click])
        }
    }

    /// The card under the pointer, above everything else. `face` gets its key
    /// and how many cards move, and fills the size that the card had. Put the
    /// result anywhere in the view.
    pub fn preview(&self, face: impl FnOnce(&str, usize) -> El) -> Option<El> {
        let state = self.0.model.state.borrow();
        let (cards, key) = state.core.held().filter(|_| state.core.dragging())?;
        let (_, grip) = state.press.as_ref()?;
        let [_, _, width, height] = grip.preview.at(grip.at);
        let id = format!("{}-preview", self.0.id);
        let face = col()
            .key(&id)
            .absolute(0.0, 0.0)
            .size(width, height)
            .live_offset(&self.0.model.at)
            // The gap already stands for the card.
            .a11y_hidden()
            .inert()
            .transition(rune::Transition::none())
            .child(face(key, cards.len()));
        Some(overlay::surface(&id, face))
    }

    /// Carry out what the board decided. The app may call the model from its handler.
    fn apply(&self, s: &mut S, steps: Vec<Step<String, String>>, tx: &mut Tx) {
        let bound = &self.0;
        bound.model.state.borrow_mut().note(&steps);
        for step in steps {
            let event = match step {
                Step::Show(card) => {
                    self.show(&card, tx);
                    continue;
                }
                Step::Say(_) => continue,
                Step::Open(card) => Event::Open(card),
                Step::Move(change) => Event::Move(change),
            };
            (bound.on_event)(s, event, tx);
        }
        let mut state = bound.model.state.borrow_mut();
        state.clock = tx.clock();
        if let Some(due) = state.core.wake_at() {
            tx.wake_at(due.as_secs());
        }
    }

    fn show(&self, card: &str, tx: &mut Tx) {
        let id = &self.0.id;
        for (column, cards) in self.columns() {
            if cards.iter().any(|key| key == card) {
                tx.scroll_into_view_in(view_key(id), column_key(id, &column));
                tx.scroll_into_view_in(list_key(id, &column), card_key(id, card));
            }
        }
    }

    fn press(&self, s: &mut S, card: &str, select: bool, tx: &mut Tx) {
        let card = card.to_owned();
        let steps = self.0.model.state.borrow_mut().core.press(&card, select);
        self.apply(s, steps, tx);
    }

    fn drag(&self, s: &mut S, event: &mut Drag, rested: bool, tx: &mut Tx) {
        let bound = &self.0;
        let at = event.window_point();
        let rtl = event.direction() == Direction::Rtl;
        {
            let mut state = bound.model.state.borrow_mut();
            // A finger that rests ends the drag that it began when it landed.
            if state.press.as_ref().is_some_and(|(_, grip)| grip.rested) && !rested {
                tx.live_only();
                return;
            }
            state.clock = tx.clock();
        }
        match event.phase {
            Phase::Down => {
                tx.focus(bound.id.clone(), false);
                let mut state = bound.model.state.borrow_mut();
                state.swiped = state.area.offset()[0];
                state.press = state.card_at(at).map(|(key, place)| {
                    let grip = Grip {
                        from: at,
                        at,
                        preview: Preview::new(place, at),
                        dragged: false,
                        rested,
                        rtl,
                    };
                    (key, grip)
                });
                drop(state);
                if rested {
                    self.grab(s, tx);
                }
            }
            Phase::Move if event.touch() && !rested => {
                let mut state = bound.model.state.borrow_mut();
                if event.dx.hypot(event.dy) > SLOP {
                    // No longer a tap, even if the finger comes back.
                    state.press = None;
                    let moved = if rtl { -event.dx } else { event.dx };
                    tx.scroll_to_x(view_key(&bound.id), state.swiped - moved);
                }
                tx.live_only();
            }
            Phase::Move => {
                let start = {
                    let mut state = bound.model.state.borrow_mut();
                    let Some((_, grip)) = &mut state.press else {
                        tx.live_only();
                        return;
                    };
                    grip.at = at;
                    !grip.dragged && threshold(grip.from, at, THRESHOLD)
                };
                if start {
                    self.grab(s, tx);
                }
                self.follow(s, rested, start, tx);
            }
            Phase::Up => self.release(s, event, rested, tx),
        }
    }

    fn grab(&self, s: &mut S, tx: &mut Tx) {
        let bound = &self.0;
        let steps = {
            let mut state = bound.model.state.borrow_mut();
            let Some((key, grip)) = &mut state.press else {
                return;
            };
            grip.dragged = true;
            let key = key.clone();
            state.core.grab(&key)
        };
        self.place();
        self.apply(s, steps, tx);
    }

    /// Put the preview under the pointer.
    fn place(&self) {
        let model = &self.0.model;
        if let Some((_, grip)) = &model.state.borrow().press {
            let [left, top, ..] = grip.preview.at(grip.at);
            model.at.set([left, top]);
        }
    }

    fn follow(&self, s: &mut S, rested: bool, start: bool, tx: &mut Tx) {
        let bound = &self.0;
        if !self.is_dragging() {
            tx.live_only();
            return;
        }
        self.place();
        let (steps, moved, pulls) = {
            let mut state = bound.model.state.borrow_mut();
            let before = state.core.lists().to_vec();
            let steps = state.drag();
            let moved = state.core.lists() != before;
            let pulls = !rested && state.pull(tx.drag_repeat(), tx);
            (steps, moved, pulls)
        };
        if pulls {
            tx.drag_repeat_next_frame();
        }
        if rested {
            // The poll hook scrolls.
            tx.wake_after(Duration::ZERO);
        }
        if moved {
            // The cards around the gap step aside.
            tx.animated();
        } else if !start && steps.is_empty() {
            tx.live_only();
        }
        self.apply(s, steps, tx);
    }

    fn release(&self, s: &mut S, event: &Drag, rested: bool, tx: &mut Tx) {
        let bound = &self.0;
        let press = bound.model.state.borrow_mut().press.take();
        let Some((key, grip)) = press else {
            tx.live_only();
            return;
        };
        if self.is_dragging() {
            let now = Ms::secs(tx.clock());
            let steps = {
                let mut state = bound.model.state.borrow_mut();
                state.pull.stop();
                state.core.release(event.cancelled(), now)
            };
            tx.animated();
            self.apply(s, steps, tx);
            return;
        }
        let at = event.window_point();
        let still = !threshold(grip.from, at, THRESHOLD) || event.touch();
        let over = self.read(|state| state.card_at(at).is_some_and(|(card, _)| card == key));
        if !grip.dragged && !rested && !event.cancelled() && still && over {
            let mods = modifiers(event.press_mods());
            self.press(s, &key, mods.shift || mods.command, tx);
        }
    }

    fn key(&self, s: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        let bound = &self.0;
        let mods = modifiers(event.mods);
        let key = translate(&event.key);
        if tx.key_repeat() && matches!(key, Press::Space | Press::Enter | Press::Escape) {
            return key != Press::Escape;
        }
        let modified = mods.command || mods.alt;
        if key == Press::Space && mods.shift && !modified {
            bound.model.state.borrow_mut().core.toggle();
            return true;
        }
        let input = Stroke {
            modified,
            rtl: tx.key_direction() == Direction::Rtl,
            ..key.into()
        };
        let now = Ms::secs(tx.clock());
        let (handling, steps) = bound.model.state.borrow_mut().core.key(input, now);
        self.apply(s, steps, tx);
        handling != Handling::Pass
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn translate(key: &Key) -> Press {
    match key {
        Key::Text(text) if text == " " => Press::Space,
        Key::Enter => Press::Enter,
        Key::Up => Press::Up,
        Key::Down => Press::Down,
        Key::Left => Press::Left,
        Key::Right => Press::Right,
        Key::Home => Press::Home,
        Key::End => Press::End,
        Key::Escape => Press::Escape,
        Key::Tab => Press::Tab,
        _ => Press::Other,
    }
}

fn inside([x, y, width, height]: Rect, at: Point) -> bool {
    (x..=x + width).contains(&at[0]) && (y..=y + height).contains(&at[1])
}

/// The nearest point inside a rectangle.
fn clamped([x, y, width, height]: Rect, at: Point) -> Point {
    [
        at[0].clamp(x, x + width.max(0.0)),
        at[1].clamp(y, y + height.max(0.0)),
    ]
}
