//! A list whose rows slide aside to show buttons. Keep a [`Model`] in app state,
//! draw it with [`list`], and call [`Model::poll`] from the app's `poll` hook.
//! Rows follow a finger, a trackpad or the mouse, and a full swipe runs the
//! first action of a side. The arrow keys and a button in each row reach the
//! same actions.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

pub use leno::behavior::swipe_actions::Side;
use leno::{
    Ms, Point,
    behavior::swipe_actions::{
        FULL_SWIPE, Focus, Key as Input, Motion, QUIET, Row as Shape, SwipeActions as Core, Tray,
    },
};
use rune::{
    Direction, Drag, El, GesturePhase, Key, KeyEvent, Live, LiveRegion, Phase, PointerEvent,
    Spring, Transition, Tx, WheelEvent, el, row,
};

use crate::{listbox, overlay};

/// The most of its row that a tray covers.
const MOST: f32 = 0.8;

/// A button behind a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub key: String,
    pub label: String,
}

/// One row. The first action of each side sits at the outer edge, and a full
/// swipe runs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    /// Unique in the list.
    pub key: String,
    /// What the row says, for people who cannot see it.
    pub label: String,
    pub start: Vec<Action>,
    pub end: Vec<Action>,
    pub disabled: bool,
}

impl Item {
    fn actions(&self, side: Side) -> &[Action] {
        match side {
            Side::Start => &self.start,
            Side::End => &self.end,
        }
    }

    fn has_actions(&self) -> bool {
        !self.start.is_empty() || !self.end.is_empty()
    }
}

/// A row to draw over its buttons.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub item: &'a Item,
    /// Its place in the list.
    pub at: usize,
    /// The key of the element that takes focus, for a ring.
    pub focus: &'a str,
    /// The side whose buttons are in view.
    pub open: Option<Side>,
}

/// A button to draw behind a row.
#[derive(Clone, Copy, Debug)]
pub struct Button<'a> {
    pub action: &'a Action,
    /// The place of its row in the list.
    pub row: usize,
    pub side: Side,
    /// Its place from the outer edge.
    pub at: usize,
    /// Letting go now runs this action.
    pub armed: bool,
}

/// The list for one render.
#[derive(Clone, Debug)]
pub struct Options {
    pub id: String,
    pub name: String,
    pub items: Vec<Item>,
    /// The width of one button.
    pub action_width: f32,
    /// The name of the button that shows the actions of a row. The label of the
    /// row follows it.
    pub more: String,
    /// Run the first action of a side on a long swipe.
    pub full_swipe: bool,
    pub rtl: bool,
    /// How a row settles. [`Spring::NONE`] skips the motion.
    pub motion: Spring,
}

/// What pressing a row does. It gets the key of the row.
pub type Press<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

type Run<S> = Rc<dyn Fn(&mut S, &str, &str, &mut Tx) -> bool>;

/// What the app does with the rows. Build it once for each view.
pub struct Host<S> {
    model: Rc<dyn Fn(&mut S) -> &mut Model>,
    run: Run<S>,
    press: Option<Press<S>>,
}

impl<S> Clone for Host<S> {
    fn clone(&self) -> Self {
        Self {
            model: self.model.clone(),
            run: self.run.clone(),
            press: self.press.clone(),
        }
    }
}

impl<S: 'static> Host<S> {
    /// `on_action` gets the keys of the row and the action, and returns false to
    /// refuse, which keeps the buttons in view.
    pub fn new(
        model: impl Fn(&mut S) -> &mut Model + 'static,
        on_action: impl Fn(&mut S, &str, &str, &mut Tx) -> bool + 'static,
    ) -> Self {
        Self {
            model: Rc::new(model),
            run: Rc::new(on_action),
            press: None,
        }
    }

    /// Make the rows pressable.
    #[must_use]
    pub fn on_press(mut self, press: Press<S>) -> Self {
        self.press = Some(press);
        self
    }

    /// Run an action. An app that refuses keeps the row open.
    fn act(&self, state: &mut S, key: &str, action: &str, tx: &mut Tx) -> bool {
        let inside = (self.model)(state).has_focus(key);
        let ran = (self.run)(state, key, action, tx);
        if ran {
            let model = (self.model)(state);
            model.close();
            if inside {
                model.focus(key, None, tx);
            }
        }
        ran
    }
}

/// What one row remembers between frames.
#[derive(Clone, Debug)]
struct Slot {
    offset: Live<[f32; 2]>,
    /// The width of its tray.
    tray: Live<f32>,
    width: Rc<Cell<f32>>,
    /// The side that the row last uncovered. It stays while the row moves back.
    side: Rc<Cell<Option<Side>>>,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            offset: Live::new([0.; 2]),
            tray: Live::new(0.),
            width: Rc::default(),
            side: Rc::default(),
        }
    }
}

/// The fingers of one scroll gesture over a row.
#[derive(Clone, Copy, Debug)]
struct Scroll {
    sum: Point,
    at: Ms,
    /// The platform says when the fingers lift.
    phased: bool,
    /// It scrolls something else.
    over: bool,
}

/// A button, by its side and its place from the outer edge.
type Place = (Side, usize);

/// What the last view drew, and what it asks for.
#[derive(Debug, Default)]
struct Drawn {
    options: Option<Rc<Options>>,
    /// How often the rows changed.
    changes: u64,
    /// The row that takes focus, because the one that had it is gone.
    heir: Option<String>,
    /// Nothing is left that could have focus.
    bare: bool,
}

/// The open row and the keyboard's place in the list.
#[derive(Debug, Default)]
pub struct Model {
    core: Core<String>,
    slots: RefCell<HashMap<String, Slot>>,
    drawn: RefCell<Drawn>,
    focused: Option<(String, Option<Place>)>,
    /// The row that Tab reaches, and its place for when it goes away.
    current: RefCell<Option<String>>,
    at: Cell<usize>,
    scroll: Option<Scroll>,
    /// The press that ends a swipe is no click.
    swiped: bool,
    /// A drag that Escape ended goes on without the row.
    escaped: bool,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// The row that shows its buttons, and on which side.
    pub fn open(&self) -> Option<(&str, Side)> {
        self.core.open().map(|open| (open.key.as_str(), open.side))
    }

    /// Show the buttons of a drawn row, which hides those of any other. Returns
    /// false if it has none there.
    pub fn show(&mut self, key: &str, side: Side) -> bool {
        let Some(shape) = self.shape(key) else {
            return false;
        };
        let shown = self.core.show(key.to_owned(), shape, side);
        self.settle(0.);
        shown
    }

    /// Hide the buttons.
    pub fn close(&mut self) {
        self.core.close();
        self.settle(0.);
    }

    /// Let go of a row when a trackpad that never says so has rested. Call this
    /// from the app's `poll` hook. Returns whether the row settled.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(scroll) = self.scroll.filter(|scroll| !scroll.phased) else {
            return false;
        };
        let due = scroll.at.after(QUIET);
        if now(tx) < due {
            tx.wake_at(due.as_secs());
            return false;
        }
        self.scroll = None;
        let swiping = !scroll.over;
        if swiping {
            self.release(tx);
        }
        swiping
    }

    fn slot(&self, key: &str) -> Slot {
        let mut slots = self.slots.borrow_mut();
        slots.entry(key.to_owned()).or_default().clone()
    }

    fn options(&self) -> Option<Rc<Options>> {
        self.drawn.borrow().options.clone()
    }

    fn shape(&self, key: &str) -> Option<Shape> {
        let options = self.options()?;
        let item = options.items.iter().find(|item| item.key == key)?;
        let width = self.slot(key).width.get();
        let tray = |actions: &[Action]| {
            let wide = options.action_width * count(actions);
            Tray {
                width: if width > 0. {
                    wide.min(width * MOST)
                } else {
                    wide
                },
                actions: actions.len(),
            }
        };
        Some(Shape {
            width,
            start: tray(&item.start),
            end: tray(&item.end),
            rtl: options.rtl,
            disabled: item.disabled,
            full_swipe: options.full_swipe.then_some(FULL_SWIPE),
        })
    }

    /// Move every row to where it belongs. A released one starts at the speed of
    /// the hand, in pixels a second.
    fn settle(&self, speed: f32) {
        let Some(options) = self.options() else {
            return;
        };
        for item in &options.items {
            let Some(shape) = self.shape(&item.key) else {
                continue;
            };
            let slot = self.slot(&item.key);
            let to = self.core.offset(&item.key, shape);
            let draft = self.core.draft(&item.key);
            let side = draft.map(|draft| draft.side).or(self.core.side(&item.key));
            if side.is_some() {
                slot.side.set(side);
            }
            let room = slot.side.get().map_or(0., |side| room(shape, side));
            let wide = to.abs().max(room);
            if draft.is_some() {
                slot.offset.snap([to, 0.]);
                slot.tray.snap(wide);
            } else if speed == 0. {
                slot.offset.set([to, 0.]);
                slot.tray.set(wide);
            } else {
                slot.offset.set_with_velocity([to, 0.], [speed, 0.]);
                slot.tray.set(wide);
            }
        }
    }

    fn has_focus(&self, key: &str) -> bool {
        self.focused.as_ref().is_some_and(|(on, _)| on == key)
    }

    fn focus(&mut self, key: &str, button: Option<Place>, tx: &mut Tx) {
        let Some(options) = self.options() else {
            return;
        };
        let target = match button {
            None => Some(row_key(&options.id, key)),
            Some((side, at)) => options
                .items
                .iter()
                .find(|item| item.key == key)
                .and_then(|item| item.actions(side).get(at))
                .map(|action| button_key(&options.id, key, side, &action.key)),
        };
        if let Some(target) = target {
            self.current.replace(Some(key.to_owned()));
            let ring = tx.focus_visible();
            tx.focus(target, ring);
        }
    }

    /// Take the rows of this view. Focus stays in the list when its row goes.
    fn take(&self, options: &Rc<Options>) {
        let items = &options.items;
        let mut drawn = self.drawn.borrow_mut();
        let before = drawn.options.replace(options.clone());
        if before.is_none_or(|before| before.items != *items || before.rtl != options.rtl) {
            drawn.changes += 1;
            let mut slots = self.slots.borrow_mut();
            slots.retain(|key, _| items.iter().any(|item| item.key == *key));
        }
        let stands = |key: &String| items.iter().position(|i| i.key == *key && !i.disabled);
        let focused = self.focused.as_ref();
        let current = focused.map(|(key, _)| key.clone());
        let current = current.or_else(|| self.current.borrow().clone());
        let at = current.as_ref().and_then(stands).or_else(|| {
            let (before, after) = items.split_at(self.at.get().min(items.len()));
            let mut near = after.iter().chain(before.iter().rev());
            stands(&near.find(|item| !item.disabled)?.key)
        });
        self.at.set(at.unwrap_or_default());
        let current = at.and_then(|at| items.get(at)).map(|item| item.key.clone());
        self.current.replace(current.clone());
        drawn.heir = None;
        drawn.bare = focused.is_some() && current.is_none();
        let (Some((key, button)), Some(current)) = (focused, current) else {
            return;
        };
        let hidden = button.is_some_and(|(side, at)| {
            let item = items.iter().find(|item| item.key == *key);
            self.core.side(key) != Some(side)
                || item.is_none_or(|item| item.actions(side).len() <= at)
        });
        if current != *key || hidden {
            drawn.heir = Some(current);
        }
    }

    /// Forget what the last change of the rows took away.
    fn sync(&mut self, tx: &mut Tx) {
        let Some(options) = self.options() else {
            return;
        };
        let gone = |key: &String, side: Option<Side>| {
            let item = options.items.iter().find(|item| item.key == *key);
            item.is_none_or(|item| {
                item.disabled || side.is_some_and(|side| item.actions(side).is_empty())
            })
        };
        let open = self.core.open().map(|open| (open.key.clone(), open.side));
        if let Some((key, side)) = open
            && gone(&key, Some(side))
        {
            self.core.disable(&key);
        }
        let held = self.core.pressed().cloned();
        if let Some(key) = held.filter(|key| gone(key, None)) {
            self.core.disable(&key);
        }
        self.settle(0.);
        let (heir, bare) = {
            let mut drawn = self.drawn.borrow_mut();
            (drawn.heir.take(), drawn.bare)
        };
        if let Some(key) = heir {
            self.focus(&key, None, tx);
        } else if bare {
            self.focused = None;
        }
    }

    /// The hand let go. Returns the row and the action of a full swipe, which
    /// the app may refuse.
    fn release(&mut self, tx: &mut Tx) -> Option<(String, Action)> {
        let now = now(tx);
        let speed = self.core.velocity(now) * 1000.;
        let moved = self.core.pressed().cloned();
        let moved = moved.filter(|key| self.core.draft(key).is_some());
        let before = self.core.open().cloned();
        let mut full = None;
        self.core.finish(now, false, |key, side| {
            full = Some((key.clone(), side));
            false
        });
        let after = self.core.open().cloned();
        // Rune never takes a drag for a click.
        self.swiped = moved.is_none() && (self.swiped || (before.is_some() && after.is_none()));
        self.settle(speed);
        let options = self.options()?;
        let item = |key: &String| options.items.iter().find(|item| item.key == *key);
        if let Some((key, side)) = full {
            let action = item(&key)?.actions(side).first()?.clone();
            return Some((key, action));
        }
        if let Some(open) = after.filter(|open| moved.is_some() && before.as_ref() != Some(open)) {
            say(labels(item(&open.key)?.actions(open.side)), tx);
        }
        None
    }

    fn grabbed(&mut self, key: &str, at: Point, tx: &Tx) {
        let Some(shape) = self.shape(key) else {
            return;
        };
        self.core.cancel();
        self.escaped = false;
        // A press that only hides the buttons of another row does nothing else.
        self.swiped = self.core.open().is_some_and(|open| open.key != key);
        self.core.begin(key.to_owned(), shape, at, now(tx));
        self.settle(0.);
    }

    /// Follow the hand. Returns whether the view has to change.
    fn moved(&mut self, key: &str, at: Point, tx: &Tx) -> (Motion, bool) {
        let look = |core: &Core<String>| {
            let draft = core.draft(&key.to_owned());
            draft.map(|draft| (draft.side, draft.full))
        };
        let before = look(&self.core);
        let motion = self.core.update(at, now(tx));
        if motion == Motion::Swiping {
            self.settle(0.);
        }
        (motion, look(&self.core) != before)
    }

    /// Returns whether the gesture moves a row rather than what is around it,
    /// and whether the fingers let go of it.
    fn scrolled(&mut self, key: &str, event: &WheelEvent, tx: &mut Tx) -> (bool, bool) {
        let pass = (false, false);
        // Rune keeps what coasts on after a swipe with the row that took it.
        if !event.precise || event.momentum {
            return pass;
        }
        let now = now(tx);
        let fresh = |phased| Scroll {
            sum: [0.; 2],
            at: now,
            phased,
            over: false,
        };
        let (mut scroll, begins) = match (event.phase, self.scroll) {
            (GesturePhase::Began, _) => (fresh(true), true),
            (GesturePhase::Moved, Some(scroll))
                if scroll.phased || now.since(scroll.at) <= QUIET =>
            {
                (scroll, false)
            }
            (GesturePhase::Ended, Some(scroll)) => (scroll, false),
            (GesturePhase::Moved, _) => (fresh(false), true),
            (GesturePhase::Ended, None) => return pass,
        };
        if begins {
            self.core.cancel();
            let shape = self.shape(key).map(|shape| Shape {
                // A pause is no sign that somebody let go, so it runs nothing.
                full_swipe: shape.full_swipe.filter(|_| scroll.phased),
                ..shape
            });
            let begun =
                shape.is_some_and(|shape| self.core.begin(key.to_owned(), shape, [0.; 2], now));
            scroll.over = !begun;
            self.settle(0.);
        }
        scroll.sum = [scroll.sum[0] + event.dx, scroll.sum[1] + event.dy];
        scroll.at = now;
        let mut swiping = false;
        if !scroll.over {
            let (motion, _) = self.moved(key, scroll.sum, tx);
            swiping = motion == Motion::Swiping;
            scroll.over = motion == Motion::Scroll;
        }
        self.scroll = Some(scroll);
        if event.phase == GesturePhase::Ended {
            self.scroll = None;
            if event.cancelled || !swiping {
                self.core.cancel();
                self.settle(0.);
                return (swiping, false);
            }
        } else if swiping && !scroll.phased {
            tx.wake_at(now.after(QUIET).as_secs());
        }
        (swiping, swiping && event.phase == GesturePhase::Ended)
    }

    /// Returns whether the key was used.
    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if !listbox::plain(event) {
            return false;
        }
        if event.key == Key::Escape && self.core.cancel() {
            self.escaped = true;
            self.swiped = true;
            if let Some(scroll) = &mut self.scroll {
                scroll.over = true;
            }
            self.settle(0.);
            return true;
        }
        let Some((key, button)) = self.focused.clone() else {
            return false;
        };
        let input = if event.key == Key::Left {
            Input::Left
        } else if event.key == Key::Right {
            Input::Right
        } else if event.key == Key::Escape {
            Input::Escape
        } else {
            return self.step(&event.key, tx);
        };
        let Some(shape) = self.shape(&key) else {
            return false;
        };
        // The core counts in reading order.
        let flip = |side: Side, at: usize| match side {
            Side::Start => at,
            Side::End => shape.end.actions.saturating_sub(1).saturating_sub(at),
        };
        let at = button.map(|(side, at)| flip(side, at));
        let focus = self.core.key(key.clone(), shape, input, at);
        self.settle(0.);
        match focus {
            None => return false,
            Some(Focus::Stay) => {}
            Some(Focus::Row) => self.focus(&key, None, tx),
            Some(Focus::Action(side, at)) => self.focus(&key, Some((side, flip(side, at))), tx),
        }
        true
    }

    /// Move to another row, which hides the buttons of this one.
    fn step(&mut self, key: &Key, tx: &mut Tx) -> bool {
        let Some(options) = self.options() else {
            return false;
        };
        let at = self.at.get();
        let live = |(_, item): &(usize, &Item)| !item.disabled;
        let mut rows = options.items.iter().enumerate();
        let found = if *key == Key::Up {
            rows.take(at).rfind(live)
        } else if *key == Key::Down {
            rows.skip(at + 1).find(live)
        } else if *key == Key::Home {
            rows.find(live)
        } else if *key == Key::End {
            rows.rfind(live)
        } else {
            return false;
        };
        if let Some((at, item)) = found {
            self.at.set(at);
            self.core.outside(Some(&item.key));
            self.settle(0.);
            self.focus(&item.key, None, tx);
        }
        true
    }

    fn focus_changed(&mut self, key: &str, button: Option<Place>, inside: bool) {
        let place = (key.to_owned(), button);
        if inside {
            self.focused = Some(place);
        } else if self.focused.as_ref() == Some(&place) {
            self.focused = None;
        }
    }
}

fn now(tx: &Tx) -> Ms {
    Ms::secs(tx.clock())
}

fn count(actions: &[Action]) -> f32 {
    actions.iter().map(|_| 1.).sum()
}

fn room(shape: Shape, side: Side) -> f32 {
    match side {
        Side::Start => shape.start.width,
        Side::End => shape.end.width,
    }
}

fn labels(actions: &[Action]) -> String {
    let labels: Vec<_> = actions.iter().map(|action| action.label.as_str()).collect();
    labels.join(", ")
}

fn say(words: String, tx: &mut Tx) {
    tx.announce(words, LiveRegion::Polite);
}

/// Item keys may hold slashes, which separate keys in a Rune path.
fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The element key of a row.
pub fn row_key(id: &str, key: &str) -> String {
    format!("{id}-row-{}", escape(key))
}

/// The element key of a button behind a row.
pub fn button_key(id: &str, row: &str, side: Side, action: &str) -> String {
    let side = match side {
        Side::Start => "start",
        Side::End => "end",
    };
    format!("{}-{side}-{}", row_key(id, row), escape(action))
}

/// The element key of the button that shows the actions of a row.
pub fn more_key(id: &str, row: &str) -> String {
    format!("{}-more", row_key(id, row))
}

/// Draw the rows into `element`. `face` draws a row over its buttons, opaque,
/// with a place for the button that shows them, which comes without a look.
/// `button` draws a button behind it.
pub fn list<S: 'static>(
    element: El,
    options: Options,
    model: &Model,
    face: impl Fn(Row<'_>, Option<El>) -> El,
    button: impl Fn(Button<'_>) -> El,
    host: &Host<S>,
) -> El {
    let options = Rc::new(options);
    model.take(&options);
    let out = host.model.clone();
    let mut list = element
        .key(options.id.as_str())
        .role("list")
        .label(options.name.as_str())
        .dir(if options.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .on_any_press(move |s: &mut S, _, at: PointerEvent, tx| {
            let model = out(s);
            if !overlay::inside(at) && model.core.outside(None) {
                model.settle(0.);
            } else {
                tx.live_only();
            }
        });
    for (at, item) in options.items.iter().enumerate() {
        let id = row_key(&options.id, &item.key);
        let slot = model.slot(&item.key);
        let shown = Row {
            item,
            at,
            focus: &id,
            open: model.core.side(&item.key),
        };
        let content = face(shown, more(item, &options, model, host))
            .w_full()
            .live_offset(slot.offset.smooth(options.motion));
        let frame = frame(at, item, &options, model, host);
        let tray = tray(at, item, &options, model, &button, host);
        list = list.child(frame.children(tray).child(content));
    }
    let changes = model.drawn.borrow().changes;
    let sync = host.model.clone();
    list.child(
        el().key(format!("{}-rows-{changes}", options.id))
            .absolute(0., 0.)
            .size(0., 0.)
            .a11y_hidden()
            .transition(Transition::none())
            .on_mount(move |s: &mut S, tx| sync(s).sync(tx)),
    )
    .children(heir(&options, model, host))
}

/// Hands focus on when the element that had it goes away.
fn heir<S: 'static>(options: &Options, model: &Model, host: &Host<S>) -> Option<El> {
    let drawn = model.drawn.borrow();
    let key = drawn.heir.as_ref()?;
    let sync = host.model.clone();
    let heir = el()
        .key(format!("{}-heir-{}", options.id, escape(key)))
        .absolute(0., 0.)
        .size(0., 0.)
        .a11y_hidden()
        .transition(Transition::none());
    Some(heir.on_mount(move |s: &mut S, tx| sync(s).sync(tx)))
}

fn frame<S: 'static>(
    at: usize,
    item: &Item,
    options: &Options,
    model: &Model,
    host: &Host<S>,
) -> El {
    let slot = model.slot(&item.key);
    let element = el()
        .key(row_key(&options.id, &item.key))
        .w_full()
        .clip_rounded(0.)
        .transition(Transition::none())
        .motion(Spring::NONE)
        .role("listitem")
        .label(item.label.as_str())
        .position_in_set(at + 1, options.items.len())
        .on_layout_any(move |rect, tx| {
            if (slot.width.replace(rect[2]) - rect[2]).abs() < 0.5 {
                tx.live_only();
            }
        });
    if item.disabled {
        return element.disabled(true);
    }
    let current = model.current.borrow().as_ref() == Some(&item.key);
    let (focus, drag, wheel, press) = (host.clone(), host.clone(), host.clone(), host.clone());
    let keys = host.model.clone();
    let (on, dragged, over, key) = (
        item.key.clone(),
        item.key.clone(),
        item.key.clone(),
        item.key.clone(),
    );
    let element = element
        .focusable(true)
        .tab_index(if current { 0 } else { -1 })
        .on_focus_change(move |s: &mut S, inside, _| {
            (focus.model)(s).focus_changed(&on, None, inside);
        })
        // Having the keys here makes a press on the button that shows the actions
        // focus the row on the way down. A browser takes no focus on the way up.
        .on_key(move |s: &mut S, event, tx| keys(s).key(event, tx))
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .on_drag(move |s: &mut S, event: &mut Drag, tx| dragging(&drag, s, &dragged, event, tx))
        .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
            let (swiping, done) = (wheel.model)(s).scrolled(&over, &event, tx);
            if done {
                released(&wheel, s, tx);
            }
            swiping
        });
    let Some(act) = press.press.clone() else {
        return element;
    };
    element
        .on_press(move |s: &mut S, tx: &mut Tx| {
            if !std::mem::take(&mut (press.model)(s).swiped) {
                act(s, &key, tx);
            }
        })
        .press_on_return()
        .role("listitem")
}

fn dragging<S: 'static>(host: &Host<S>, s: &mut S, key: &str, event: &Drag, tx: &mut Tx) {
    let model = (host.model)(s);
    let at = [event.dx, event.dy];
    match event.phase {
        Phase::Down => model.grabbed(key, at, tx),
        Phase::Move if model.escaped => tx.live_only(),
        Phase::Move => {
            if !model.moved(key, at, tx).1 {
                tx.live_only();
            }
        }
        Phase::Up if event.cancelled() => {
            model.core.cancel();
            model.swiped = false;
            model.settle(0.);
        }
        Phase::Up => released(host, s, tx),
    }
}

fn released<S: 'static>(host: &Host<S>, s: &mut S, tx: &mut Tx) {
    let Some((key, action)) = (host.model)(s).release(tx) else {
        return;
    };
    let options = (host.model)(s).options();
    let item = |options: &Options| options.items.iter().find(|i| i.key == key).cloned();
    let item = options.as_deref().and_then(item);
    let ran = host.act(s, &key, &action.key, tx);
    let Some(item) = item else { return };
    if ran {
        say(format!("{}, {}", action.label, item.label), tx);
    } else if let Some((_, side)) = (host.model)(s).open() {
        say(labels(item.actions(side)), tx);
    }
}

/// The button for the mouse and for assistive technology. The keyboard has the
/// arrow keys, so Tab goes past it.
fn more<S: 'static>(item: &Item, options: &Options, model: &Model, host: &Host<S>) -> Option<El> {
    if item.disabled || !item.has_actions() {
        return None;
    }
    let (get, key) = (host.model.clone(), item.key.clone());
    let element = el()
        .key(more_key(&options.id, &item.key))
        .role("button")
        .label(format!("{}, {}", options.more, item.label))
        .expanded(model.core.side(&item.key).is_some())
        .focusable(false)
        .on_press(move |s: &mut S, tx: &mut Tx| {
            let model = get(s);
            if let Some(shape) = model.shape(&key) {
                model.core.cycle(key.clone(), shape);
                model.settle(0.);
                model.focus(&key, None, tx);
            }
        });
    Some(element)
}

/// The buttons that a moved row uncovers. They do nothing until it rests open.
fn tray<S: 'static>(
    at: usize,
    item: &Item,
    options: &Options,
    model: &Model,
    draw: &impl Fn(Button<'_>) -> El,
    host: &Host<S>,
) -> Option<El> {
    let slot = model.slot(&item.key);
    let side = slot.side.get()?;
    let shape = model.shape(&item.key)?;
    let draft = model.core.draft(&item.key);
    let full = draft.is_some_and(|draft| draft.full);
    let live = draft.is_none() && model.core.side(&item.key) == Some(side);
    let actions = item.actions(side);
    let room = room(shape, side);
    let each = room / count(actions);
    let mut buttons = Vec::with_capacity(actions.len());
    for (place, action) in actions.iter().enumerate() {
        let first = place == 0;
        if full && !first {
            continue;
        }
        let shown = Button {
            action,
            row: at,
            side,
            at: place,
            armed: full,
        };
        let element = draw(shown)
            .key(button_key(&options.id, &item.key, side, &action.key))
            .h_full()
            .transition(Transition::none())
            .motion(Spring::NONE);
        // The first one takes what a longer swipe uncovers.
        let element = if first {
            element.grow(1.).min_w(each)
        } else {
            element.w(each)
        };
        let (act, watch) = (host.clone(), host.model.clone());
        let (on, key, name) = (item.key.clone(), item.key.clone(), action.key.clone());
        buttons.push(
            element
                .role("button")
                .label(action.label.as_str())
                .focusable(live)
                .tab_index(-1)
                .press_on_return()
                .on_focus_change(move |s: &mut S, inside, _| {
                    watch(s).focus_changed(&on, Some((side, place)), inside);
                })
                .on_press(move |s: &mut S, tx: &mut Tx| {
                    act.act(s, &key, &name, tx);
                }),
        );
    }
    let mut across = row()
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .transition(Transition::none())
        .motion(Spring::NONE);
    if side == Side::End {
        buttons.reverse();
        across = across.justify_end();
    }
    let tray = row()
        .h_full()
        .clip_rounded(0.)
        .w(slot.tray.get())
        .live_width(slot.tray.smooth(options.motion))
        .transition(Transition::none())
        .motion(Spring::NONE)
        .children(buttons);
    let across = across.child(tray);
    Some(if live {
        across
    } else {
        across.inert().a11y_hidden()
    })
}
