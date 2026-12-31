//! One hint shared by any number of triggers in a view. Store a [`Tooltip`] in
//! the view and wrap each control with [`Tooltip::render`] on every render.

pub(crate) mod trigger;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    Anchor, AnyElement, App, BackgroundExecutor, Bounds, DispatchPhase, Div, Hitbox,
    HitboxBehavior, HitboxId, MouseDownEvent, MouseExitEvent, MouseMoveEvent, Pixels, Point, Role,
    SharedString, Stateful, Subscription, Task, Window, canvas, div, prelude::*, px,
};
use leno::{
    Ms, Reason, Side,
    pattern::tooltip::{Changed, Input, Places, Tooltip as Pattern},
};
use web_time::Instant;

use crate::fade::Fade;

struct State {
    id: SharedString,
    pattern: RefCell<Pattern<SharedString, ()>>,
    fade: Fade,
    clock: BackgroundExecutor,
    origin: Instant,
    timer: RefCell<Option<(Ms, Task<()>)>>,
    escape: RefCell<Option<Subscription>>,
    trigger: Cell<Bounds<Pixels>>,
    bubble: Cell<Bounds<Pixels>>,
    /// The open bubble's hitbox, and whether the pointer was last seen in it.
    hitbox: Cell<Option<HitboxId>>,
    inside: Cell<bool>,
}

/// A clonable handle to the hint of one window.
#[derive(Clone)]
pub struct Tooltip(Rc<State>);

/// The bubble and where it attaches. Set its accessible name on `body` with
/// `aria_label`.
#[must_use]
pub struct Surface {
    pub(crate) body: Stateful<Div>,
    pub(crate) edge: Anchor,
    pub(crate) gap: Pixels,
    pub(crate) enter: f32,
    pub(crate) exit: f32,
}

impl Surface {
    pub fn new(body: Stateful<Div>) -> Self {
        Self {
            body,
            edge: Anchor::TopCenter,
            gap: px(4.),
            enter: 0.,
            exit: 0.,
        }
    }

    /// The trigger edge to prefer. The bubble flips when it does not fit there.
    pub fn placement(mut self, edge: Anchor, gap: Pixels) -> Self {
        self.edge = edge;
        self.gap = gap;
        self
    }

    /// Fade durations in seconds. Reduced motion disables both transitions.
    pub fn motion(mut self, enter: f32, exit: f32) -> Self {
        self.enter = enter;
        self.exit = exit;
        self
    }
}

impl Tooltip {
    pub fn new(id: impl Into<SharedString>, cx: &App) -> Self {
        let clock = cx.background_executor().clone();
        Self(Rc::new(State {
            id: id.into(),
            pattern: RefCell::new(Pattern::new()),
            fade: Fade::default(),
            origin: clock.now(),
            clock,
            timer: RefCell::default(),
            escape: RefCell::default(),
            trigger: Cell::default(),
            bubble: Cell::default(),
            hitbox: Cell::default(),
            inside: Cell::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    pub fn is_open(&self) -> bool {
        self.0.pattern.borrow().is_open()
    }

    /// The key of the trigger whose hint is open.
    pub fn active(&self) -> Option<SharedString> {
        let pattern = self.0.pattern.borrow();
        pattern.active().filter(|_| pattern.is_open()).cloned()
    }

    pub fn shows(&self, key: &str) -> bool {
        self.is_open() && self.latest(key)
    }

    pub fn reason(&self) -> Reason {
        self.0.pattern.borrow().reason()
    }

    /// Hide the hint and cancel a pending open. It stays closed until the
    /// pointer or keyboard focus arrives again.
    pub fn close(&self, reason: Reason, window: &mut Window, cx: &mut App) {
        let changed = self.0.pattern.borrow_mut().close(reason, self.now());
        self.settle(changed, window, cx);
    }

    /// Whether `key` is open or was the last to close.
    fn latest(&self, key: &str) -> bool {
        self.0
            .pattern
            .borrow()
            .active()
            .is_some_and(|active| active == key)
    }

    fn now(&self) -> Ms {
        let elapsed = self.0.clock.now().saturating_duration_since(self.0.origin);
        Ms::secs(elapsed.as_secs_f64())
    }

    fn send(&self, input: Input<SharedString, ()>, window: &mut Window, cx: &mut App) {
        let places = if self.is_open() {
            self.places()
        } else {
            Places::default()
        };
        let changed = self.0.pattern.borrow_mut().on(input, self.now(), places);
        self.settle(changed, window, cx);
    }

    fn places(&self) -> Places {
        let (trigger, bubble) = (self.0.trigger.get(), self.0.bubble.get());
        Places {
            side: side(trigger, bubble),
            trigger: rect(trigger),
            popup: rect(bubble),
        }
    }

    fn settle(&self, changed: Option<Changed>, window: &mut Window, cx: &mut App) {
        if let Some(Changed { instant }) = changed {
            let open = self.is_open();
            if instant {
                self.0.fade.jump(open);
            } else {
                self.0.fade.start(cx);
            }
            self.0.inside.set(false);
            self.0.hitbox.set(None);
            self.0.bubble.take();
            self.0
                .escape
                .replace(open.then(|| self.catch_escape(window, cx)));
            window.refresh();
        }
        self.schedule(window, cx);
    }

    /// Escape closes the hint wherever focus is, before any enclosing dialog
    /// sees the key.
    fn catch_escape(&self, window: &Window, cx: &mut App) -> Subscription {
        let state = Rc::downgrade(&self.0);
        let target = window.window_handle().window_id();
        cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape"
                && !event.keystroke.modifiers.modified()
                && window.window_handle().window_id() == target
                && let Some(tooltip) = state.upgrade().map(Self)
                && tooltip.is_open()
            {
                tooltip.send(Input::Escape, window, cx);
                cx.stop_propagation();
            }
        })
    }

    fn schedule(&self, window: &Window, cx: &App) {
        let due = self.0.pattern.borrow().wake_at();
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
                    if let Some(tooltip) = state.upgrade().map(Self) {
                        let fired = tooltip.0.timer.take();
                        tooltip.send(Input::Wake, window, cx);
                        drop(fired);
                    }
                })
                .ok();
            });
            (due, task)
        });
    }

    /// The trigger for `key` left the tree. No event reports that, so its
    /// element state calls this when GPUI drops it.
    fn unmounted(&self, key: &SharedString) {
        let now = self.now();
        let mut pattern = self.0.pattern.borrow_mut();
        let hovered = pattern.hovered() == Some(key);
        let active = pattern.active() == Some(key);
        if hovered {
            pattern.on(Input::Leave(key.clone()), now, Places::default());
        }
        if hovered || active {
            pattern.close(Reason::None, now);
            self.0.fade.jump(false);
            self.0.timer.take();
            self.0.escape.take();
        }
    }

    /// Wrap a control and draw its hint above everything else in the window.
    /// `key` must be unique among this tooltip's triggers.
    ///
    /// A `Div` or `Stateful<Div>` keeps its size and position because its outer
    /// layout moves to the returned wrapper. Any other element fills the
    /// wrapper, so style the wrapper instead. A disabled control still shows
    /// its hint on hover. The surface builder runs only while the hint is
    /// visible.
    pub fn render(
        &self,
        key: impl Into<SharedString>,
        control: impl IntoElement,
        surface: impl FnOnce(&Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let key = key.into();
        let (wrapper, control) = trigger::hoist(control.into_any_element());
        let open = self.shows(&key);
        let bubble = if open || (self.latest(&key) && self.0.fade.visible()) {
            self.bubble(open, surface(window), window, cx)
        } else {
            None
        };
        wrapper.child(trigger::Trigger::new(self, key, control, bubble))
    }

    fn bubble(
        &self,
        open: bool,
        surface: Surface,
        window: &Window,
        cx: &App,
    ) -> Option<trigger::Bubble> {
        let duration = if open { surface.enter } else { surface.exit };
        let opacity = self.0.fade.step(open, duration, window, cx);
        (open || opacity > 0.).then(|| trigger::Bubble {
            body: surface
                .body
                .role(Role::Tooltip)
                .opacity(opacity)
                .when(open, |body| body.child(self.sensor())),
            edge: surface.edge,
            gap: surface.gap,
        })
    }

    /// Watches the pointer over the bubble without blocking what is below.
    fn sensor(&self) -> impl IntoElement {
        let tooltip = self.clone();
        let place = move |bounds, window: &mut Window, _: &mut App| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            tooltip.0.bubble.set(bounds);
            tooltip.0.hitbox.set(Some(hitbox.id));
            hitbox
        };
        let tooltip = self.clone();
        let listen = move |_, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            window.on_mouse_event({
                let (tooltip, hitbox) = (tooltip.clone(), hitbox.clone());
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let inside = hitbox.is_hovered(window);
                        tooltip.reach(inside, event.position, window, cx);
                    }
                }
            });
            window.on_mouse_event({
                let tooltip = tooltip.clone();
                move |event: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        tooltip.reach(false, event.position, window, cx);
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
                    tooltip.send(Input::Press, window, cx);
                }
            });
        };
        canvas(place, listen).absolute().inset_0()
    }

    fn reach(&self, inside: bool, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        if !self.is_open() || self.0.inside.replace(inside) == inside {
            return;
        }
        if inside {
            self.send(Input::EnterPopup, window, cx);
        } else {
            self.send(Input::Move(spot(at)), window, cx);
            self.send(Input::LeavePopup, window, cx);
        }
    }
}

/// Replace a control's accessible description with the hint's text. GPUI has no
/// described-by relation, so this only reaches a `Stateful<Div>` with a role,
/// which every Leno button is. Any other element is returned unchanged.
pub fn describe(control: impl IntoElement, text: impl Into<SharedString>) -> AnyElement {
    let mut control = control.into_any_element();
    if let Some(element) = control.downcast_mut::<Stateful<Div>>() {
        let bare = std::mem::replace(element, div().id("described"));
        *element = bare.aria_description(text);
    }
    control
}

pub(crate) fn spot(at: Point<Pixels>) -> leno::Point {
    [at.x.as_f32(), at.y.as_f32()]
}

pub(crate) fn rect(bounds: Bounds<Pixels>) -> leno::Rect {
    let [x, y] = spot(bounds.origin);
    [
        x,
        y,
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    ]
}

/// Which side of its trigger a bubble landed on.
pub(crate) fn side(trigger: Bounds<Pixels>, bubble: Bounds<Pixels>) -> Side {
    if bubble.bottom() <= trigger.top() {
        Side::Top
    } else if bubble.top() >= trigger.bottom() {
        Side::Bottom
    } else if bubble.right() <= trigger.left() {
        Side::Left
    } else {
        Side::Right
    }
}
