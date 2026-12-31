//! A card of details beside a link. One [`HoverCard`] serves any number of
//! triggers in a view. Wrap each with [`HoverCard::render`] on every render.

mod trigger;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, BackgroundExecutor, Bounds, Div, FocusHandle, Pixels, Point, SharedString, Size,
    Subscription, Task, Window, prelude::*,
};
use leno::{
    Ms, Reason,
    pattern::card::{Card, Input, Place},
};
use web_time::Instant;

pub use crate::tooltip::Surface;
use crate::{
    cover::{Cover, cover, is_covered, is_newest},
    fade::Fade,
    held::{forget, repeats},
    tooltip::{rect, side, spot, trigger::hoist},
};

struct State {
    id: SharedString,
    card: RefCell<Card<SharedString, ()>>,
    /// The last trigger, while its card fades out.
    last: RefCell<Option<SharedString>>,
    fade: Fade,
    clock: BackgroundExecutor,
    origin: Instant,
    timer: RefCell<Option<(Ms, Task<()>)>>,
    escape: RefCell<Option<Subscription>>,
    cover: RefCell<Option<Cover>>,
    /// Holds focus inside the card.
    scope: FocusHandle,
    /// What had focus in the trigger before focus moved into the card.
    from: RefCell<Option<FocusHandle>>,
    /// Where every trigger is, so that the card fits on its first frame.
    triggers: RefCell<HashMap<SharedString, Bounds<Pixels>>>,
    bounds: Cell<Bounds<Pixels>>,
    pointed: Cell<bool>,
    inside: Cell<bool>,
}

/// A clonable handle to the card of one window.
#[derive(Clone)]
pub struct HoverCard(Rc<State>);

impl HoverCard {
    pub fn new(id: impl Into<SharedString>, cx: &App) -> Self {
        let clock = cx.background_executor().clone();
        Self(Rc::new(State {
            id: id.into(),
            card: RefCell::new(Card::new()),
            last: RefCell::default(),
            fade: Fade::default(),
            origin: clock.now(),
            clock,
            timer: RefCell::default(),
            escape: RefCell::default(),
            cover: RefCell::default(),
            scope: cx.focus_handle(),
            from: RefCell::default(),
            triggers: RefCell::default(),
            bounds: Cell::default(),
            pointed: Cell::default(),
            inside: Cell::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    pub fn is_open(&self) -> bool {
        self.0.card.borrow().is_open()
    }

    /// The key of the trigger whose card is open.
    pub fn active(&self) -> Option<SharedString> {
        self.0.card.borrow().active().cloned()
    }

    pub fn shows(&self, key: &str) -> bool {
        self.active().is_some_and(|active| active == key)
    }

    pub fn reason(&self) -> Reason {
        self.0.card.borrow().reason()
    }

    /// Show the card of a trigger at once.
    pub fn open(&self, key: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        let was = self.active();
        self.0
            .card
            .borrow_mut()
            .show(key.into(), (), Reason::Imperative);
        self.settle(was.as_ref(), window, cx);
    }

    /// Hide the card and cancel a pending open. It stays closed until the
    /// pointer or keyboard focus arrives again.
    pub fn close(&self, reason: Reason, window: &mut Window, cx: &mut App) {
        let was = self.active();
        self.0.card.borrow_mut().dismiss(reason);
        self.settle(was.as_ref(), window, cx);
    }

    /// The most a card can take without covering its trigger.
    pub fn available_size(&self, edge: gpui::Anchor, gap: Pixels, window: &Window) -> Size<Pixels> {
        crate::panels::room(self.trigger(), edge, gap, window.viewport_size())
    }

    fn trigger(&self) -> Bounds<Pixels> {
        let triggers = self.0.triggers.borrow();
        let key = self.active().or_else(|| self.0.last.borrow().clone());
        let bounds = key.and_then(|key| triggers.get(&key).copied());
        bounds.unwrap_or_default()
    }

    fn now(&self) -> Ms {
        let elapsed = self.0.clock.now().saturating_duration_since(self.0.origin);
        Ms::secs(elapsed.as_secs_f64())
    }

    fn send(&self, input: Input<SharedString>, window: &mut Window, cx: &mut App) {
        let was = self.active();
        let (trigger, popup) = (self.trigger(), self.0.bounds.get());
        let place = if was.is_some() {
            Place {
                side: side(trigger, popup),
                trigger: rect(trigger),
                popup: rect(popup),
            }
        } else {
            Place::default()
        };
        self.0.card.borrow_mut().on(input, self.now(), place);
        self.settle(was.as_ref(), window, cx);
    }

    fn settle(&self, was: Option<&SharedString>, window: &mut Window, cx: &mut App) {
        let active = self.active();
        if active.as_ref() != was {
            let state = &self.0;
            if was.is_some() && active.is_none() {
                self.leave_card(window, cx);
            }
            if was.is_none() || active.is_none() {
                state.fade.start(cx);
            }
            state.last.replace(active.clone().or_else(|| was.cloned()));
            state.inside.set(false);
            state.pointed.set(false);
            state.bounds.take();
            state.escape.replace(None);
            state.cover.replace(None);
            if active.is_some() {
                forget(cx);
                state.escape.replace(Some(self.catch_escape(window, cx)));
                let card = Rc::downgrade(&self.0);
                let contains = move |at: Point<Pixels>| {
                    card.upgrade()
                        .is_some_and(|card| card.bounds.get().contains(&at))
                };
                state.cover.replace(Some(cover(contains, window, cx)));
            }
            window.refresh();
        }
        self.schedule(window, cx);
    }

    /// Return focus from the card to its trigger.
    fn leave_card(&self, window: &mut Window, cx: &mut App) {
        let from = self.0.from.take();
        if self.0.scope.contains_focused(window, cx) {
            match from {
                Some(from) => from.focus(window, cx),
                None => window.blur(cx),
            }
        }
    }

    /// Escape closes the card wherever focus is, before any enclosing dialog
    /// sees the key.
    fn catch_escape(&self, window: &Window, cx: &mut App) -> Subscription {
        let state = Rc::downgrade(&self.0);
        let target = window.window_handle().window_id();
        cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape"
                && !event.keystroke.modifiers.modified()
                && window.window_handle().window_id() == target
                && let Some(card) = state.upgrade().map(Self)
                && card.is_open()
            {
                // A list opened from the card closes first.
                let cover = card.0.cover.borrow().clone();
                if cover.is_none_or(|cover| is_newest(&cover, window, cx)) {
                    if !repeats(&event.keystroke, cx) {
                        card.close(Reason::EscapeKey, window, cx);
                    }
                    cx.stop_propagation();
                }
            }
        })
    }

    fn schedule(&self, window: &Window, cx: &App) {
        let due = self.0.card.borrow().wake_at();
        let mut timer = self.0.timer.borrow_mut();
        if timer.as_ref().map(|(at, _)| *at) == due {
            return;
        }
        *timer = due.map(|due| {
            // Never zero, so a rounded clock cannot make this spin.
            let delay = Duration::from(due.since(self.now())).max(Duration::from_millis(1));
            let state = Rc::downgrade(&self.0);
            let task = window.spawn(cx, async move |cx| {
                cx.background_executor().timer(delay).await;
                cx.update(|window, cx| {
                    if let Some(card) = state.upgrade().map(Self) {
                        let fired = card.0.timer.take();
                        card.send(Input::Wake, window, cx);
                        drop(fired);
                    }
                })
                .ok();
            });
            (due, task)
        });
    }

    /// The pointer or focus entered or left the card.
    fn reach(&self, at: Option<Point<Pixels>>, window: &mut Window, cx: &mut App) {
        let inside = self.0.pointed.get() || self.0.scope.contains_focused(window, cx);
        if !self.is_open() || self.0.inside.replace(inside) == inside {
            return;
        }
        if inside {
            self.send(Input::EnterCard, window, cx);
        } else {
            if let Some(at) = at {
                self.send(Input::Move(spot(at)), window, cx);
            }
            self.send(Input::LeaveCard, window, cx);
        }
    }

    fn point(&self, inside: bool, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        // A menu opened from the card belongs to it.
        let inside = inside || (self.0.pointed.get() && is_covered(at, window, cx));
        self.0.pointed.set(inside);
        self.reach(Some(at), window, cx);
    }

    /// The trigger for `key` left the tree. No event reports that, so its
    /// element state calls this when GPUI drops it.
    fn unmounted(&self, key: &SharedString) {
        self.0.triggers.borrow_mut().remove(key);
        let mut card = self.0.card.borrow_mut();
        let hovered = card.hovered() == Some(key);
        let active = card.active() == Some(key);
        card.on(Input::Blur(key.clone()), self.now(), Place::default());
        if hovered {
            card.on(Input::Leave(key.clone()), self.now(), Place::default());
        }
        if hovered || active {
            card.close(Reason::None);
            self.0.fade.jump(false);
            self.0.timer.take();
            self.0.escape.take();
            self.0.cover.take();
        }
    }

    /// Wrap a trigger as [`Self::render`] does, without a card.
    pub fn bare(trigger: impl IntoElement) -> Div {
        let (wrapper, control) = hoist(trigger.into_any_element());
        wrapper.child(control)
    }

    /// Wrap a trigger and draw its card beside it. `key` must be unique among
    /// this card's triggers. A `Div` or `Stateful<Div>` keeps its size and
    /// position because its outer layout moves to the returned wrapper.
    pub fn render(
        &self,
        key: impl Into<SharedString>,
        trigger: impl IntoElement,
        surface: impl FnOnce(&Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let key = key.into();
        let (wrapper, control) = hoist(trigger.into_any_element());
        let open = self.shows(&key);
        let latest = self.0.last.borrow().as_ref() == Some(&key);
        let card = if open || (latest && !self.is_open() && self.0.fade.visible()) {
            let surface = surface(window);
            let duration = if open { surface.enter } else { surface.exit };
            let opacity = self.0.fade.step(open, duration, window, cx);
            (open || opacity > 0.).then_some((surface, opacity))
        } else {
            None
        };
        wrapper.child(trigger::Trigger::new(self, key, control, card))
    }
}
