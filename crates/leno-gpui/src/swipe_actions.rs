//! A list whose rows slide aside to show buttons. Keep a [`SwipeActions`] in
//! the view and connect it with [`SwipeActions::bind`]. Rows follow a finger, a
//! trackpad or the mouse, and a full swipe runs the first action of a side. The
//! arrow keys and a button in each row reach the same actions.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, ClickEvent, DispatchPhase, Div, EntityId, FocusHandle, KeyDownEvent, MouseButton,
    MouseMoveEvent, MouseUpEvent, Role, ScrollEvent, SharedString, Stateful, Task, TouchPhase,
    Window, canvas, div, prelude::*, px,
};
pub use leno::behavior::swipe_actions::Side;
use leno::{
    Ms,
    behavior::swipe_actions::{
        FULL_SWIPE, Focus, Key, Motion, QUIET, Row as Shape, SwipeActions as Core, Tray,
    },
};
use web_time::Instant;

use crate::{async_options::announcement, choices::activation_keys, spring::Spring};

/// The most of its row that a tray covers.
const MOST: f32 = 0.8;

/// A button behind a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub key: SharedString,
    pub label: SharedString,
}

/// One row. The first action of each side sits at the outer edge, and a full
/// swipe runs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    /// Unique in the list.
    pub key: SharedString,
    /// What the row says, for people who cannot see it.
    pub label: SharedString,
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
    /// The side whose buttons are in view.
    pub open: Option<Side>,
    /// The keyboard is on the row.
    pub focused: bool,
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
    /// The keyboard is on the button.
    pub focused: bool,
    /// Letting go now runs this action.
    pub armed: bool,
}

fn count(actions: &[Action]) -> f32 {
    actions.iter().map(|_| 1.).sum()
}

/// The list for one render.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub items: &'a [Item],
    /// The width of one button.
    pub action_width: f32,
    /// The name of the button that shows the actions of a row. The label of the
    /// row follows it.
    pub more: &'a str,
    /// Run the first action of a side on a long swipe.
    pub full_swipe: bool,
    pub rtl: bool,
    /// How long a row takes to settle, in seconds. Zero skips the motion.
    pub seconds: f32,
}

type Run = Rc<dyn Fn(&str, &str, &mut Window, &mut App) -> bool>;
/// What pressing a row does. It gets the key of the row.
pub type Press = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// What one row remembers between frames.
struct Held {
    focus: FocusHandle,
    start: Vec<FocusHandle>,
    end: Vec<FocusHandle>,
    width: Rc<Cell<f32>>,
    spring: Spring,
}

impl Held {
    fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle(),
            start: Vec::new(),
            end: Vec::new(),
            width: Rc::default(),
            spring: Spring::new(0.),
        }
    }

    fn buttons(&self, side: Side) -> &[FocusHandle] {
        match side {
            Side::Start => &self.start,
            Side::End => &self.end,
        }
    }
}

/// The fingers of one scroll gesture over a row.
#[derive(Clone, Copy)]
struct Scroll {
    sum: leno::Point,
    at: Ms,
    /// The platform says when the fingers lift.
    phased: bool,
    /// It scrolls something else.
    over: bool,
}

struct State {
    core: RefCell<Core<SharedString>>,
    items: RefCell<Vec<Item>>,
    rows: RefCell<HashMap<SharedString, Held>>,
    /// The row that Tab reaches, and its place for when it goes away.
    current: RefCell<Option<SharedString>>,
    at: Cell<usize>,
    /// Where the mouse went down.
    grab: Cell<bool>,
    scroll: Cell<Option<Scroll>>,
    phased: Cell<bool>,
    /// What scrolls on after a swipe belongs to it.
    coasting: Cell<bool>,
    /// The press that ends a swipe is no click.
    swiped: Cell<bool>,
    timer: RefCell<Option<Task<()>>>,
    said: RefCell<Option<(u64, SharedString)>>,
    shape: Cell<Look>,
    origin: Instant,
}

#[derive(Clone, Copy, Default)]
struct Look {
    action_width: f32,
    full_swipe: bool,
    rtl: bool,
}

/// What the app does with the rows, for one render.
#[derive(Clone)]
struct Host {
    run: Run,
    page: EntityId,
}

/// A clonable handle to the open row and the keyboard's place in the list.
#[derive(Clone)]
pub struct SwipeActions(Rc<State>);

impl SwipeActions {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            core: RefCell::default(),
            items: RefCell::default(),
            rows: RefCell::default(),
            current: RefCell::default(),
            at: Cell::default(),
            grab: Cell::default(),
            scroll: Cell::default(),
            phased: Cell::default(),
            coasting: Cell::default(),
            swiped: Cell::default(),
            timer: RefCell::default(),
            said: RefCell::default(),
            shape: Cell::default(),
            origin: cx.background_executor().now(),
        }))
    }

    /// The row that shows its buttons, and on which side.
    pub fn open(&self) -> Option<(SharedString, Side)> {
        let core = self.0.core.borrow();
        core.open().map(|open| (open.key.clone(), open.side))
    }

    /// Show the buttons of a drawn row, which hides those of any other. Returns
    /// false if it has none there. Request a new frame after it.
    pub fn show(&self, key: &str, side: Side) -> bool {
        let shape = self.shape(key);
        let key = SharedString::from(key.to_owned());
        shape.is_some_and(|shape| self.0.core.borrow_mut().show(key, shape, side))
    }

    /// Hide the buttons. Request a new frame after it.
    pub fn close(&self) {
        self.0.core.borrow_mut().close();
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.saturating_duration_since(self.0.origin).as_secs_f64())
    }

    fn shape(&self, key: &str) -> Option<Shape> {
        let items = self.0.items.borrow();
        let item = items.iter().find(|item| item.key == key)?;
        let rows = self.0.rows.borrow();
        let width = rows.get(key)?.width.get();
        let look = self.0.shape.get();
        let tray = |actions: &[Action]| {
            let wide = look.action_width * count(actions);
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
            rtl: look.rtl,
            disabled: item.disabled,
            full_swipe: look.full_swipe.then_some(FULL_SWIPE),
        })
    }

    /// The row and the button that have focus. Buttons count from the outer edge.
    fn focused(&self, window: &Window) -> Option<(SharedString, Option<(Side, usize)>)> {
        self.0.rows.borrow().iter().find_map(|(key, row)| {
            if row.focus.is_focused(window) {
                return Some((key.clone(), None));
            }
            [Side::Start, Side::End].into_iter().find_map(|side| {
                let at = row.buttons(side).iter().position(|f| f.is_focused(window));
                at.map(|at| (key.clone(), Some((side, at))))
            })
        })
    }

    fn focus(&self, key: &str, button: Option<(Side, usize)>, window: &mut Window, cx: &mut App) {
        let handle = {
            let rows = self.0.rows.borrow();
            rows.get(key).and_then(|row| match button {
                Some((side, at)) => row.buttons(side).get(at).cloned(),
                None => Some(row.focus.clone()),
            })
        };
        if let Some(handle) = handle {
            self.0.current.replace(Some(key.to_owned().into()));
            handle.focus(window, cx);
        }
    }

    /// Take the rows of this render. Focus stays in the list when its row goes.
    fn sync(&self, items: &[Item], window: &mut Window, cx: &mut App) {
        let state = &self.0;
        let focused = self.focused(window);
        if *state.items.borrow() != items {
            state.items.replace(items.to_vec());
            let mut core = state.core.borrow_mut();
            let mut rows = state.rows.borrow_mut();
            rows.retain(|key, _| {
                let kept = items.iter().any(|item| item.key == *key);
                if !kept {
                    core.disable(key);
                }
                kept
            });
            for item in items {
                let row = rows
                    .entry(item.key.clone())
                    .or_insert_with(|| Held::new(cx));
                let handle = || cx.focus_handle().tab_stop(false);
                row.start.resize_with(item.start.len(), handle);
                row.end.resize_with(item.end.len(), handle);
                let side = core.side(&item.key);
                if item.disabled || side.is_some_and(|side| item.actions(side).is_empty()) {
                    core.disable(&item.key);
                }
            }
        }
        let stands = |key: &SharedString| items.iter().position(|i| i.key == *key && !i.disabled);
        let current = focused.as_ref().map(|(key, _)| key.clone());
        let current = current.or_else(|| state.current.borrow().clone());
        let at = current.as_ref().and_then(stands).or_else(|| {
            let (before, after) = items.split_at(state.at.get().min(items.len()));
            let near = after.iter().chain(before.iter().rev());
            let near = near.clone().find(|item| !item.disabled)?;
            stands(&near.key)
        });
        state.at.set(at.unwrap_or_default());
        let current = at.and_then(|at| items.get(at)).map(|item| item.key.clone());
        state.current.replace(current.clone());
        let Some((key, button)) = focused else { return };
        let open = state.core.borrow().side(&key);
        let hidden = button.is_some_and(|(side, _)| open != Some(side));
        match current {
            None => window.blur(cx),
            Some(current) if current != key || hidden => self.focus(&current, None, window, cx),
            Some(_) => {}
        }
    }

    fn say(&self, words: String) {
        let mut said = self.0.said.borrow_mut();
        let number = said.as_ref().map_or(0, |(number, _)| number + 1);
        *said = Some((number, words.into()));
    }

    /// Run an action. An app that refuses keeps the row open.
    fn run(&self, key: &str, action: &str, host: &Host, window: &mut Window, cx: &mut App) -> bool {
        let inside = self.focused(window).is_some_and(|(on, _)| on == key);
        let ran = (host.run)(key, action, window, cx);
        if ran {
            self.close();
            if inside {
                self.focus(key, None, window, cx);
            }
        }
        cx.notify(host.page);
        ran
    }

    /// The hand let go.
    fn finish(&self, host: &Host, window: &mut Window, cx: &mut App) {
        let now = self.now(cx);
        let mut core = self.0.core.borrow_mut();
        let speed = core.velocity(now) * 1000.;
        let mut full = None;
        let mut key = None;
        let items = self.0.items.borrow();
        for item in items.iter() {
            if let Some(draft) = core.draft(&item.key) {
                key = Some(item.key.clone());
                if let Some(row) = self.0.rows.borrow_mut().get_mut(&item.key) {
                    row.spring = Spring::moving(draft.offset, speed);
                }
            }
        }
        let before = core.open().cloned();
        // The app runs the action once nothing here is borrowed.
        core.finish(now, false, |key, side| {
            full = Some((key.clone(), side));
            false
        });
        if key.is_some() || (before.is_some() && core.open().is_none()) {
            self.0.swiped.set(true);
        }
        let opened = core.open().cloned().filter(|_| key.is_some());
        drop(core);
        let words = |key: &SharedString, side: Side| {
            let item = items.iter().find(|item| item.key == *key)?;
            let labels: Vec<_> = item
                .actions(side)
                .iter()
                .map(|a| a.label.as_ref())
                .collect();
            Some((
                item.label.clone(),
                item.actions(side).first()?.clone(),
                labels.join(", "),
            ))
        };
        let first = full.and_then(|(key, side)| Some((words(&key, side)?, key)));
        let opened = opened.filter(|open| before.as_ref() != Some(open));
        let shown = opened.and_then(|open| words(&open.key, open.side));
        drop(items);
        let ran = first.is_some_and(|((name, action, _), key)| {
            let ran = self.run(&key, &action.key, host, window, cx);
            if ran {
                self.say(format!("{}, {name}", action.label));
            }
            ran
        });
        if let Some((_, _, labels)) = shown.filter(|_| !ran) {
            self.say(labels);
        }
        cx.notify(host.page);
    }

    fn grabbed(&self, key: &SharedString, at: leno::Point, page: EntityId, cx: &mut App) {
        self.0.coasting.set(false);
        let Some(shape) = self.shape(key) else { return };
        let now = self.now(cx);
        let mut core = self.0.core.borrow_mut();
        core.cancel();
        let other = core.open().is_some_and(|open| open.key != *key);
        self.0.grab.set(core.begin(key.clone(), shape, at, now));
        // A press that only hides the buttons of another row does nothing else.
        self.0.swiped.set(other);
        cx.notify(page);
    }

    /// Returns whether the gesture moves a row rather than what is around it.
    fn scrolled(
        &self,
        key: &SharedString,
        event: &ScrollEvent,
        host: &Host,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = &self.0;
        if !event.delta.precise() || state.grab.get() {
            return false;
        }
        let now = self.now(cx);
        let fresh = |phased| Scroll {
            sum: [0.; 2],
            at: now,
            phased,
            over: false,
        };
        let before = state.scroll.get();
        let (mut scroll, begins) = match (event.touch_phase, before) {
            (TouchPhase::Cancelled, _) => {
                state.scroll.take();
                cx.notify(host.page);
                return state.core.borrow_mut().cancel();
            }
            (TouchPhase::Started, _) => {
                state.phased.set(true);
                state.coasting.set(false);
                (fresh(true), true)
            }
            (TouchPhase::Moved, Some(scroll)) if scroll.phased || now.since(scroll.at) <= QUIET => {
                (scroll, false)
            }
            (TouchPhase::Ended, Some(scroll)) => (scroll, false),
            (TouchPhase::Moved, _) if state.coasting.get() => return true,
            (TouchPhase::Moved, _) if !state.phased.get() => (fresh(false), true),
            (TouchPhase::Moved | TouchPhase::Ended, _) => return false,
        };
        if begins {
            let mut core = state.core.borrow_mut();
            core.cancel();
            let shape = self.shape(key).map(|shape| Shape {
                // A pause is no sign that somebody let go, so it runs nothing.
                full_swipe: shape.full_swipe.filter(|_| scroll.phased),
                ..shape
            });
            scroll.over = !shape.is_some_and(|shape| core.begin(key.clone(), shape, [0.; 2], now));
        }
        let by = event.delta.pixel_delta(px(0.));
        scroll.sum = [scroll.sum[0] + by.x.as_f32(), scroll.sum[1] + by.y.as_f32()];
        scroll.at = now;
        let mut swiping = false;
        if !scroll.over {
            let motion = state.core.borrow_mut().update(scroll.sum, now);
            swiping = motion == Motion::Swiping;
            scroll.over = motion == Motion::Scroll;
        }
        state.scroll.set(Some(scroll));
        if event.touch_phase == TouchPhase::Ended {
            state.scroll.take();
            if swiping {
                state.coasting.set(true);
                self.finish(host, window, cx);
            } else {
                state.core.borrow_mut().cancel();
            }
        } else if swiping && !scroll.phased {
            self.let_go_after_a_pause(host, window, cx);
        }
        if swiping || begins {
            cx.notify(host.page);
        }
        swiping
    }

    /// Some platforms never say that the fingers lifted.
    fn let_go_after_a_pause(&self, host: &Host, window: &mut Window, cx: &mut App) {
        let state = Rc::downgrade(&self.0);
        let host = host.clone();
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(Duration::from(QUIET)).await;
            cx.update(|window, cx| {
                if let Some(this) = state.upgrade().map(Self) {
                    let fired = this.0.timer.take();
                    this.0.scroll.take();
                    this.finish(&host, window, cx);
                    drop(fired);
                }
            })
            .ok();
        });
        self.0.timer.replace(Some(task));
    }

    /// Follow the mouse wherever it goes while it holds a row.
    fn listen(&self, host: &Host, window: &mut Window) {
        let (this, to) = (self.clone(), host.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !this.0.grab.get() {
                return;
            }
            if !event.dragging() {
                this.0.grab.set(false);
                this.finish(&to, window, cx);
                return;
            }
            let at = [event.position.x.as_f32(), event.position.y.as_f32()];
            let now = this.now(cx);
            let motion = this.0.core.borrow_mut().update(at, now);
            match motion {
                Motion::Waiting => {}
                Motion::Scroll => this.0.grab.set(false),
                Motion::Swiping => cx.notify(to.page),
            }
        });
        let (this, to) = (self.clone(), host.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && event.button == MouseButton::Left
                && this.0.grab.take()
            {
                this.finish(&to, window, cx);
            }
        });
    }

    /// Returns whether the key was used.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let name = event.keystroke.key.as_str();
        if name == "escape" && self.0.core.borrow_mut().cancel() {
            self.0.grab.set(false);
            self.0.swiped.set(true);
            if let Some(mut scroll) = self.0.scroll.get() {
                scroll.over = true;
                self.0.scroll.set(Some(scroll));
            }
            self.0.timer.take();
            return true;
        }
        let Some((key, button)) = self.focused(window) else {
            return false;
        };
        let input = match name {
            "left" => Key::Left,
            "right" => Key::Right,
            "escape" => Key::Escape,
            "up" | "down" | "home" | "end" => return self.step(name, window, cx),
            _ => return false,
        };
        let Some(shape) = self.shape(&key) else {
            return false;
        };
        let flip = |side: Side, at: usize| match side {
            Side::Start => at,
            Side::End => (shape.end.actions.saturating_sub(1)).saturating_sub(at),
        };
        let at = button.map(|(side, at)| flip(side, at));
        let focus = self.0.core.borrow_mut().key(key.clone(), shape, input, at);
        match focus {
            None => return false,
            Some(Focus::Stay) => {}
            Some(Focus::Row) => self.focus(&key, None, window, cx),
            Some(Focus::Action(side, at)) => {
                self.focus(&key, Some((side, flip(side, at))), window, cx);
            }
        }
        true
    }

    /// Move to another row, which hides the buttons of this one.
    fn step(&self, key: &str, window: &mut Window, cx: &mut App) -> bool {
        let to = {
            let items = self.0.items.borrow();
            let at = self.0.at.get();
            let live = |(_, item): &(usize, &Item)| !item.disabled;
            let mut rows = items.iter().enumerate();
            let found = match key {
                "up" => rows.take(at).rfind(live),
                "down" => rows.skip(at + 1).find(live),
                "home" => rows.find(live),
                _ => rows.rfind(live),
            };
            found.map(|(at, item)| (at, item.key.clone()))
        };
        if let Some((at, key)) = to {
            self.0.at.set(at);
            self.0.core.borrow_mut().outside(Some(&key));
            self.focus(&key, None, window, cx);
        }
        true
    }

    /// Give `element` an ID. `row` draws a row over its buttons, opaque, with a
    /// place for the button that shows them, which comes without a look. `button`
    /// draws a button behind it. `on_action` gets the keys of the row and the
    /// action, and returns false to refuse. `on_press` makes the rows pressable.
    #[expect(clippy::too_many_arguments, reason = "the parts and events of a row")]
    pub fn bind(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        row: impl Fn(Row<'_>, Option<Stateful<Div>>) -> Div,
        button: impl Fn(Button<'_>) -> Div,
        on_action: impl Fn(&str, &str, &mut Window, &mut App) -> bool + 'static,
        on_press: Option<&Press>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        self.0.shape.set(Look {
            action_width: options.action_width,
            full_swipe: options.full_swipe,
            rtl: options.rtl,
        });
        self.sync(options.items, window, cx);
        let host = Host {
            run: Rc::new(on_action),
            page: window.current_view(),
        };
        let seconds = if cx.reduce_motion() {
            0.
        } else {
            options.seconds
        };
        let (watch, to) = (self.clone(), host.clone());
        let listen = canvas(
            |_, _, _| (),
            move |_, (), window, _| watch.listen(&to, window),
        );
        let (out, keys, page) = (self.clone(), self.clone(), host.page);
        let mut list = element
            .role(Role::List)
            .aria_label(options.name.to_owned())
            .child(listen.absolute().size_0())
            .on_mouse_down_out(move |_, _, cx| {
                if out.0.core.borrow_mut().outside(None) {
                    cx.notify(page);
                }
            })
            .on_key_down(move |event, window, cx| {
                if !window.default_prevented() && keys.key(event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify(page);
                }
            });
        let mut moving = false;
        for (at, item) in options.items.iter().enumerate() {
            let offset = self.settle(&item.key, seconds, &mut moving, cx);
            let frame = self.row(at, item, options, &host, on_press);
            let open = self.0.core.borrow().side(&item.key);
            let shown = Row {
                item,
                at,
                open,
                focused: self.is_lit(&item.key, None, window),
            };
            let more = self.more(item, options.more, open, page);
            let content = row(shown, more).relative().left(px(offset)).w_full();
            let tray = self.tray(at, offset, options, &button, &host, window);
            list = list.child(frame.children(tray).child(content));
        }
        if moving {
            window.request_animation_frame();
        }
        let said = self.0.said.borrow().clone();
        list.children(said.map(|(number, words)| announcement(number, words)))
    }

    fn is_lit(&self, key: &str, button: Option<(Side, usize)>, window: &Window) -> bool {
        window.last_input_was_keyboard()
            && self
                .focused(window)
                .is_some_and(|(on, at)| on == key && at == button)
    }

    /// Where the row is in this frame.
    fn settle(&self, key: &SharedString, seconds: f32, moving: &mut bool, cx: &App) -> f32 {
        let Some(shape) = self.shape(key) else {
            return 0.;
        };
        let core = self.0.core.borrow();
        let target = core.offset(key, shape);
        let held = core.draft(key).is_some();
        let mut rows = self.0.rows.borrow_mut();
        let Some(row) = rows.get_mut(key) else {
            return target;
        };
        if held {
            row.spring = Spring::new(target);
        } else {
            let now = cx.background_executor().now();
            *moving |= row.spring.step(target, seconds, 0.5, now);
        }
        row.spring.value()
    }

    fn row(
        &self,
        at: usize,
        item: &Item,
        options: Options<'_>,
        host: &Host,
        on_press: Option<&Press>,
    ) -> Stateful<Div> {
        let name = format!("{}:{}", options.id, item.key);
        let element = div()
            .id(item.key.clone())
            .debug_selector(move || name)
            .relative()
            .flex_none()
            .w_full()
            .overflow_hidden()
            .role(Role::ListItem)
            .aria_label(item.label.clone())
            .aria_position_in_set(at + 1)
            .aria_size_of_set(options.items.len());
        let rows = self.0.rows.borrow();
        let Some(held) = rows.get(&item.key) else {
            return element;
        };
        let width = held.width.clone();
        let measure = canvas(
            move |at, window, _| {
                let wide = at.size.width.as_f32();
                if (width.replace(wide) - wide).abs() > 0.5 {
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        );
        let element = element.child(measure.absolute().inset_0().size_full());
        let (down, key, page) = (self.clone(), item.key.clone(), host.page);
        let element = element.on_mouse_down(MouseButton::Left, move |event, _, cx| {
            let at = [event.position.x.as_f32(), event.position.y.as_f32()];
            down.grabbed(&key, at, page, cx);
        });
        if item.disabled {
            return element.aria_description("Disabled");
        }
        let current = self.0.current.borrow().as_ref() == Some(&item.key);
        let focus = held.focus.clone().tab_stop(current);
        let (wheel, over, to) = (self.clone(), item.key.clone(), host.clone());
        let element = element
            .track_focus(&focus)
            .on_scroll(move |event, window, cx| {
                if wheel.scrolled(&over, event, &to, window, cx) {
                    cx.stop_propagation();
                }
            });
        let Some(press) = on_press.cloned() else {
            return element;
        };
        let (this, key) = (self.clone(), item.key.clone());
        activation_keys(element, true).on_click(move |click, window, cx| {
            if matches!(click, ClickEvent::Keyboard(_)) || !this.0.swiped.take() {
                press(&key, window, cx);
            }
        })
    }

    /// The button for the mouse and for assistive technology. The keyboard has
    /// the arrow keys, so Tab goes past it.
    fn more(
        &self,
        item: &Item,
        name: &str,
        open: Option<Side>,
        page: EntityId,
    ) -> Option<Stateful<Div>> {
        if item.disabled || !item.has_actions() {
            return None;
        }
        let (this, key, row) = (self.clone(), item.key.clone(), item.key.clone());
        let focus = self.clone();
        let id = format!("{}:more", item.key);
        let element = div()
            .id("more")
            .debug_selector(move || id)
            .role(Role::Button)
            .aria_label(format!("{name}, {}", item.label))
            .aria_expanded(open.is_some())
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // A press here neither starts a swipe nor ends one.
                cx.stop_propagation();
                window.prevent_default();
                focus.focus(&row, None, window, cx);
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                if let Some(shape) = this.shape(&key) {
                    this.0.core.borrow_mut().cycle(key.clone(), shape);
                }
                cx.notify(page);
            });
        Some(element)
    }

    /// The buttons that a moved row uncovers. They do nothing until it rests open.
    fn tray(
        &self,
        row: usize,
        offset: f32,
        options: Options<'_>,
        draw: &impl Fn(Button<'_>) -> Div,
        host: &Host,
        window: &Window,
    ) -> Option<Div> {
        let item = options.items.get(row)?;
        let shape = self.shape(&item.key)?;
        let core = self.0.core.borrow();
        let left = offset > 0.;
        if offset.abs() < 0.5 {
            return None;
        }
        let side = if left == options.rtl {
            Side::End
        } else {
            Side::Start
        };
        let draft = core.draft(&item.key);
        let armed = draft.is_some_and(|draft| draft.full);
        let live = draft.is_none() && core.side(&item.key) == Some(side);
        drop(core);
        let room = match side {
            Side::Start => shape.start.width,
            Side::End => shape.end.width,
        };
        let each = room / count(item.actions(side));
        let rows = self.0.rows.borrow();
        let handles = rows.get(&item.key).map(|row| row.buttons(side));
        let actions = item.actions(side);
        let mut buttons = Vec::with_capacity(actions.len());
        for (at, action) in actions.iter().enumerate() {
            let first = at == 0;
            if armed && !first {
                continue;
            }
            let shown = Button {
                action,
                row,
                side,
                at,
                focused: live && self.is_lit(&item.key, Some((side, at)), window),
                armed: armed && first,
            };
            // The first one takes what a longer swipe uncovers.
            let element = draw(shown).h_full().when_else(
                first,
                |el| el.flex_1().min_w(px(each)),
                |el| el.flex_none().w(px(each)),
            );
            let handle = handles.and_then(|handles| handles.get(at));
            buttons.push(match handle.filter(|_| live) {
                Some(handle) => self
                    .button(element, item, action, handle, host)
                    .into_any_element(),
                None => element.into_any_element(),
            });
        }
        if !left {
            buttons.reverse();
        }
        let tray = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(offset.abs().max(room)))
            .flex()
            .overflow_hidden()
            .children(buttons);
        Some(if left { tray.left_0() } else { tray.right_0() })
    }

    fn button(
        &self,
        element: Div,
        item: &Item,
        action: &Action,
        focus: &FocusHandle,
        host: &Host,
    ) -> Stateful<Div> {
        let id = format!("{}:{}", item.key, action.key);
        let (this, to) = (self.clone(), host.clone());
        let (row, key) = (item.key.clone(), action.key.clone());
        let element = element
            .id(action.key.clone())
            .debug_selector(move || id)
            .role(Role::Button)
            .aria_label(action.label.clone())
            .track_focus(focus)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        activation_keys(element, true).on_click(move |_, window, cx| {
            cx.stop_propagation();
            this.run(&row, &key, &to, window, cx);
        })
    }
}
