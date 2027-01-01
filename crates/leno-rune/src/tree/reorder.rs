//! A tree whose rows people move by dragging or with the keyboard.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leno::behavior::reorder::{Key, KeyEvent, Message};
use leno::behavior::tree_reorder::{Place, Rest, TreeOutcome, TreeReorder, tree_reorder_message};
use leno::pattern::tree::{Event as Change, Input};
use leno::{Ms, Rect};
use rune::{El, Phase, Tx, memo};

pub use leno::behavior::tree_reorder::{Moved, Target};

use super::{Item, Model, Reveal, Row, reveal, row_key, view_key};
use crate::drag::{self, Press, Pull, Touch, say};
use crate::listbox;
use crate::scroll_area::Side;

const HELP: &str = "Press Space to pick up a row. The up and down arrow keys move it, left and \
                    right change its level. Space drops it and Escape puts it back.";

/// What people did to move a row. Pass it to [`Model::on_move`].
#[derive(Clone, Debug)]
pub struct MoveEvent {
    id: Rc<str>,
    limits: Limits,
    action: Action,
}

#[derive(Clone, Debug)]
enum Action {
    Drag(String, Touch),
    Key(KeyEvent),
    Leave,
}

/// How the rows of a tree move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The distance that a drag moves sideways to change the level by one, in points.
    pub indent: f32,
    /// The deepest level that an item may reach, counted from 1.
    pub deepest: Option<usize>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            indent: 24.0,
            deepest: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Moves {
    core: TreeReorder<String>,
    press: Option<Press>,
    /// The dragging pointer in the window.
    at: [f32; 2],
    rtl: bool,
    pull: Pull,
    rest: Rest<String>,
    /// Each visible row of the last view, from the top left of the content.
    laid: RefCell<Vec<(String, Rect)>>,
    /// Whether the last view had to drop the move, such as when its item was gone.
    lost: Cell<bool>,
}

impl Default for Moves {
    fn default() -> Self {
        Self {
            core: TreeReorder::new(Vec::new()),
            press: None,
            at: [0.0; 2],
            rtl: false,
            pull: Pull::default(),
            rest: Rest::default(),
            laid: RefCell::default(),
            lost: Cell::default(),
        }
    }
}

impl Moves {
    /// Whether the pointer drags an item.
    pub fn is_dragging(&self) -> bool {
        self.core.draft().is_some() && self.press.as_ref().is_some_and(|press| press.live)
    }
}

/// Moving rows, for a tree that is bound with a [`Reorder`].
impl Model {
    /// Put a picked up item back.
    pub fn cancel_move(&mut self, items: &[Item], tx: &mut Tx) {
        let out = self.moves.core.cancel();
        self.finish(&out, items, tx);
    }

    /// Apply a [`MoveEvent`]. Returns the move when people drop an item at another place. Take
    /// its `items`, or move the item in your own data.
    pub fn on_move(&mut self, event: MoveEvent, items: &[Item], tx: &mut Tx) -> Option<Moved> {
        self.on_move_with(event, |_| true, items, tx)
    }

    /// Like [`on_move`](Self::on_move), but put the item back, and say so, when `accept` returns
    /// false.
    pub fn on_move_with(
        &mut self,
        event: MoveEvent,
        accept: impl FnOnce(&Moved) -> bool,
        items: &[Item],
        tx: &mut Tx,
    ) -> Option<Moved> {
        let MoveEvent { id, limits, action } = event;
        if self.moves.lost.take() {
            self.moves.press = None;
            self.cancel_move(items, tx);
        }
        self.reflect(items, limits);
        match action {
            Action::Leave => {
                let out = self.moves.core.focus_left();
                if out.message.is_some() {
                    self.finish(&out, items, tx);
                }
                None
            }
            Action::Key(event) => self.move_key(&id, event, accept, items, tx),
            Action::Drag(key, touch) => self.drag(&id, key, touch, accept, items, tx),
        }
    }

    fn reflect(&mut self, items: &[Item], limits: Limits) {
        let core = &mut self.moves.core;
        core.options.indent = limits.indent;
        core.options.max_depth = limits.deepest.map(|level| level.saturating_sub(1));
        core.reflect(items, &self.tree.rows(items));
    }

    fn finish(&mut self, out: &TreeOutcome<String>, items: &[Item], tx: &mut Tx) {
        self.moves.press = None;
        self.moves.pull.stop();
        self.moves.rest = Rest::default();
        if let Some(message) = &out.message {
            tell(message, items, tx);
        }
    }

    fn drop_it(
        &mut self,
        id: &str,
        accept: impl FnOnce(&Moved) -> bool,
        items: &[Item],
        tx: &mut Tx,
    ) -> Option<Moved> {
        let change = self.moves.core.proposal();
        let change = change.map(|change| Moved::new(items, &change));
        let fine = change.as_ref().is_none_or(accept);
        let out = self.moves.core.release_with(Ms::ZERO, |_| fine);
        // The app answers before the next view.
        self.moves.core.settle();
        self.finish(&out, items, tx);
        let change = change.filter(|_| fine)?;
        // Show where the item went.
        if let Some(parent) = change.parent.as_ref().filter(|key| !self.is_open(key)) {
            self.tree.on(Input::Toggle(parent.clone()), items);
        }
        self.tree.set_highlight(change.key.clone());
        reveal(id, &Reveal::Row(change.key.clone()), tx);
        Some(change)
    }

    fn move_key(
        &mut self,
        id: &str,
        event: KeyEvent,
        accept: impl FnOnce(&Moved) -> bool,
        items: &[Item],
        tx: &mut Tx,
    ) -> Option<Moved> {
        if self.moves.core.draft().is_none() {
            if event.key == Key::Space {
                self.pick_up(id, items, tx);
            }
            return None;
        }
        if matches!(event.key, Key::Space | Key::Enter) {
            return self.drop_it(id, accept, items, tx);
        }
        let key = self.highlight()?.clone();
        let out = self.moves.core.keydown(&key, event, Ms::ZERO);
        let message = out.message.as_ref()?;
        tell(message, items, tx);
        // Scroll to the place that the keyboard chose.
        let shown = match self.moves.core.target() {
            Some(Target::Before(key, _) | Target::After(key, _) | Target::Into(key)) => key,
            None => key,
        };
        reveal(id, &Reveal::Row(shown), tx);
        None
    }

    /// Space goes into a name that is being typed. Otherwise it picks up a row.
    fn pick_up(&mut self, id: &str, items: &[Item], tx: &mut Tx) {
        self.hovered = None;
        self.enter(items);
        let now = Ms::secs(tx.clock());
        let mut key = None;
        for change in self.tree.on(Input::Space { now }, items) {
            match change {
                Change::Opened(..) => {}
                Change::Show(target) => reveal(id, &target, tx),
                Change::Activate(on) => key = Some(on),
            }
        }
        if let Some(key) = key {
            let out = self.moves.core.keydown(&key, Key::Space, Ms::ZERO);
            self.finish(&out, items, tx);
        }
    }

    fn drag(
        &mut self,
        id: &str,
        key: String,
        touch: Touch,
        accept: impl FnOnce(&Moved) -> bool,
        items: &[Item],
        tx: &mut Tx,
    ) -> Option<Moved> {
        self.moves.rtl = touch.rtl;
        self.moves.at = touch.window;
        match touch.phase {
            Phase::Down => {
                self.moves.press = Some(Press::new(key, touch.at, &self.area, touch.held));
                if touch.held {
                    self.lift(items, tx);
                } else {
                    tx.live_only();
                }
                None
            }
            Phase::Move => {
                let press = self.moves.press.as_mut()?;
                let starts = press.follow(touch.by, &self.area);
                if !press.live {
                    tx.live_only();
                    return None;
                }
                if starts {
                    tx.focus(view_key(id), false);
                    self.lift(items, tx);
                }
                self.carry(items, tx);
                self.unfold(items, tx);
                self.pull(id, tx);
                None
            }
            Phase::Up => {
                let press = self.moves.press.as_mut()?;
                if !press.live {
                    self.moves.press = None;
                    tx.live_only();
                    return None;
                }
                if touch.cancelled {
                    self.cancel_move(items, tx);
                    return None;
                }
                press.follow(touch.by, &self.area);
                self.carry(items, tx);
                self.drop_it(id, accept, items, tx)
            }
        }
    }

    /// The press becomes a drag.
    fn lift(&mut self, items: &[Item], tx: &mut Tx) {
        let Some(key) = self.moves.press.as_ref().map(|press| press.key.clone()) else {
            return;
        };
        // A press takes a row over from the keyboard.
        self.moves.core.cancel();
        let out = self.moves.core.pointer_start(&key, true);
        let Some(message) = &out.message else {
            self.moves.press = None;
            return;
        };
        tell(message, items, tx);
        self.hovered = None;
        self.tree.set_highlight(key);
    }

    /// Where the drag began and where it is, in the content.
    fn path(&self) -> Option<[leno::Point; 2]> {
        let laid = self.moves.laid.borrow();
        let press = self.moves.press.as_ref().filter(|press| press.live)?;
        let (_, [x, y, ..]) = laid.iter().find(|(key, _)| *key == press.key)?;
        let start = [x + press.at[0], y + press.at[1]];
        let [dx, dy] = press.travel(self.moves.rtl);
        Some([start, [start[0] + dx, start[1] + dy]])
    }

    /// Take the dragged row to the pointer.
    fn carry(&mut self, items: &[Item], tx: &mut Tx) {
        let Some([start, at]) = self.path() else {
            return;
        };
        let moves = &mut self.moves;
        let laid = moves.laid.get_mut();
        let place = |key: &String| laid.iter().find(|(k, _)| k == key).map(|(_, rect)| *rect);
        let out = moves.core.pointer_move(start, at, moves.rtl, place);
        let on = moves.core.over(at, place);
        let closed = on.filter(|key| !self.tree.is_open(key));
        moves.rest.over(closed, Ms::secs(tx.clock()));
        if let Some(message) = &out.message {
            tell(message, items, tx);
        }
    }

    /// Open the branch under a pointer that rests.
    fn unfold(&mut self, items: &[Item], tx: &mut Tx) {
        let now = Ms::secs(tx.clock());
        if let Some(key) = self.moves.rest.take(now) {
            let lit = self.highlight().cloned();
            self.tree.on(Input::Toggle(key), items);
            if let Some(lit) = lit {
                self.tree.set_highlight(lit);
            }
        } else if let Some(due) = self.moves.rest.wake_at() {
            // Never zero, so a rounded clock cannot make this spin.
            let wait = Duration::from(due.since(now)).max(Duration::from_millis(1));
            tx.drag_repeat_after(wait);
        }
    }

    /// Scroll a tree whose dragged row is near an edge.
    fn pull(&mut self, id: &str, tx: &mut Tx) {
        let Some([_, at]) = self.path() else {
            return;
        };
        let moves = &mut self.moves;
        let Some(to) = moves.pull.step(&self.area, Side::Vertical, at[1], tx) else {
            return;
        };
        let offset = [self.area.offset()[0], to];
        if let Some(press) = &mut moves.press {
            press.scrolled = offset;
        }
        tx.scroll_to_instant(view_key(id), offset[0], offset[1]);
    }
}

/// The moves of one tree in one view. It binds the tree and its rows, and says what to draw.
#[derive(Clone, Debug)]
pub struct Reorder {
    id: Rc<str>,
    limits: Limits,
    keys: Vec<String>,
    target: Option<Target<String>>,
    dragged: Option<(String, [f32; 2])>,
}

impl Reorder {
    /// Call this while you build the view.
    pub fn new(id: &str, items: &[Item], model: &Model, limits: Limits) -> Self {
        let mut now = model.clone();
        now.reflect(items, limits);
        let rows = now.tree.rows(items);
        let content = memo::layout(&format!("{}-content", view_key(id)));
        let [left, top, ..] = content.unwrap_or_default();
        let laid = rows.iter().filter_map(|row| {
            let key = &row.item.value;
            let [x, y, w, h] = memo::layout(&row_key(id, key))?;
            Some((key.clone(), [x - left, y - top, w, h]))
        });
        model.moves.laid.replace(laid.collect());
        let draft = now.moves.core.draft();
        if model.moves.core.draft().is_some() && draft.is_none() {
            model.moves.lost.set(true);
        }
        let live = now.moves.press.as_ref().is_some_and(|press| press.live);
        Self {
            id: id.into(),
            limits,
            keys: draft.map_or_default(|draft| draft.keys.clone()),
            target: now.moves.core.target(),
            dragged: draft
                .filter(|_| live)
                .map(|draft| (draft.key.clone(), now.moves.at)),
        }
    }

    /// Whether an item is picked up, by itself or inside a branch.
    pub fn is_moving(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k == key)
    }

    /// Where the picked up item would land, or `None` while it would stay.
    pub fn target(&self) -> Option<&Target<String>> {
        self.target.as_ref()
    }

    /// The item under a dragging pointer and where the pointer is in the window, for drawing
    /// the item there.
    pub fn dragged(&self) -> Option<(&str, [f32; 2])> {
        let (key, at) = self.dragged.as_ref()?;
        Some((key, *at))
    }

    fn event(&self, action: Action) -> MoveEvent {
        MoveEvent {
            id: self.id.clone(),
            limits: self.limits,
            action,
        }
    }

    /// Bind the scrolling view before [`surface`](super::surface) does. Space then picks up a
    /// row, and Enter still selects it.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        send: impl Fn(&mut S, MoveEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let held = !self.keys.is_empty();
        let (this, leave) = (self.clone(), send.clone());
        let bound = self.clone();
        element
            .description_static(HELP)
            .chain_on_focus_change(move |s: &mut S, inside, tx| {
                if !inside && held {
                    leave(s, this.event(Action::Leave), tx);
                }
            })
            .chain_on_key(move |s: &mut S, event, tx| {
                let Some(event) = drag::key(event, tx) else {
                    // A picked up row takes no typing.
                    return held && listbox::plain(event);
                };
                let space = event.key == Key::Space && !event.modified;
                let once = matches!(event.key, Key::Space | Key::Enter | Key::Escape);
                if once && tx.key_repeat() {
                    return held || space || event.key == Key::Escape;
                }
                if !held && !space || event.modified && event.key != Key::Tab {
                    return false;
                }
                send(s, bound.event(Action::Key(event)), tx);
                event.key != Key::Tab
            })
    }

    /// Let the pointer drag a row that [`row`](super::row) binds. A finger scrolls from there,
    /// and drags once it has rested.
    pub fn row<S: 'static>(
        &self,
        element: El,
        row: &Row<'_>,
        send: impl Fn(&mut S, MoveEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let key = row.item.value.clone();
        if row.item.disabled {
            return element;
        }
        let element = if self.is_moving(&key) {
            element.description_static("Picked up")
        } else {
            element
        };
        let this = self.clone();
        drag::whole(element, false, move |s: &mut S, touch, tx| {
            send(s, this.event(Action::Drag(key.clone(), touch)), tx);
        })
    }
}

fn tell(message: &Message<String, Place<String>>, items: &[Item], tx: &mut Tx) {
    let name = |key: &String| label(items, key);
    let parent = message.place.parent.as_ref().and_then(name);
    let words = tree_reorder_message(message, name(&message.key).unwrap_or_default(), parent);
    say(words, tx);
}

fn label<'a>(items: &'a [Item], key: &String) -> Option<&'a str> {
    items.iter().find_map(|item| {
        if item.value == *key {
            return Some(item.label.as_str());
        }
        label(item.children.as_deref()?, key)
    })
}
