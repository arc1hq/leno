//! Lists and grids that people arrange by dragging or with the keyboard.
//!
//! Keep a [`Model`] in app state. Describe the list with a [`List`], draw its
//! [`rows`](List::rows), and pass every [`Event`] to [`Model::on`]. The app keeps the order. A
//! drop hands it a [`Change`], and the items go back unless the next view has the new order.
//! [`sort_to`] applies one.
//!
//! Items stay where the layout puts them while one of them moves. They are only drawn
//! elsewhere, so give the layout of [`List::row`] the same spring as its motion.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leno::behavior::reorder::{
    Grip, Key, KeyEvent, Message, Reorder as Core, ReorderOutcome, reorder_message,
};
pub use leno::behavior::reorder::{Item, Orientation, Place, Proposal, Reason, sort_to};
use leno::{Ms, Rect};
use rune::{Anim, Cursor, El, Phase, Spring, Tx, memo};

use crate::drag::{self, Press, Pull, Touch, say};
use crate::scroll_area::{ScrollArea, Side};

const HELP: &str = "Press Space to pick up an item, the arrow keys to move it, Space to drop it \
                    and Escape to put it back.";

/// A new order for the app to apply. `value` holds every key.
pub type Change = Proposal<String, Vec<String>, Place>;

/// What the list reports. Pass it to [`Model::on`].
#[derive(Clone, Debug)]
pub struct Event {
    list: List,
    input: Input,
}

#[derive(Clone, Debug)]
enum Input {
    Drag(String, Touch),
    Key(KeyEvent),
    Focus(bool),
}

/// The list for one view. Every key is unique.
#[derive(Clone, Debug)]
pub struct List {
    id: Rc<str>,
    items: Rc<[Item]>,
    /// Match the layout that you give the items. A grid counts its columns itself once it is
    /// laid out.
    pub orientation: Orientation,
    /// The items that move together when one of them is picked up, such as the selected ones.
    pub group: Rc<[String]>,
    pub disabled: bool,
}

/// An item and its state.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub item: &'a Item,
    /// Its place in the order that shows now, from 0.
    pub index: usize,
    /// Whether it is picked up, alone or with others.
    pub moving: bool,
    /// Whether the keyboard is on it.
    pub lit: bool,
    size: usize,
    offset: [f32; 2],
    /// Whether the pointer holds it.
    held: bool,
    layer: i16,
}

/// Where the last view put the items.
#[derive(Clone, Debug, Default)]
struct Laid {
    /// Every item in the order of the layout, from the top left of them all.
    rects: Vec<(String, Rect)>,
    /// The handle of each item, from the top left of the item.
    handles: Vec<Option<Rect>>,
    /// The items inside the content that scrolls, and its width.
    inset: [f32; 2],
    width: f32,
    rtl: bool,
}

impl Laid {
    fn at(&self, key: &str) -> Option<usize> {
        self.rects.iter().position(|(k, _)| k == key)
    }
}

/// The item that is picked up, and the one that keys act on.
#[derive(Clone, Debug)]
pub struct Model {
    moves: Core<String>,
    items: Rc<[Item]>,
    lit: Option<String>,
    /// Where the highlight was, for when its item goes away.
    place: usize,
    press: Option<Press>,
    /// Stays above the others while it settles.
    last: Option<String>,
    pull: Pull,
    area: ScrollArea,
    laid: RefCell<Laid>,
    /// Whether the last view had to drop the move, such as when its item was gone.
    lost: Cell<bool>,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self {
            moves: Core::new(Vec::new()),
            items: Rc::default(),
            lit: None,
            place: 0,
            press: None,
            last: None,
            pull: Pull::default(),
            area: ScrollArea::new(),
            laid: RefCell::default(),
            lost: Cell::default(),
        }
    }

    /// Where the list is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Every key in the order that shows now, which a drag changes as it goes.
    pub fn order(&self) -> &[String] {
        self.moves.order()
    }

    /// Whether an item is picked up, alone or with others.
    pub fn is_moving(&self, key: &str) -> bool {
        let draft = self.moves.draft();
        draft.is_some_and(|draft| draft.keys.iter().any(|k| k == key))
    }

    /// The item that the next key acts on.
    pub fn highlight(&self) -> Option<&str> {
        self.lit.as_deref()
    }

    /// Put a picked up item back.
    pub fn cancel(&mut self, tx: &mut Tx) {
        let out = self.moves.cancel();
        self.finish(out, tx);
    }

    /// Apply an event. Returns the new order when people drop an item at another place.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> Option<Change> {
        self.on_with(event, |_| true, tx)
    }

    /// Like [`on`](Self::on), but put the items back, and say so, when `accept` returns false.
    pub fn on_with(
        &mut self,
        event: Event,
        accept: impl FnOnce(&Change) -> bool,
        tx: &mut Tx,
    ) -> Option<Change> {
        let Event { list, input } = event;
        if self.lost.take() {
            self.press = None;
            self.cancel(tx);
        }
        self.sync(&list);
        match input {
            Input::Focus(true) => {
                if tx.focus_visible() {
                    self.reveal(&list, tx);
                }
                None
            }
            Input::Focus(false) => {
                let out = self.moves.focus_left();
                if out.message.is_some() {
                    self.finish(out, tx);
                }
                None
            }
            Input::Key(event) => self.key(&list, event, accept, tx),
            Input::Drag(key, touch) => self.drag(&list, key, touch, accept, tx),
        }
    }

    /// Match the model to the items of a view.
    fn sync(&mut self, list: &List) {
        let moves = &mut self.moves;
        moves.options.orientation = list.orientation;
        let laid = self.laid.borrow();
        if !laid.rects.is_empty() {
            moves.measure(&laid.rects);
        }
        drop(laid);
        let held = list.items.iter().filter(|item| item.disabled);
        moves.options.disabled = held.map(|item| item.key.clone()).collect();
        if self.items != list.items {
            self.items = list.items.clone();
            let keys = list.items.iter().map(|item| item.key.clone());
            moves.sync(keys.collect(), Ms::ZERO);
        }
        if list.disabled {
            moves.cancel();
        }
        // Keep the highlight near its place when its item went away.
        let order = self.moves.order();
        let at = self
            .lit
            .as_ref()
            .and_then(|lit| order.iter().position(|key| key == lit));
        if let Some(at) = at {
            self.place = at;
        } else {
            self.place = self.place.min(order.len().saturating_sub(1));
            self.lit = order.get(self.place).cloned();
        }
    }

    fn say(&self, message: &Message<String, Place>, tx: &mut Tx) {
        let item = self.items.iter().find(|item| item.key == message.key);
        let label = item.map_or("", |item| item.label.as_str());
        say(reorder_message(message, label), tx);
    }

    fn finish(&mut self, out: ReorderOutcome<String>, tx: &mut Tx) -> Option<Change> {
        self.press = None;
        self.pull.stop();
        tx.animated();
        if let Some(message) = &out.message {
            self.say(message, tx);
        }
        out.proposal
    }

    fn release(&mut self, accept: impl FnOnce(&Change) -> bool, tx: &mut Tx) -> Option<Change> {
        let out = self.moves.release_with(Ms::ZERO, accept);
        // The app answers before the next view.
        self.moves.settle();
        self.finish(out, tx)
    }

    /// An item outside the group moves alone.
    fn gather(&mut self, list: &List, key: &String) {
        self.moves.options.group = if list.group.contains(key) {
            list.group.to_vec()
        } else {
            Vec::new()
        };
    }

    fn key(
        &mut self,
        list: &List,
        event: KeyEvent,
        accept: impl FnOnce(&Change) -> bool,
        tx: &mut Tx,
    ) -> Option<Change> {
        let key = self.lit.clone()?;
        let held = self.moves.draft().is_some();
        if held && matches!(event.key, Key::Space | Key::Enter) {
            return self.release(accept, tx);
        }
        if !held {
            if event.key == Key::Space {
                self.gather(list, &key);
            } else {
                let next = self.moves.neighbor(&key, event).cloned()?;
                self.lit = Some(next);
                self.reveal(list, tx);
                return None;
            }
        }
        let out = self.moves.keydown(&key, event, Ms::ZERO);
        if let Some(message) = &out.message {
            self.say(message, tx);
            self.last = Some(key);
            self.reveal(list, tx);
        }
        None
    }

    fn drag(
        &mut self,
        list: &List,
        key: String,
        touch: Touch,
        accept: impl FnOnce(&Change) -> bool,
        tx: &mut Tx,
    ) -> Option<Change> {
        match touch.phase {
            Phase::Down => {
                let handle = {
                    let laid = self.laid.borrow();
                    let at = laid.at(&key);
                    at.and_then(|at| laid.handles.get(at).copied().flatten())
                };
                let [x, y, ..] = handle.unwrap_or_default();
                let at = [x + touch.at[0], y + touch.at[1]];
                self.lit = Some(key.clone());
                self.press = Some(Press::new(key, at, &self.area, touch.held));
                tx.focus(list.view_key(), false);
                if touch.held {
                    self.lift(list, tx);
                }
                None
            }
            Phase::Move => {
                let press = self.press.as_mut()?;
                let starts = press.follow(touch.by, &self.area);
                if !press.live {
                    tx.live_only();
                    return None;
                }
                tx.animated();
                if starts {
                    self.lift(list, tx);
                }
                self.pull(list, tx);
                self.carry(tx);
                None
            }
            Phase::Up => {
                let live = self.press.as_ref().is_some_and(|press| press.live);
                if !live {
                    self.press = None;
                    return None;
                }
                if touch.cancelled {
                    self.cancel(tx);
                    return None;
                }
                if let Some(press) = &mut self.press {
                    press.follow(touch.by, &self.area);
                }
                self.carry(tx);
                self.release(accept, tx)
            }
        }
    }

    /// The press becomes a drag.
    fn lift(&mut self, list: &List, tx: &mut Tx) {
        let Some(key) = self.press.as_ref().map(|press| press.key.clone()) else {
            return;
        };
        self.gather(list, &key);
        // A press takes an item over from the keyboard.
        self.moves.cancel();
        let out = self.moves.pointer_start(&key, true);
        let Some(message) = &out.message else {
            self.press = None;
            return;
        };
        self.say(message, tx);
        self.last = Some(key);
    }

    fn grip(&self, laid: &Laid) -> Option<Grip> {
        let press = self.press.as_ref().filter(|press| press.live)?;
        let [x, y, ..] = laid.rects.get(laid.at(&press.key)?)?.1;
        let [dx, dy] = press.travel(laid.rtl);
        let pointer = [x + press.at[0] + dx, y + press.at[1] + dy];
        Some(Grip {
            at: press.at,
            pointer,
        })
    }

    /// Take the dragged item to the pointer.
    fn carry(&mut self, tx: &mut Tx) {
        let laid = self.laid.borrow();
        let Some(grip) = self.grip(&laid) else {
            return;
        };
        let out = self.moves.carry(&laid.rects, grip, laid.rtl);
        drop(laid);
        if let Some(message) = &out.message {
            self.say(message, tx);
        }
    }

    /// Scroll a list whose dragged item is near an edge.
    fn pull(&mut self, list: &List, tx: &mut Tx) {
        let laid = self.laid.borrow();
        let Some(Grip { pointer, .. }) = self.grip(&laid) else {
            return;
        };
        let (axis, side) = match list.orientation {
            Orientation::Horizontal => (0, Side::Horizontal),
            Orientation::Vertical | Orientation::Grid { .. } => (1, Side::Vertical),
        };
        let mut at = laid.inset[axis] + pointer[axis];
        if axis == 0 && laid.rtl {
            at = laid.width - at;
        }
        let Some(to) = self.pull.step(&self.area, side, at, tx) else {
            return;
        };
        let mut offset = self.area.offset();
        offset[axis] = to;
        if let Some(press) = &mut self.press {
            press.scrolled = offset;
        }
        tx.scroll_to_instant(list.view_key(), offset[0], offset[1]);
    }

    /// Scroll to the place of the lit item.
    fn reveal(&self, list: &List, tx: &mut Tx) {
        let laid = self.laid.borrow();
        let Some(at) = self.lit.as_ref().and_then(|lit| laid.at(lit)) else {
            return;
        };
        let orientation = self.moves.options.orientation;
        let boxes = orientation.arranged(&laid.rects, self.moves.order(), laid.rtl);
        let (mut place, view, mut offset) = (boxes[at], self.area.view(), self.area.offset());
        place[0] += laid.inset[0];
        place[1] += laid.inset[1];
        if laid.rtl {
            place[0] = laid.width - place[0] - place[2];
        }
        let mut moves = false;
        for (axis, side) in [Side::Horizontal, Side::Vertical].into_iter().enumerate() {
            let (start, end) = (place[axis], place[axis] + place[axis + 2]);
            let to = offset[axis].max(end - view[axis]).min(start);
            let to = to.clamp(0.0, self.area.reach(side).max(0.0));
            moves |= (to - offset[axis]).abs() > 0.5;
            offset[axis] = to;
        }
        if moves {
            tx.scroll_to(list.view_key(), offset[0], offset[1]);
        }
    }
}

impl List {
    pub fn new(id: &str, items: &[Item]) -> Self {
        Self {
            id: id.into(),
            items: items.into(),
            orientation: Orientation::Vertical,
            group: Rc::default(),
            disabled: false,
        }
    }

    /// The element key of the scrolling view, which takes focus.
    pub fn view_key(&self) -> String {
        format!("{}-items", self.id)
    }

    /// The element key of an item.
    pub fn row_key(&self, key: &str) -> String {
        format!("{}-item-{}", self.id, drag::escaped(key))
    }

    fn handle_key(&self, key: &str) -> String {
        format!("{}-handle-{}", self.id, drag::escaped(key))
    }

    fn body_key(&self) -> String {
        format!("{}-all", self.id)
    }

    /// The items in the order of the layout, which stays while one of them moves. Call this
    /// while you build the view.
    pub fn rows(&self, model: &Model) -> Vec<Row<'_>> {
        let laid = self.measure();
        model.laid.replace(laid);
        let mut now = model.clone();
        now.sync(self);
        let lost = model.moves.draft().is_some() && now.moves.draft().is_none();
        model.lost.set(model.lost.get() || lost);
        let laid = model.laid.borrow();
        let grip = now.grip(&laid);
        let offsets = now.moves.offsets(&laid.rects, grip, laid.rtl);
        let held = now.moves.draft().map(|draft| &draft.key);
        let order = now.moves.order();
        let rows = self.items.iter().map(|item| {
            let key = &item.key;
            let at = laid.at(key);
            let moving = now.is_moving(key);
            Row {
                item,
                index: order.iter().position(|k| k == key).unwrap_or_default(),
                moving,
                lit: now.lit.as_ref() == Some(key),
                size: order.len(),
                offset: at
                    .and_then(|at| offsets.get(at).copied())
                    .unwrap_or_default(),
                held: moving && grip.is_some(),
                layer: if held == Some(key) {
                    3
                } else if moving {
                    2
                } else {
                    i16::from(now.last.as_ref() == Some(key))
                },
            }
        });
        rows.collect()
    }

    fn measure(&self) -> Laid {
        let Some([left, top, ..]) = memo::layout(&self.body_key()) else {
            return Laid::default();
        };
        let mut laid = Laid::default();
        for item in self.items.iter() {
            let Some([x, y, w, h]) = memo::layout(&self.row_key(&item.key)) else {
                continue;
            };
            let handle = memo::layout(&self.handle_key(&item.key));
            laid.handles
                .push(handle.map(|[a, b, w, h]| [a - x, b - y, w, h]));
            laid.rects
                .push((item.key.clone(), [x - left, y - top, w, h]));
        }
        let content = memo::layout(&format!("{}-content", self.view_key()));
        if let Some([x, y, w, _]) = content {
            laid.inset = [left - x, top - y];
            laid.width = w;
        }
        // Rune lays out from right to left without telling the view.
        laid.rtl = self.orientation != Orientation::Vertical
            && laid.rects.windows(2).any(|pair| {
                (pair[0].1[1] - pair[1].1[1]).abs() < 1.0 && pair[1].1[0] < pair[0].1[0]
            });
        laid
    }

    fn event(&self, input: Input) -> Event {
        Event {
            list: self.clone(),
            input,
        }
    }

    /// Bind the view that scrolls the items, such as [`ScrollArea::viewport`] with the key
    /// [`view_key`](Self::view_key). It is the only Tab stop.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        name: &str,
        rows: &[Row<'_>],
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let element = element
            .key(self.view_key())
            .role("list")
            .label(name)
            .focusable(!self.disabled);
        if self.disabled {
            return element;
        }
        let element = match rows.iter().find(|row| row.lit) {
            Some(row) => element.active_descendant(self.row_key(&row.item.key)),
            None => element,
        };
        let (list, focus) = (self.clone(), send.clone());
        let bound = self.clone();
        let held = rows.iter().any(|row| row.moving);
        element
            .description_static(HELP)
            .chain_on_focus_change(move |s: &mut S, inside, tx| {
                focus(s, list.event(Input::Focus(inside)), tx);
            })
            .chain_on_key(move |s: &mut S, event, tx| {
                // Controls inside an item have keys of their own.
                let view = bound.view_key();
                if tx.focused() != Some(view.as_str()) {
                    return false;
                }
                let Some(event) = drag::key(event, tx) else {
                    return false;
                };
                let once = matches!(event.key, Key::Space | Key::Enter | Key::Escape);
                if once && tx.key_repeat() {
                    return held || event.key != Key::Enter;
                }
                if !bound.takes(event, held) {
                    return false;
                }
                send(s, bound.event(Input::Key(event)), tx);
                event.key != Key::Tab
            })
    }

    /// Whether a key does something here.
    fn takes(&self, event: KeyEvent, held: bool) -> bool {
        if event.modified {
            return held && event.key == Key::Tab;
        }
        match event.key {
            Key::Space | Key::Home | Key::End => true,
            Key::Enter | Key::Escape | Key::Tab => held,
            Key::Up | Key::Down => held || self.orientation != Orientation::Horizontal,
            Key::Left | Key::Right => held || self.orientation != Orientation::Vertical,
            Key::Other => false,
        }
    }

    /// Key the element that lays out the items. Nothing else goes in it.
    pub fn body(&self, element: El) -> El {
        element.key(self.body_key())
    }

    /// Bind an item. It keeps its size while it moves, and takes `motion` to make room.
    pub fn row(&self, element: El, row: &Row<'_>, motion: Spring) -> El {
        let element = element
            .key(self.row_key(&row.item.key))
            .role("listitem")
            .label(row.item.label.as_str())
            .position_in_set(row.index + 1, row.size)
            .motion(motion)
            .offset(row.offset[0], row.offset[1])
            .offset_motion(if row.held {
                Anim::INSTANT
            } else {
                motion.into()
            })
            .paint_order(row.layer);
        if row.moving {
            element.description_static("Picked up")
        } else if row.item.disabled {
            element.description_static("Disabled")
        } else {
            element
        }
    }

    /// Let the pointer drag an item by `element`, which then is its handle.
    pub fn handle<S: 'static>(
        &self,
        element: El,
        row: &Row<'_>,
        send: impl Fn(&mut S, Event, &mut Tx) + 'static,
    ) -> El {
        let key = row.item.key.clone();
        let element = element.key(self.handle_key(&key)).a11y_hidden();
        if row.item.disabled || self.disabled {
            return element;
        }
        let list = self.clone();
        let element = element.cursor(cursor(row));
        drag::handle(element, move |s: &mut S, touch, tx| {
            send(s, list.event(Input::Drag(key.clone(), touch)), tx);
        })
    }

    /// Let the pointer drag an item by any part. A finger scrolls from there, and drags once it
    /// has rested.
    pub fn whole<S: 'static>(
        &self,
        element: El,
        row: &Row<'_>,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        if row.item.disabled || self.disabled {
            return element;
        }
        let (list, key) = (self.clone(), row.item.key.clone());
        let sideways = self.orientation == Orientation::Horizontal;
        drag::whole(element, sideways, move |s: &mut S, touch, tx| {
            send(s, list.event(Input::Drag(key.clone(), touch)), tx);
        })
    }
}

fn cursor(row: &Row<'_>) -> Cursor {
    if row.held {
        Cursor::Grabbing
    } else {
        Cursor::Grab
    }
}
