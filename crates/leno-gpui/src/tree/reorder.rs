//! A tree whose rows people move by dragging or with the keyboard.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, Div, EntityId, KeyDownEvent, Pixels, Point, Stateful, Task, Window, canvas, prelude::*,
};
pub use leno::behavior::tree_reorder::{Moved, Target};
use leno::{
    Ms,
    behavior::{
        auto_scroll::AutoScroll,
        reorder::{Key, KeyEvent, Message},
        roving::Orientation,
        tree_reorder::{Place, Rest, TreeOutcome, TreeReorder, tree_reorder_message},
    },
    pattern::tree::{Event, Input},
};

use super::{Item, Options, Row, State, Tree};
pub use crate::reorder::Handler;
use crate::{
    announcer::Announcer,
    drag::{Drag, Hold, Send, key, pair, pull, rect},
    held::{is_held, released},
};

const HELP: &str = "Press Space to pick up a row. The up and down arrow keys move it, left and \
                    right change its level. Space drops it and Escape puts it back.";

/// How the rows of a tree move.
#[derive(Clone)]
pub struct Reorder {
    /// The distance that a drag moves sideways to change the level by one, in
    /// pixels.
    pub indent: f32,
    /// The deepest level that an item may reach, counted from 1.
    pub deepest: Option<usize>,
    pub handler: Handler<Moved>,
}

impl Reorder {
    /// Take `items` from each [`Moved`], or move the item in your own data.
    pub fn new(handler: Handler<Moved>) -> Self {
        Self {
            indent: 24.,
            deepest: None,
            handler,
        }
    }
}

pub(super) struct Moves {
    core: RefCell<TreeReorder<String>>,
    pub hold: Hold,
    /// Where the drag started, in the space of the content.
    start: Cell<leno::Point>,
    scroll: RefCell<AutoScroll<()>>,
    rest: RefCell<Rest<String>>,
    timer: RefCell<Option<(Ms, Task<()>)>>,
    /// An item that was dropped and its new parent.
    landed: RefCell<Option<(String, Option<String>)>>,
    pub voice: Announcer,
}

impl Default for Moves {
    fn default() -> Self {
        Self {
            core: RefCell::new(TreeReorder::new(Vec::new())),
            hold: Hold::default(),
            start: Cell::default(),
            scroll: RefCell::default(),
            rest: RefCell::default(),
            timer: RefCell::default(),
            landed: RefCell::default(),
            voice: Announcer::default(),
        }
    }
}

/// What a tree needs to move its rows while it renders.
pub(super) struct Live {
    pub reorder: Reorder,
    pub send: Send,
}

/// What a key did in a tree whose rows move.
pub(super) enum Keyed {
    /// It is for the tree.
    Pass,
    /// Elements around the tree get it.
    Leave,
    Done,
}

impl State {
    /// A point of the window in the space of the content.
    fn inside(&self, at: Point<Pixels>) -> leno::Point {
        pair(at - self.area.handle().offset())
    }
}

/// Moving rows, for a tree that is bound with [`Tree::bind_reorder`].
impl Tree {
    /// Whether an item is picked up, by itself or inside a branch.
    pub fn is_moving(&self, key: &str) -> bool {
        let core = self.0.moves.core.borrow();
        let keys = core.draft().map(|draft| &draft.keys);
        keys.is_some_and(|keys| keys.iter().any(|k| k == key))
    }

    /// Where the picked up item would land, or `None` while it would stay.
    pub fn target(&self) -> Option<Target<String>> {
        self.0.moves.core.borrow().target()
    }

    /// The item under a dragging pointer and where the pointer is, for drawing
    /// the item there.
    pub fn dragged(&self) -> Option<(String, Point<Pixels>)> {
        let at = self.0.moves.hold.at()?;
        let core = self.0.moves.core.borrow();
        Some((core.draft()?.key.clone(), at))
    }

    /// Put a picked up item back. Request a new frame after it.
    pub fn cancel(&self) {
        self.0.moves.hold.end();
        let out = self.0.moves.core.borrow_mut().cancel();
        self.finish(&out);
    }

    /// Bind a tree whose rows also move. The whole row drags. A finger on it
    /// scrolls, and drags once it has rested. Draw the picked up rows with
    /// [`is_moving`](Self::is_moving) and the place with [`target`](Self::target).
    ///
    /// Space picks up a row here. Enter still selects it.
    #[expect(
        clippy::too_many_arguments,
        reason = "The arguments of `bind`, and how rows move"
    )]
    pub fn bind_reorder(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        reorder: Reorder,
        face: impl Fn(Row<'_>, Div) -> Div,
        on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Stateful<Div>) {
        let send = self.mover(reorder.handler.clone(), window.current_view());
        let live = Live { reorder, send };
        let (element, view) =
            self.connect(element, options, Some(&live), face, on_select, window, cx);
        let element = element.children(self.0.moves.voice.urgent());
        if options.disabled {
            return (element, view);
        }
        let this = self.clone();
        let (page, send) = (window.current_view(), live.send);
        // After the rows, so that it hears a release after them.
        let follow = canvas(
            move |_, window, cx| {
                this.follow(window);
                this.schedule(page, window, cx);
                this
            },
            move |_, this, window, _| this.0.moves.hold.follow(&send, window),
        );
        let element = released(element).aria_description(HELP);
        (element, view.child(follow.absolute().size_0()))
    }

    /// Match the moves to the items of this render.
    pub(super) fn reflect(&self, options: &Options<'_>, live: &Live, window: &Window) {
        let state = &self.0;
        self.land(options.items);
        let out = {
            let mut core = state.moves.core.borrow_mut();
            core.options.indent = live.reorder.indent;
            core.options.max_depth = live.reorder.deepest.map(|level| level.saturating_sub(1));
            let tree = state.tree.borrow();
            core.reflect(options.items, &tree.rows(options.items));
            if options.disabled {
                core.cancel()
            } else if state.focus.is_focused(window) {
                TreeOutcome::default()
            } else {
                core.focus_left()
            }
        };
        if out.message.is_some() {
            self.finish(&out);
        }
        if state.moves.core.borrow().draft().is_none() && state.moves.hold.at().is_some() {
            // The dragged item is gone.
            state.moves.hold.end();
            self.finish(&TreeOutcome::default());
        }
    }

    /// Show an item that the app moved.
    fn land(&self, items: &[Item]) {
        let Some((key, parent)) = self.0.moves.landed.take() else {
            return;
        };
        let Some(parent) = parent else {
            return;
        };
        let holds = |item: &Item| {
            let children = item.children.as_deref().unwrap_or_default();
            item.value == parent && children.iter().any(|child| child.value == key)
        };
        if any(items, &holds) && !self.is_open(&parent) {
            let mut tree = self.0.tree.borrow_mut();
            tree.on(Input::Toggle(parent), items);
            tree.set_highlight(key);
        }
    }

    fn say(&self, message: &Message<String, Place<String>>) {
        let items = self.0.items.borrow();
        let name = |key: &String| label(&items, key);
        let parent = message.place.parent.as_ref().and_then(name);
        let words = tree_reorder_message(message, name(&message.key).unwrap_or_default(), parent);
        self.0.moves.voice.put(words);
    }

    fn finish(&self, out: &TreeOutcome<String>) {
        let moves = &self.0.moves;
        moves.scroll.borrow_mut().stop();
        moves.rest.take();
        moves.timer.take();
        if let Some(message) = &out.message {
            self.say(message);
        }
    }

    fn drop_it(&self, handler: &Handler<Moved>, window: &mut Window, cx: &mut App) {
        let state = &self.0.moves;
        let change = state.core.borrow().proposal();
        let change = change.map(|change| Moved::new(&self.0.items.borrow(), &change));
        let fine = change
            .as_ref()
            .is_none_or(|change| handler.accepts(change, cx));
        let out = {
            let mut core = state.core.borrow_mut();
            let out = core.release_with(Ms::ZERO, |_| fine);
            // The app answers before the next render.
            core.settle();
            out
        };
        self.finish(&out);
        if let Some(change) = change.filter(|_| fine) {
            let landed = (change.key.clone(), change.parent.clone());
            state.landed.replace(Some(landed));
            handler.apply(&change, window, cx);
        }
    }

    fn mover(&self, handler: Handler<Moved>, page: EntityId) -> Send {
        let this = self.clone();
        Rc::new(move |drag, window, cx| {
            match drag {
                Drag::Start(key, from) => this.lift(&key, from, window),
                Drag::Move(to) => this.carry(to),
                Drag::Drop => this.drop_it(&handler, window, cx),
                Drag::Cancel => this.cancel(),
            }
            cx.notify(page);
        })
    }

    fn lift(&self, key: &String, from: Point<Pixels>, window: &Window) {
        let state = &self.0;
        // A press takes a row over from the keyboard.
        let focused = state.focus.is_focused(window);
        let out = {
            let mut core = state.moves.core.borrow_mut();
            core.cancel();
            core.pointer_start(key, focused)
        };
        if out.message.is_none() {
            state.moves.hold.end();
            return;
        }
        self.finish(&out);
        state.moves.start.set(state.inside(from));
        state.tree.borrow_mut().set_highlight(key.clone());
        state.motion.still();
        state.hovered.take();
    }

    /// Take the dragged row to the pointer.
    fn carry(&self, to: Point<Pixels>) {
        let state = &self.0;
        let at = state.inside(to);
        let rtl = state.rtl.get();
        let items = state.items.borrow();
        let tree = state.tree.borrow();
        let rows = tree.rows(&items);
        let handle = state.area.handle();
        let place = |key: &String| {
            let at = rows.iter().position(|row| row.item.value == *key)?;
            handle.bounds_for_item(at).map(rect)
        };
        let out = {
            let mut core = state.moves.core.borrow_mut();
            let out = core.pointer_move(state.moves.start.get(), at, rtl, place);
            let on = core.over(at, place);
            let closed = on.filter(|key| !tree.is_open(key));
            state.moves.rest.borrow_mut().over(closed, self.now());
            out
        };
        drop(rows);
        drop(tree);
        drop(items);
        if let Some(message) = &out.message {
            self.say(message);
        }
    }

    /// Keep up with a layout that moved under a resting pointer.
    fn follow(&self, window: &Window) {
        let state = &self.0;
        let Some(at) = state.moves.hold.at() else {
            return;
        };
        let mut scroll = state.moves.scroll.borrow_mut();
        let pulled = pull(&mut scroll, &state.area, Orientation::Vertical, at);
        drop(scroll);
        let before = self.target();
        self.carry(at);
        if pulled || before != self.target() {
            window.request_animation_frame();
        }
    }

    /// Open the branch under a resting pointer in time.
    fn schedule(&self, page: EntityId, window: &Window, cx: &App) {
        let due = self.0.moves.rest.borrow().wake_at();
        let mut timer = self.0.moves.timer.borrow_mut();
        if timer.as_ref().map(|(at, _)| *at) == due {
            return;
        }
        *timer = due.map(|due| {
            // Never zero, so a rounded clock cannot make this spin.
            let delay = Duration::from(due.since(self.now())).max(Duration::from_millis(1));
            let state = Rc::downgrade(&self.0);
            let task = window.spawn(cx, async move |cx| {
                cx.background_executor().timer(delay).await;
                cx.update(|_, cx| {
                    if let Some(tree) = state.upgrade().map(Self) {
                        let fired = tree.0.moves.timer.take();
                        tree.unfold();
                        cx.notify(page);
                        drop(fired);
                    }
                })
                .ok();
            });
            (due, task)
        });
    }

    fn unfold(&self) {
        let key = self.0.moves.rest.borrow_mut().take(self.now());
        let Some(key) = key.filter(|key| !self.is_open(key)) else {
            return;
        };
        let items = self.0.items.borrow();
        let mut tree = self.0.tree.borrow_mut();
        let lit = tree.highlight().cloned();
        tree.on(Input::Toggle(key), &items);
        if let Some(lit) = lit {
            tree.set_highlight(lit);
        }
    }

    pub(super) fn move_key(
        &self,
        event: &KeyDownEvent,
        live: &Handler<Moved>,
        window: &mut Window,
        cx: &mut App,
    ) -> Keyed {
        let moves = &self.0.moves;
        let stroke = &event.keystroke;
        let key = key(&stroke.key);
        let repeats = matches!(key, Key::Space | Key::Enter | Key::Escape) && is_held(event, cx);
        if moves.hold.at().is_some() {
            if key != Key::Escape {
                return Keyed::Leave;
            }
            self.cancel();
            return Keyed::Done;
        }
        let modified = stroke.modifiers.modified();
        let held = moves.core.borrow().draft().is_some();
        if !held {
            let space = key == Key::Space && !modified;
            if repeats && (space || key == Key::Escape) {
                return Keyed::Done;
            }
            return if space { self.pick_up() } else { Keyed::Pass };
        }
        if repeats {
            return Keyed::Done;
        }
        if matches!(key, Key::Space | Key::Enter) {
            self.drop_it(live, window, cx);
            return Keyed::Done;
        }
        let Some(lit) = self.highlight() else {
            return Keyed::Leave;
        };
        let event = KeyEvent {
            modified,
            rtl: self.0.rtl.get(),
            ..key.into()
        };
        let out = moves.core.borrow_mut().keydown(&lit, event, Ms::ZERO);
        if let Some(message) = &out.message {
            self.say(message);
            self.show_target();
        }
        // Keys of the app still work.
        if out.handling.prevent_default() || (key == Key::Other && !modified) {
            Keyed::Done
        } else {
            Keyed::Leave
        }
    }

    /// Space goes into a name that is being typed. Otherwise it picks up a row.
    fn pick_up(&self) -> Keyed {
        self.0.motion.still();
        self.0.hovered.take();
        self.enter();
        let key = {
            let items = self.0.items.borrow();
            let mut tree = self.0.tree.borrow_mut();
            let mut key = None;
            for event in tree.on(Input::Space { now: self.now() }, &items) {
                match event {
                    Event::Opened(..) => {}
                    Event::Show(target) => self.reveal(&tree, &items, &target),
                    Event::Activate(on) => key = Some(on),
                }
            }
            key
        };
        if let Some(key) = key {
            let core = &self.0.moves.core;
            let out = core.borrow_mut().keydown(&key, Key::Space, Ms::ZERO);
            self.finish(&out);
        }
        Keyed::Done
    }

    /// Scroll to the place that the keyboard chose.
    fn show_target(&self) {
        let state = &self.0;
        let key = match self.target() {
            Some(Target::Before(key, _) | Target::After(key, _) | Target::Into(key)) => Some(key),
            None => self.highlight(),
        };
        let items = state.items.borrow();
        let tree = state.tree.borrow();
        let rows = tree.rows(&items);
        if let Some(at) = rows
            .iter()
            .position(|row| Some(&row.item.value) == key.as_ref())
        {
            state.area.handle().scroll_to_item(at);
        }
    }
}

fn any(items: &[Item], test: &impl Fn(&Item) -> bool) -> bool {
    items
        .iter()
        .any(|item| test(item) || any(item.children.as_deref().unwrap_or_default(), test))
}

fn label<'a>(items: &'a [Item], key: &String) -> Option<&'a str> {
    items.iter().find_map(|item| {
        if item.value == *key {
            return Some(item.label.as_str());
        }
        label(item.children.as_deref()?, key)
    })
}
