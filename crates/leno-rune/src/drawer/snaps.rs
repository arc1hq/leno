//! Drawers that rest at several sizes.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use leno::behavior::roving::{Arrow, Key as Nav};
pub use leno::behavior::snap_points::SnapPoint;
use leno::behavior::snap_points::{Landing, Room, SnapDrag, Step, Stops};
use leno::behavior::swipe;
use leno::{Ms, Reason, Side};
use rune::{
    Drag, El, GesturePhase, Key, KeyEvent, Live, Orientation, Phase, RecognizerOutput, ScrollPos,
    ScrollSpec, Transition, Tx,
};

use super::Drawer;
use super::take::{Body, Take};
use crate::overlay;

/// How long after it opened a drawer takes new measurements without moving.
const SETTLING: f64 = 0.1;

type Changed = Rc<dyn Fn(&mut dyn Any, SnapPoint, &mut Tx)>;

/// The sizes at which a drawer can rest. Pass them to [`Drawer::set_snaps`].
#[must_use]
#[derive(Clone)]
pub struct Snaps {
    points: Vec<SnapPoint>,
    start: Option<SnapPoint>,
    content: Option<f32>,
    gap: f32,
    clear: Option<SnapPoint>,
    changed: Option<Changed>,
}

impl fmt::Debug for Snaps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snaps")
            .field("points", &self.points)
            .finish_non_exhaustive()
    }
}

impl Snaps {
    /// The drawer opens at the first point. Use [`Self::start`] for another.
    pub fn new(points: impl Into<Vec<SnapPoint>>) -> Self {
        Self {
            points: points.into(),
            start: None,
            content: None,
            gap: 0.0,
            clear: None,
            changed: None,
        }
    }

    /// Where the drawer opens, unless [`Drawer::snap_to`] named another point.
    pub fn start(mut self, point: SnapPoint) -> Self {
        self.start = Some(point);
        self
    }

    /// The size of [`SnapPoint::Content`]. Without it, that is the sum of the
    /// parts bound with [`Drawer::snap_part`].
    pub fn content(mut self, size: f32) -> Self {
        self.content = Some(size);
        self
    }

    /// How much of the page to keep in view at the largest size. The drawer can
    /// always take half the window.
    pub fn gap(mut self, size: f32) -> Self {
        self.gap = size;
        self
    }

    /// Keep the page behind usable while the drawer rests at `point` or smaller.
    /// There is no backdrop then, Tab leaves the drawer, and a press on the page
    /// does not close it.
    pub fn modal_above(mut self, point: SnapPoint) -> Self {
        self.clear = Some(point);
        self
    }

    /// Hear when the drawer moves to another point. `S` is the state of the
    /// app. To refuse, call [`Drawer::snap_to`] with the point from before.
    pub fn on_change<S: 'static>(
        mut self,
        changed: impl Fn(&mut S, SnapPoint, &mut Tx) + 'static,
    ) -> Self {
        self.changed = Some(Rc::new(move |state, point, tx| {
            if let Some(state) = state.downcast_mut::<S>() {
                changed(state, point, tx);
            }
        }));
        self
    }

    fn first(&self) -> Option<SnapPoint> {
        self.start.or_else(|| self.points.first().copied())
    }

    fn start_in(&self, stops: &Stops) -> Option<usize> {
        self.first()
            .and_then(|point| stops.find(point))
            .or_else(|| (!stops.is_empty()).then_some(0))
    }
}

/// The size of a drawer with snap points.
#[derive(Clone, Debug)]
pub(super) struct Rest {
    /// From the last view, which can change between events.
    setup: RefCell<Option<Snaps>>,
    side: Cell<Side>,
    stops: RefCell<Stops>,
    point: Option<SnapPoint>,
    /// Where to open, when the app named a point while the drawer was closed.
    next: Option<SnapPoint>,
    available: f32,
    parts: Vec<(String, f32)>,
    size: Live<f32>,
    /// The size in the last layout, which follows a spring.
    shown: f32,
    drag: Option<SnapDrag>,
    opened: f64,
    body: Rc<Cell<Body>>,
}

impl Rest {
    pub fn new() -> Self {
        Self {
            setup: RefCell::default(),
            side: Cell::default(),
            stops: RefCell::default(),
            point: None,
            next: None,
            available: 0.0,
            parts: Vec::new(),
            size: Live::new(0.0),
            shown: 0.0,
            drag: None,
            opened: 0.0,
            body: Rc::default(),
        }
    }

    pub fn active(&self) -> bool {
        self.setup.borrow().is_some()
    }

    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(SnapDrag::taking)
    }

    /// The stop the drawer rests at or moves to.
    fn at(&self) -> Option<usize> {
        let stops = self.stops.borrow();
        match self.point {
            Some(point) => stops.find(point).or_else(|| stops.nearest(self.size.get())),
            None => self.setup.borrow().as_ref()?.start_in(&stops),
        }
    }

    fn extent(&self, at: usize) -> Option<f32> {
        self.stops.borrow().get(at).map(|stop| stop.extent)
    }

    fn clear(&self) -> Option<usize> {
        let point = self.setup.borrow().as_ref()?.clear?;
        self.stops.borrow().find(point)
    }

    /// Whether the page behind is usable now.
    pub fn is_clear(&self) -> bool {
        self.clear()
            .zip(self.at())
            .is_some_and(|(clear, at)| at <= clear)
    }

    fn measure(&self) {
        let setup = self.setup.borrow();
        let Some(setup) = setup.as_ref() else {
            return;
        };
        let (window, sum) = (
            self.available,
            self.parts.iter().map(|(_, size)| size).sum(),
        );
        let natural = if self.parts.is_empty() {
            f32::INFINITY
        } else {
            sum
        };
        let room = Room {
            available: window,
            content: setup.content.unwrap_or(natural),
            limit: (window - setup.gap).max(window / 2.0),
        };
        let stops = Stops::measure(&setup.points, room);
        self.stops.replace(if stops.is_empty() {
            Stops::measure(&[SnapPoint::Content], room)
        } else {
            stops
        });
    }

    fn shade(&self, extent: f32) -> f32 {
        self.stops.borrow().shade(extent, self.clear())
    }

    /// A size as a share of the window.
    fn percent(&self, at: usize) -> f32 {
        let size = self.extent(at).unwrap_or_default();
        (size / self.available.max(1.0) * 100.0).round()
    }
}

/// What a key does on the handle.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
fn step_for(event: &KeyEvent, side: Side) -> Option<Step> {
    let mods = event.mods;
    if mods.cmd || mods.ctrl || mods.logo || mods.alt || mods.shift {
        return None;
    }
    let key = match &event.key {
        Key::Enter => return Some(Step::Cycle),
        Key::Text(text) if text.as_str() == " " => return Some(Step::Cycle),
        Key::Up => Nav::Arrow(Arrow::Up),
        Key::Down => Nav::Arrow(Arrow::Down),
        Key::Left => Nav::Arrow(Arrow::Left),
        Key::Right => Nav::Arrow(Arrow::Right),
        Key::Home => Nav::Home,
        Key::End => Nav::End,
        _ => return None,
    };
    Step::from_key(key, side)
}

fn along(side: Side, w: f32, h: f32) -> f32 {
    match side {
        Side::Top | Side::Bottom => h,
        Side::Left | Side::Right => w,
    }
}

impl Drawer {
    /// Use these snap points in this view, or none. Call it before binding the
    /// parts of the drawer, also while it is closed.
    ///
    /// Bind the panel's height (at the top or bottom) or width (at the sides) to
    /// [`Self::size`], its parts with [`Self::snap_part`], the part that scrolls
    /// with [`Self::snap_scroll`] and a handle with [`Self::snap_handle`].
    pub fn set_snaps(&self, side: Side, snaps: Option<Snaps>) {
        self.rest.side.set(side);
        self.rest.setup.replace(snaps);
        self.rest.measure();
        if self.is_open() && self.rest.drag.is_none() {
            self.aim(false);
        }
    }

    /// Where an open drawer with snap points rests or moves to. `None` until it
    /// is measured.
    pub fn snap_point(&self) -> Option<SnapPoint> {
        if !self.is_open() {
            return None;
        }
        let stops = self.rest.stops.borrow();
        let setup = self.rest.setup.borrow();
        let chosen = self.rest.point.or_else(|| setup.as_ref()?.first());
        let kept = chosen.filter(|point| stops.find(*point).is_some());
        kept.or_else(|| stops.get(self.rest.at()?).map(|stop| stop.point))
    }

    /// Move a drawer to one of its snap points without calling
    /// [`Snaps::on_change`]. A closed drawer opens there the next time.
    pub fn snap_to(&mut self, to: SnapPoint, tx: &mut Tx) {
        if self.is_open() {
            self.rest.drag = None;
            self.rest_at(to, None, tx);
        } else {
            self.rest.next = Some(to);
        }
    }

    /// Whether the page behind an open drawer is usable. See
    /// [`Snaps::modal_above`].
    pub fn is_page_usable(&self) -> bool {
        self.is_open() && self.rest.is_clear()
    }

    /// The length of a drawer with snap points, away from its edge.
    pub fn size(&self) -> Live<f32> {
        self.rest.size.clone()
    }

    /// The key that [`Self::snap_handle`] gives the handle.
    pub fn handle_id(&self) -> String {
        format!("{}-handle", self.id())
    }

    pub(super) fn begin_rest(&mut self, tx: &mut Tx) {
        self.rest.point = self.rest.next.take();
        self.rest.drag = None;
        self.rest.opened = tx.clock();
        self.rest.body.take();
        if !self.rest.active() {
            return;
        }
        self.aim(true);
        // The close button can be out of view at a small size.
        if self.popup.focuses(&format!("{}-close", self.id())) {
            tx.focus_when_shown(self.handle_id(), tx.by_keys());
        }
    }

    /// Go to the current stop, at once or on the springs of the view.
    fn aim(&self, at_once: bool) {
        let Some(extent) = self.rest.at().and_then(|at| self.rest.extent(at)) else {
            return;
        };
        let shade = self.rest.shade(extent);
        if at_once {
            self.rest.size.snap(extent);
            self.offset.snap([0.0, 0.0]);
            self.shade.snap(shade);
        } else {
            self.rest.size.set(extent);
            self.offset.set([0.0, 0.0]);
            self.shade.set(shade);
        }
    }

    fn rest_at(&mut self, to: SnapPoint, thrown: Option<(f32, f32)>, tx: &mut Tx) -> bool {
        let was_clear = self.rest.is_clear();
        let before = self.snap_point();
        self.rest.point = Some(to);
        self.aim(false);
        if let Some((from, speed)) = thrown
            && let Some(extent) = self.rest.at().and_then(|at| self.rest.extent(at))
        {
            if from < self.rest.extent(0).unwrap_or_default() {
                let [x, y] = self.rest.side.get().toward();
                let speed = [-x * speed, -y * speed];
                self.offset.set_with_velocity([0.0, 0.0], speed);
            } else {
                self.rest.size.set_with_velocity(extent, speed);
            }
        }
        if was_clear && !self.rest.is_clear() && !tx.focus_within(self.id()) {
            tx.focus(self.handle_id(), false);
        }
        before != Some(to)
    }

    /// Returns the point to tell the app about.
    fn settle_at(
        &mut self,
        at: Option<usize>,
        thrown: Option<(f32, f32)>,
        tx: &mut Tx,
    ) -> Option<SnapPoint> {
        let stops = self.rest.stops.borrow();
        let to = at.and_then(|at| stops.get(at))?.point;
        drop(stops);
        if !self.is_open() {
            return None;
        }
        self.rest.drag = None;
        self.rest_at(to, thrown, tx).then_some(to)
    }

    fn resize(&mut self, step: Step, tx: &mut Tx) -> Option<SnapPoint> {
        let at = self.rest.at()?;
        let to = self.rest.stops.borrow().step(at, step);
        self.settle_at(to, None, tx)
    }

    /// Put a held drawer back. Returns false when nothing holds it.
    pub(super) fn cancel_hold(&mut self) -> bool {
        let held = self.rest.drag.take().is_some();
        if held {
            self.aim(false);
        }
        held
    }

    fn show(&self, extent: f32) {
        let least = self.rest.extent(0).unwrap_or_default();
        let hidden = (least - extent).max(0.0);
        let [x, y] = self.rest.side.get().toward();
        self.rest.size.snap(extent.max(least));
        self.offset.snap([x * hidden, y * hidden]);
        self.shade.snap(self.rest.shade(extent));
    }

    /// Follow one drag. `presses` makes a press without a drag go to the next
    /// size.
    fn haul(&mut self, input: swipe::Input, presses: bool, tx: &mut Tx) -> Option<SnapPoint> {
        if matches!(input, swipe::Input::Down { .. }) {
            let (side, stops) = (self.rest.side.get(), self.rest.stops.borrow().clone());
            let closable = self.popup.is_dismissible();
            self.rest.drag = Some(SnapDrag::new(side, stops, self.rest.shown).closable(closable));
        }
        let stops = self.rest.stops.borrow().clone();
        let Some(drag) = self.rest.drag.as_mut() else {
            tx.live_only();
            return None;
        };
        drag.set_stops(stops);
        let taking = drag.taking();
        let release = drag.on(input);
        let extent = drag.extent();
        let Some(release) = release else {
            if drag.taking() {
                self.show(extent);
            }
            tx.live_only();
            return None;
        };
        self.rest.drag = None;
        let thrown = taking.then_some((extent, release.speed));
        match release.landing {
            Landing::Stop(at) => self.settle_at(Some(at), thrown, tx),
            Landing::Refused => self.settle_at(Some(0), thrown, tx),
            Landing::Close => {
                self.close(Reason::Swipe, tx);
                None
            }
            Landing::Stay if presses && !taking && !matches!(input, swipe::Input::Cancel) => {
                self.resize(Step::Cycle, tx)
            }
            Landing::Stay => {
                self.aim(false);
                None
            }
        }
    }

    fn reporter<S: 'static>(&self) -> impl Fn(&mut S, Option<SnapPoint>, &mut Tx) + use<S> {
        let setup = self.rest.setup.borrow();
        let changed = setup.as_ref().and_then(|snaps| snaps.changed.clone());
        move |state, point, tx| {
            if let (Some(changed), Some(point)) = (&changed, point) {
                changed(state, point, tx);
            }
        }
    }

    pub(super) fn haul_by<S: 'static>(
        &self,
        element: El,
        presses: bool,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        let report = self.reporter::<S>();
        let handle = presses.then(|| self.handle_id());
        element.on_drag(move |s: &mut S, drag: &mut Drag, tx| {
            let now = Ms::secs(tx.clock());
            let input = match drag.phase {
                Phase::Down => swipe::Input::Down { now },
                Phase::Move => swipe::Input::Move {
                    dx: drag.dx,
                    dy: drag.dy,
                    now,
                },
                Phase::Up if drag.cancelled() => swipe::Input::Cancel,
                Phase::Up => swipe::Input::Up { now },
            };
            if let (Phase::Down, Some(handle)) = (drag.phase, &handle) {
                tx.focus(handle.clone(), false);
            }
            let point = bind(s).haul(input, presses, tx);
            report(s, point, tx);
        })
    }

    /// Bind the handle of a drawer with snap points. A drag moves the drawer, a
    /// press goes to the next size, and arrows, Home and End choose one. Label
    /// it with the drawer's name.
    pub fn snap_handle<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let side = self.rest.side.get();
        let element = self
            .haul_by(element, true, bind.clone())
            .key(self.handle_id())
            .role("slider")
            .touch_drags_at_once()
            .orientation(match side {
                Side::Top | Side::Bottom => Orientation::Vertical,
                Side::Left | Side::Right => Orientation::Horizontal,
            })
            .focusable(true);
        let element = match self.rest.at() {
            Some(at) => {
                let last = self.rest.stops.borrow().len().saturating_sub(1);
                let percent = |at| f64::from(self.rest.percent(at));
                element
                    .range_value(percent(at), percent(0), percent(last))
                    .a11y_value(format!("{}%", percent(at)))
            }
            None => element,
        };
        let (keyed, report) = (bind.clone(), self.reporter::<S>());
        let (stepped, tell) = (bind.clone(), self.reporter::<S>());
        let say = self.reporter::<S>();
        element
            .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
                let Some(step) = step_for(event, side) else {
                    // Rune would take the arrows across as steps too.
                    let arrows = [Key::Up, Key::Down, Key::Left, Key::Right];
                    return arrows.contains(&event.key);
                };
                if step != Step::Cycle || !tx.key_repeat() {
                    let point = keyed(s).resize(step, tx);
                    report(s, point, tx);
                }
                true
            })
            .on_step(move |s: &mut S, by, tx| {
                let step = if by > 0 { Step::Expand } else { Step::Collapse };
                let point = stepped(s).resize(step, tx);
                tell(s, point, tx);
            })
            .on_set_value(move |s: &mut S, percent, tx| {
                let drawer = bind(s);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a window is far smaller than f32 can count"
                )]
                let wanted = percent as f32 / 100.0 * drawer.rest.available;
                let at = drawer.rest.stops.borrow().nearest(wanted);
                let point = drawer.settle_at(at, None, tx);
                say(s, point, tx);
            })
    }

    /// Bind a part that keeps its natural length. [`SnapPoint::Content`] is the
    /// sum of them. Give each a key. For content that scrolls, this is what the
    /// scrolling element holds.
    pub fn snap_part<S: 'static>(
        &self,
        element: El,
        key: impl Into<String>,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        let (key, side) = (key.into(), self.rest.side.get());
        element
            .key(key.clone())
            .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                let drawer = bind(s);
                let length = along(side, w, h);
                let parts = &mut drawer.rest.parts;
                match parts.iter_mut().find(|(part, _)| *part == key) {
                    Some((_, known)) if (*known - length).abs() < 0.01 => {
                        tx.live_only();
                        return;
                    }
                    Some((_, known)) => *known = length,
                    None => parts.push((key.clone(), length)),
                }
                drawer.fit(false, tx);
            })
    }

    /// Use new measurements. A new window size applies at once.
    fn fit(&mut self, at_once: bool, tx: &Tx) {
        self.rest.measure();
        if self.is_open() && self.rest.drag.is_none() {
            self.aim(at_once || tx.clock() - self.rest.opened < SETTLING);
        }
    }

    /// Make the content of a drawer with snap points scroll. A finger there
    /// scrolls first, and moves the drawer once it cannot scroll on. A mouse
    /// wheel or trackpad only scrolls.
    pub fn snap_scroll(&self, element: El) -> El {
        let body = self.rest.body.clone();
        // A drag that cannot scroll shows as a pull past the end, also when
        // everything fits.
        let element = element.scroll(ScrollSpec::default()).always_bounce_y(true);
        let element = match self.rest.side.get() {
            Side::Top | Side::Bottom => element,
            Side::Left | Side::Right => element.scroll_x().always_bounce_x(true),
        };
        element.on_scroll_offset(move |at: ScrollPos| body.set(Body::from(at)))
    }

    /// Notes the size that the panel has in each layout. Returns the point to
    /// tell the app about when the one from before is gone.
    fn laid_out(&mut self, length: f32, tx: &mut Tx) -> Option<SnapPoint> {
        self.rest.shown = length;
        tx.live_only();
        let stops = self.rest.stops.borrow();
        let at = self.rest.at()?;
        let lost = self.rest.point.filter(|point| stops.find(*point).is_none());
        let to = stops.get(at)?.point;
        drop(stops);
        // While it opens, not every part is measured.
        let settled = tx.clock() - self.rest.opened >= SETTLING;
        if lost.is_some() || (settled && self.rest.point.is_none()) {
            self.rest.point = Some(to);
        }
        lost.and(Some(to)).filter(|_| self.is_open())
    }

    pub(super) fn sized_surface<S: 'static>(
        &self,
        element: El,
        transition: Transition,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let side = self.rest.side.get();
        let report = self.reporter::<S>();
        let (measured, moved, tell) = (bind.clone(), bind.clone(), self.reporter::<S>());
        let (body, layer) = (self.rest.body.clone(), bind.clone());
        let escaped = bind.clone();
        let panel = self
            .popup
            .sheet(
                element,
                !self.rest.is_clear(),
                move |s: &mut S, tx| {
                    let drawer = escaped(s);
                    if !drawer.cancel_hold() {
                        drawer.hand_over_focus(tx);
                        drawer.popup.escape(tx);
                    }
                },
                move |s: &mut S, tx| bind(s).close(Reason::OutsidePress, tx),
            )
            .instant_changes()
            .transition(transition)
            .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                let point = measured(s).laid_out(along(side, w, h), tx);
                report(s, point, tx);
            })
            .on_gesture_arena(
                move |arena| {
                    arena.add(Take::new(side, body.clone()));
                },
                move |s: &mut S, out, tx| {
                    let now = Ms::secs(tx.clock());
                    let RecognizerOutput::Pan {
                        phase,
                        total_dx: dx,
                        total_dy: dy,
                        cancelled,
                        ..
                    } = out.output
                    else {
                        return;
                    };
                    let input = match phase {
                        GesturePhase::Began => swipe::Input::Down { now },
                        GesturePhase::Moved => swipe::Input::Move { dx, dy, now },
                        GesturePhase::Ended if cancelled => swipe::Input::Cancel,
                        GesturePhase::Ended => swipe::Input::Up { now },
                    };
                    let point = moved(s).haul(input, false, tx);
                    tell(s, point, tx);
                },
            );
        let holder =
            self.popup
                .layer(Some(transition))
                .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                    let drawer = layer(s);
                    let available = along(side, w, h);
                    if (drawer.rest.available - available).abs() < 0.01 {
                        tx.live_only();
                        return;
                    }
                    drawer.rest.available = available;
                    drawer.fit(true, tx);
                });
        let edge = |at: Side| (side != at).then_some(0.0);
        let holder = match side {
            Side::Bottom => holder.justify_end().child(panel.w_full()),
            Side::Top => holder.child(panel.w_full()),
            Side::Left | Side::Right => holder.child(
                panel
                    .pin(edge(Side::Right), Some(0.0), edge(Side::Left), Some(0.0))
                    .unmirrored(),
            ),
        };
        overlay::moving(self.id(), holder, transition)
    }

    /// Leave focus on the page when it is usable and already has it.
    pub(super) fn hand_over_focus(&mut self, tx: &Tx) {
        let away = self.is_page_usable() && !tx.focus_within(self.id());
        self.popup.keep_focus(away);
    }
}
