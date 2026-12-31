//! A stack of messages in the corner of a window. Keep one [`Toasts`] per
//! window and mount [`Toasts::render`] once, at the root of its view. Timers,
//! hover, keyboard focus and window activation need no wiring.

mod events;
mod render;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyWindowHandle, App, BackgroundExecutor, FocusHandle, SharedString, Subscription, Task, Window,
};
pub use leno::pattern::toast::{Direction, Priority, SWIPE, Stack};
use leno::{
    Ms,
    behavior::swipe::Swipe,
    pattern::toast::{self as pattern, Add, Effect, Focus, Input, Reason, Update},
};
use web_time::Instant;

pub(crate) use events::has_focus;
use render::Card;
pub use render::{Face, Item, Motion, Region};

/// How long a closed toast stays in the stack while it leaves.
pub const EXIT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    Success,
    Error,
    /// Stays open until it is settled or closed.
    Loading,
}

/// One message. The title is its accessible name.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Toast {
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub kind: Kind,
    pub priority: Priority,
    /// Seconds until it closes. None uses five, and zero keeps it open.
    pub timeout: Option<f64>,
    /// The label of its action button.
    pub action: Option<SharedString>,
    pub id: Option<SharedString>,
}

impl Toast {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            kind: Kind::Plain,
            priority: Priority::Low,
            timeout: None,
            action: None,
            id: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// A high priority interrupts a screen reader.
    pub fn priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    /// Close after this many seconds. Zero keeps the toast open.
    pub fn timeout(mut self, seconds: f64) -> Self {
        self.timeout = Some(seconds);
        self
    }

    /// Add a button. It leaves the toast open, so close it from the handler.
    pub fn action(mut self, label: impl Into<SharedString>) -> Self {
        self.action = Some(label.into());
        self
    }

    /// Adding a toast with the ID of an open one replaces its content in place.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    fn words(&self) -> SharedString {
        match &self.description {
            Some(description) => format!("{}. {description}", self.title).into(),
            None => self.title.clone(),
        }
    }

    fn lasts(&self) -> Option<Ms> {
        self.timeout.map(Ms::secs)
    }
}

struct State {
    store: RefCell<pattern::Toasts<Toast>>,
    clock: BackgroundExecutor,
    origin: Instant,
    timer: RefCell<Option<(Ms, Task<()>)>>,
    window: Cell<Option<AnyWindowHandle>>,
    active: Cell<bool>,
    scope: FocusHandle,
    /// What had focus before it entered the stack.
    outside: RefCell<Option<FocusHandle>>,
    /// Focus arrived with the jump key, so Tab past either end goes back.
    jumped: Cell<bool>,
    keys: RefCell<Option<Subscription>>,
    swipe: RefCell<Option<(String, Swipe)>>,
    /// Where a pointer drag began.
    grab: Cell<Option<leno::Point>>,
    over: Cell<bool>,
    cards: RefCell<HashMap<String, Rc<Card>>>,
    announced: Cell<u64>,
}

/// A clonable handle to the toasts of one window.
#[derive(Clone)]
pub struct Toasts(Rc<State>);

impl Toasts {
    pub fn new(cx: &App) -> Self {
        let clock = cx.background_executor().clone();
        Self(Rc::new(State {
            store: RefCell::new(pattern::Toasts::new().exit(Ms::secs(EXIT.as_secs_f64()))),
            origin: clock.now(),
            clock,
            timer: RefCell::default(),
            window: Cell::default(),
            active: Cell::new(true),
            scope: cx.focus_handle(),
            outside: RefCell::default(),
            jumped: Cell::default(),
            keys: RefCell::default(),
            swipe: RefCell::default(),
            grab: Cell::default(),
            over: Cell::default(),
            cards: RefCell::default(),
            announced: Cell::default(),
        }))
    }

    /// Whether nothing is shown, counting toasts that are still leaving.
    pub fn is_empty(&self) -> bool {
        self.0.store.borrow().is_empty()
    }

    /// Whether the toast is open.
    pub fn is_open(&self, id: &str) -> bool {
        self.0.store.borrow().is_live(id)
    }

    /// Whether hover or keyboard focus has spread the stack out.
    pub fn is_expanded(&self) -> bool {
        self.0.store.borrow().expanded()
    }

    /// Show a toast in front of the others and return its ID.
    pub fn add(&self, toast: Toast, cx: &mut App) -> String {
        let repeat = toast.id.as_ref().is_some_and(|id| self.is_open(id));
        let add = Add {
            id: toast.id.as_ref().map(ToString::to_string),
            loading: toast.kind == Kind::Loading,
            priority: toast.priority,
            timeout: toast.lasts(),
            data: toast,
        };
        let (id, effects) = self.0.store.borrow_mut().add(add, self.now());
        self.perform(effects, cx);
        if repeat {
            self.card(&id, |card| card.pulse(self.0.clock.now()));
        }
        id
    }

    /// Show a toast that stays open until it is settled or closed.
    pub fn loading(&self, toast: Toast, cx: &mut App) -> String {
        self.add(toast.kind(Kind::Loading), cx)
    }

    /// Replace a loading toast with its outcome and start its timeout.
    pub fn settle(&self, id: &str, toast: Toast, cx: &mut App) {
        let input = Input::Settle {
            id: id.to_owned(),
            timeout: toast.lasts(),
            priority: toast.priority,
            data: toast,
        };
        self.send(input, cx);
    }

    /// Change an open toast. It is announced again only if its words changed.
    pub fn update(&self, id: &str, change: impl FnOnce(&mut Toast), cx: &mut App) {
        let Some(before) = self.0.store.borrow().get(id).cloned() else {
            return;
        };
        let mut after = before.clone();
        change(&mut after);
        let silent = before.words() == after.words();
        let update = Update {
            loading: Some(after.kind == Kind::Loading),
            priority: Some(after.priority),
            timeout: (after.timeout != before.timeout).then(|| after.lasts()),
            data: Some(after),
        };
        let input = Input::Update(id.to_owned(), update);
        let mut effects = self.0.store.borrow_mut().on(input, self.now());
        effects.retain(|effect| !silent || !matches!(effect, Effect::Announce { .. }));
        self.perform(effects, cx);
    }

    pub fn close(&self, id: &str, cx: &mut App) {
        self.send(Input::Close(id.to_owned(), Reason::Imperative), cx);
    }

    pub fn close_all(&self, cx: &mut App) {
        self.send(Input::CloseAll(Reason::Imperative), cx);
    }

    /// Close from the toast's own close button. If it held keyboard focus, the
    /// next toast takes it, or whatever had focus before the stack did.
    pub fn dismiss(&self, id: &str, cx: &mut App) {
        self.send(Input::Close(id.to_owned(), Reason::ClosePress), cx);
    }

    fn now(&self) -> Ms {
        let elapsed = self.0.clock.now().saturating_duration_since(self.0.origin);
        Ms::secs(elapsed.as_secs_f64())
    }

    fn card(&self, id: &str, run: impl FnOnce(&Card)) {
        if let Some(card) = self.0.cards.borrow().get(id) {
            run(card);
        }
    }

    fn send(&self, input: Input<Toast>, cx: &mut App) {
        let effects = self.0.store.borrow_mut().on(input, self.now());
        self.perform(effects, cx);
    }

    fn perform(&self, effects: Vec<Effect>, cx: &mut App) {
        for effect in effects {
            match effect {
                Effect::Announce { id, priority } => self.announce(&id, priority, cx),
                Effect::Focus(Focus::Toast(id)) => self.later(cx, move |toasts, window, cx| {
                    toasts.focus(&id, window, cx);
                }),
                Effect::Focus(Focus::Return) => self.later(cx, Self::give_back),
                Effect::Removed(id) => {
                    self.0.cards.borrow_mut().remove(&id);
                }
                // Focus that a pointer put there is not the store's to move.
                Effect::Closed { id, .. } => self.later(cx, move |toasts, window, cx| {
                    let mut inside = false;
                    toasts.card(&id, |card| {
                        inside = card.focus.contains_focused(window, cx);
                    });
                    if inside && toasts.0.store.borrow().focused().is_none() {
                        toasts.give_back(window, cx);
                    }
                }),
                Effect::WakeAt(_) => {}
            }
        }
        if self.is_empty() {
            self.0.over.set(false);
            self.0.swipe.take();
            self.0.keys.take();
        }
        self.schedule(cx);
        if self.0.window.get().is_some() {
            self.later(cx, |_, window, _| window.refresh());
        } else {
            cx.refresh_windows();
        }
    }

    fn announce(&self, id: &str, priority: Priority, cx: &App) {
        let Some(words) = self.0.store.borrow().get(id).map(Toast::words) else {
            return;
        };
        let serial = self.0.announced.get() + 1;
        self.0.announced.set(serial);
        self.0
            .cards
            .borrow_mut()
            .entry(id.to_owned())
            .or_insert_with(|| Rc::new(Card::new(cx)))
            .say(serial, words, priority);
    }

    /// Run with the window once the current update is over.
    fn later(&self, cx: &mut App, run: impl FnOnce(&Self, &mut Window, &mut App) + 'static) {
        let Some(window) = self.0.window.get() else {
            return;
        };
        let toasts = self.clone();
        cx.defer(move |cx| {
            // The window may have closed.
            window
                .update(cx, |_, window, cx| run(&toasts, window, cx))
                .ok();
        });
    }

    fn schedule(&self, cx: &App) {
        let swipe = self.0.swipe.borrow();
        let due = self
            .0
            .store
            .borrow()
            .wake_at()
            .into_iter()
            .chain(swipe.as_ref().and_then(|(_, swipe)| swipe.wake_at()))
            .min();
        let mut timer = self.0.timer.borrow_mut();
        if timer.as_ref().map(|(at, _)| *at) == due {
            return;
        }
        *timer = due.map(|due| {
            // Never zero, so a rounded clock cannot make this spin.
            let delay = Duration::from(due.since(self.now())).max(Duration::from_millis(1));
            let state = Rc::downgrade(&self.0);
            let task = cx.spawn(async move |cx| {
                cx.background_executor().timer(delay).await;
                cx.update(|cx| {
                    if let Some(toasts) = state.upgrade().map(Self) {
                        let fired = toasts.0.timer.take();
                        toasts.wake(cx);
                        drop(fired);
                    }
                });
            });
            (due, task)
        });
    }
}
