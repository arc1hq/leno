//! Edge panels that rest at several sizes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AccessibleAction, AnyElement, App, AvailableSpace, Bounds, DispatchPhase, Div, Element,
    ElementId, FocusHandle, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, IsZero,
    KeyDownEvent, LayoutId, Pixels, Point, Role, ScrollEvent, ScrollHandle, ScrollSource, Size,
    Stateful, TouchPhase, Window, point, prelude::*, px, relative, size,
};
use leno::{
    Ms, Reason, Side,
    behavior::{
        popup_controller::{Close, Input, Source},
        roving::{Arrow, Key},
        snap_points::{Landing, Room, SnapDrag, SnapPoint, Step, Stops},
        swipe,
    },
};
use web_time::Instant;

use super::Popup;
use crate::{slider::number, spring::Spring};

/// How close to its stop a panel counts as settled, in pixels.
const NEAR: f32 = 0.2;

type Handler = Rc<dyn Fn(SnapPoint, &mut Window, &mut App)>;

/// The sizes at which a panel on an edge can rest. Pass them to
/// [`Surface::snaps`](super::Surface::snaps).
#[must_use]
#[derive(Clone)]
pub struct Snaps {
    points: Vec<SnapPoint>,
    start: Option<SnapPoint>,
    content: Option<f32>,
    gap: f32,
    clear: Option<SnapPoint>,
    changed: Option<Handler>,
}

impl Snaps {
    /// The panel opens at the first point. Use [`Self::start`] for another.
    pub fn new(points: impl Into<Vec<SnapPoint>>) -> Self {
        Self {
            points: points.into(),
            start: None,
            content: None,
            gap: 0.,
            clear: None,
            changed: None,
        }
    }

    /// Where the panel opens, unless [`Popup::snap_to`] named another point.
    pub fn start(mut self, point: SnapPoint) -> Self {
        self.start = Some(point);
        self
    }

    /// The size of [`SnapPoint::Content`]. Without it the panel is measured,
    /// which for a panel on the left or right means without line breaks.
    pub fn content(mut self, size: Pixels) -> Self {
        self.content = Some(size.as_f32());
        self
    }

    /// How much of the page to keep in view at the largest size. The panel can
    /// always take half the window.
    pub fn gap(mut self, size: Pixels) -> Self {
        self.gap = size.as_f32();
        self
    }

    /// Keep the page behind usable while the panel rests at `point` or smaller.
    /// There is no backdrop then, Tab leaves the panel, and a press on the page
    /// does not close it.
    pub fn modal_above(mut self, point: SnapPoint) -> Self {
        self.clear = Some(point);
        self
    }

    /// Hear when the panel moves to another point. To refuse, call
    /// [`Popup::snap_to`] with the point from before.
    pub fn on_change(
        mut self,
        changed: impl Fn(SnapPoint, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }

    fn start_in(&self, stops: &Stops) -> Option<usize> {
        let start = self.start.or_else(|| self.points.first().copied());
        start
            .and_then(|point| stops.find(point))
            .or_else(|| (!stops.is_empty()).then_some(0))
    }
}

struct Hold {
    at: Point<Pixels>,
    since: Instant,
    touch: bool,
    drag: SnapDrag,
}

/// What a finger that moves over the panel does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Pan {
    #[default]
    Away,
    /// It scrolls, and may still take the panel.
    Scrolls,
    /// It moves the panel, and went this far since it took hold.
    Moves(Point<Pixels>),
    /// It is gone. What is left of its speed must not scroll.
    Spent,
}

/// The size of a panel with snap points, in pixels.
pub(super) struct Rest {
    setup: RefCell<Option<Snaps>>,
    point: Cell<Option<SnapPoint>>,
    /// Where to open, when the app named a point while the panel was closed.
    next: Cell<Option<SnapPoint>>,
    stops: RefCell<Stops>,
    side: Cell<Side>,
    available: Cell<f32>,
    spring: Cell<Spring>,
    hold: RefCell<Option<Hold>>,
    pan: Cell<Pan>,
    /// The pointer moved the panel, so its release is not a click.
    dragged: Cell<bool>,
    handle: FocusHandle,
    scroll: ScrollHandle,
}

impl Rest {
    pub fn new(cx: &App) -> Self {
        Self {
            setup: RefCell::default(),
            point: Cell::default(),
            next: Cell::default(),
            stops: RefCell::default(),
            side: Cell::default(),
            available: Cell::default(),
            spring: Cell::new(Spring::new(0.)),
            hold: RefCell::default(),
            pan: Cell::default(),
            dragged: Cell::default(),
            handle: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn visible(&self) -> bool {
        self.spring.get().value() > 0.
    }

    pub fn active(&self) -> bool {
        self.setup.borrow().is_some()
    }

    /// Take the snap points of this frame.
    pub fn set(&self, side: Side, snaps: Option<Snaps>) {
        if snaps.is_none() && self.active() {
            self.let_go();
            self.spring.set(Spring::new(0.));
            self.stops.take();
        }
        self.side.set(side);
        self.setup.replace(snaps);
    }

    pub fn open(&self) {
        self.point.set(self.next.take());
    }

    /// Move out from now on, even while the page is away.
    pub fn close(&self, cx: &App) {
        self.let_go();
        let mut spring = self.spring.get();
        spring.aim(0., cx.background_executor().now());
        self.spring.set(spring);
    }

    pub fn is_held(&self) -> bool {
        self.hold.borrow().is_some()
    }

    fn pans(&self) -> bool {
        matches!(self.pan.get(), Pan::Moves(_) | Pan::Spent)
    }

    fn let_go(&self) {
        self.hold.take();
        if self.pan.get() != Pan::Away {
            self.pan.set(Pan::Spent);
        }
    }

    /// The stop the panel rests at or moves to.
    fn at(&self) -> Option<usize> {
        let stops = self.stops.borrow();
        let found = self.point.get().and_then(|point| stops.find(point));
        let setup = self.setup.borrow();
        found.or_else(|| setup.as_ref()?.start_in(&stops))
    }

    /// The largest stop that keeps the page usable.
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

    /// Measure the stops. Returns the snap point to go to when the one from
    /// before is gone.
    fn measure(&self, available: f32, content: f32) -> Option<SnapPoint> {
        let setup = self.setup.borrow();
        let setup = setup.as_ref()?;
        let limit = (available - setup.gap).max(available / 2.);
        let room = Room {
            available,
            content: setup.content.unwrap_or(content),
            limit,
        };
        let mut stops = Stops::measure(&setup.points, room);
        if stops.is_empty() {
            stops = Stops::measure(&[SnapPoint::Content], room);
        }
        if let Some(hold) = self.hold.borrow_mut().as_mut() {
            hold.drag.set_stops(stops.clone());
        }
        let lost = self
            .point
            .get()
            .filter(|point| stops.find(*point).is_none());
        let to = match (self.point.get(), lost) {
            (Some(_), None) => None,
            (Some(_), Some(_)) => stops.nearest(self.spring.get().value()),
            (None, _) => setup.start_in(&stops),
        };
        let to = to.and_then(|at| stops.get(at)).map(|stop| stop.point);
        if to.is_some() {
            self.point.set(to);
        }
        self.stops.replace(stops);
        lost.and(to)
    }

    fn size(&self, at: usize) -> f32 {
        self.stops.borrow().get(at).map_or(0., |stop| stop.extent)
    }

    /// A size as a share of the window.
    fn percent(&self, size: f32) -> f32 {
        (size / self.available.get().max(1.) * 100.).round()
    }

    /// The size to show in this frame.
    fn step(&self, open: bool, resized: bool, seconds: f32, window: &Window, cx: &App) -> f32 {
        let target = if open {
            self.at().map_or(0., |at| self.size(at))
        } else {
            0.
        };
        let mut spring = self.spring.get();
        if let Some(hold) = self.hold.borrow().as_ref() {
            spring = Spring::new(hold.drag.extent());
        } else {
            let still = resized && open && spring.value() > 0. && spring.is_at_rest();
            let seconds = if still || cx.reduce_motion() {
                0.
            } else {
                seconds
            };
            let now = cx.background_executor().now();
            if spring.step(target, seconds, NEAR, now) {
                window.request_animation_frame();
            }
        }
        if !open && spring.value() <= 0. {
            spring = Spring::new(0.);
            // One more frame takes the panel out.
            window.request_animation_frame();
        }
        self.spring.set(spring);
        spring.value().max(0.)
    }
}

/// What a key does on the handle.
fn step_for(event: &KeyDownEvent, side: Side) -> Option<Step> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    let key = match event.keystroke.key.as_str() {
        "up" => Key::Arrow(Arrow::Up),
        "down" => Key::Arrow(Arrow::Down),
        "left" => Key::Arrow(Arrow::Left),
        "right" => Key::Arrow(Arrow::Right),
        "home" => Key::Home,
        "end" => Key::End,
        _ => return None,
    };
    Step::from_key(key, side)
}

impl Popup {
    /// Where an open panel with snap points rests or moves to. `None` until the
    /// panel is measured.
    pub fn snap_point(&self) -> Option<SnapPoint> {
        self.is_open().then(|| self.0.rest.point.get()).flatten()
    }

    /// Move a panel to one of its snap points without calling
    /// [`Snaps::on_change`]. A closed panel opens there the next time.
    pub fn snap_to(&self, to: SnapPoint, window: &mut Window, cx: &mut App) {
        let rest = &self.0.rest;
        if !self.is_open() {
            rest.next.set(Some(to));
            return;
        }
        rest.let_go();
        self.rest_at(to, window, cx);
    }

    /// Whether the page behind an open panel is usable. See
    /// [`Snaps::modal_above`].
    pub fn is_page_usable(&self) -> bool {
        self.is_open() && self.0.rest.is_clear()
    }

    /// The focus of [`Self::snap_handle`], such as for
    /// [`Self::set_initial_focus`]. It is in view at every stop.
    pub fn handle_focus(&self) -> &FocusHandle {
        &self.0.rest.handle
    }

    /// Track this on the part of a panel with snap points that scrolls. A touch
    /// there scrolls first, and moves the panel once it cannot scroll on. A
    /// mouse wheel or trackpad only scrolls.
    pub fn snap_scroll(&self) -> &ScrollHandle {
        &self.0.rest.scroll
    }

    fn rest_at(&self, to: SnapPoint, window: &mut Window, cx: &mut App) -> bool {
        let rest = &self.0.rest;
        let was_clear = rest.is_clear();
        let moved = rest.point.replace(Some(to)) != Some(to);
        window.refresh();
        if was_clear && !rest.is_clear() && self.is_top(window, cx) && !self.has_focus(window, cx) {
            self.focus_initial(window, cx);
        }
        moved
    }

    pub(super) fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.0.scope.contains_focused(window, cx)
    }

    fn settle(&self, to: SnapPoint, window: &mut Window, cx: &mut App) {
        if self.rest_at(to, window, cx) {
            self.report(to, window, cx);
        }
    }

    fn report(&self, to: SnapPoint, window: &mut Window, cx: &mut App) {
        let setup = self.0.rest.setup.borrow();
        let changed = setup.as_ref().and_then(|snaps| snaps.changed.clone());
        drop(setup);
        if let Some(changed) = changed {
            changed(to, window, cx);
        }
    }

    fn go(&self, to: Option<usize>, window: &mut Window, cx: &mut App) {
        let stop = to.and_then(|at| self.0.rest.stops.borrow().get(at).map(|stop| stop.point));
        if let Some(point) = stop
            && self.is_open()
        {
            self.0.rest.let_go();
            self.settle(point, window, cx);
        }
    }

    fn resize(&self, step: Step, window: &mut Window, cx: &mut App) {
        let rest = &self.0.rest;
        let to = rest.at().and_then(|at| rest.stops.borrow().step(at, step));
        self.go(to, window, cx);
    }

    /// Bind the handle of a panel with snap points. A drag moves the panel, a
    /// press goes to the next size, and arrows, Home and End choose one. Give it
    /// an ID and the panel's name.
    pub fn snap_handle(&self, part: Stateful<Div>) -> Stateful<Div> {
        let rest = &self.0.rest;
        let part = self.drag_area(part).role(Role::Slider);
        if !self.is_open() {
            return part;
        }
        let side = rest.side.get();
        let part = part
            .track_focus(&rest.handle)
            .aria_orientation(match side {
                Side::Top | Side::Bottom => gpui::Orientation::Vertical,
                Side::Left | Side::Right => gpui::Orientation::Horizontal,
            })
            .when_some(rest.at(), |part, at| {
                let percent = |at| rest.percent(rest.size(at));
                let last = rest.stops.borrow().len().saturating_sub(1);
                part.aria_numeric_value(percent(at).into())
                    .aria_min_numeric_value(percent(0).into())
                    .aria_max_numeric_value(percent(last).into())
                    .aria_value(format!("{}%", percent(at)))
            });
        let nudge = |step| {
            let popup = self.clone();
            move |_: Option<&gpui::accesskit::ActionData>, window: &mut Window, cx: &mut App| {
                popup.resize(step, window, cx);
            }
        };
        let popup = self.clone();
        let part = part
            .on_a11y_action(AccessibleAction::Increment, nudge(Step::Expand))
            .on_a11y_action(AccessibleAction::Decrement, nudge(Step::Collapse))
            .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                let rest = &popup.0.rest;
                if let Some(percent) = data.and_then(number) {
                    let wanted = percent / 100. * rest.available.get();
                    let at = rest.stops.borrow().nearest(wanted);
                    popup.go(at, window, cx);
                }
            });
        let popup = self.clone();
        let part = part.on_key_down(move |event, window, cx| {
            if let Some(step) = step_for(event, side) {
                popup.resize(step, window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        let popup = self.clone();
        part.on_click(move |event, window, cx| {
            let dragged = popup.0.rest.dragged.take();
            if event.is_keyboard() || !dragged {
                popup.resize(Step::Cycle, window, cx);
            }
        })
    }

    /// Take hold of a panel with snap points.
    pub(super) fn hold(&self, at: Point<Pixels>, touch: bool, cx: &App) {
        let rest = &self.0.rest;
        let closable = self.0.controller.borrow().is_dismissible();
        let shown = rest.spring.get().value();
        let mut drag =
            SnapDrag::new(rest.side.get(), rest.stops.borrow().clone(), shown).closable(closable);
        drag.on(swipe::Input::Down { now: Ms::ZERO });
        rest.dragged.set(false);
        rest.hold.replace(Some(Hold {
            at,
            since: cx.background_executor().now(),
            touch,
            drag,
        }));
    }

    /// Put the panel back. Returns false when nothing holds it.
    pub(super) fn cancel_hold(&self, window: &mut Window) -> bool {
        let rest = &self.0.rest;
        let held = rest.hold.borrow().is_some();
        if held {
            rest.let_go();
            window.refresh();
        }
        held
    }

    /// Follow the pointer, or let go without `at`. Returns false when nothing
    /// holds the panel.
    pub(super) fn haul(
        &self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let rest = &self.0.rest;
        let now = cx.background_executor().now();
        let mut hold = rest.hold.borrow_mut();
        let Some(grip) = hold.as_mut() else {
            return false;
        };
        let now = Ms::secs(now.saturating_duration_since(grip.since).as_secs_f64());
        let taking = grip.drag.taking();
        let release = grip.drag.on(match at {
            Some(at) => {
                let by = at - grip.at;
                let (dx, dy) = (by.x.as_f32(), by.y.as_f32());
                swipe::Input::Move { dx, dy, now }
            }
            None => swipe::Input::Up { now },
        });
        let (shown, touch) = (grip.drag.extent(), grip.touch);
        if let Some(release) = release {
            hold.take();
            drop(hold);
            rest.dragged.set(taking && !touch);
            if taking {
                // Nothing may have drawn the last move.
                rest.spring.set(Spring::moving(shown, release.speed));
            }
            match release.landing {
                Landing::Stop(at) => self.go(Some(at), window, cx),
                Landing::Refused => self.go(Some(0), window, cx),
                Landing::Close => {
                    let source = if touch { Source::Touch } else { Source::Mouse };
                    self.send(Input::Close(Close::new(Reason::Swipe, source)), window, cx);
                }
                Landing::Stay => {}
            }
        }
        window.refresh();
        true
    }

    /// Whether a finger's move goes to the panel, because nothing below it can
    /// scroll that way.
    fn takes(&self, event: &ScrollEvent, by: Point<Pixels>) -> bool {
        let rest = &self.0.rest;
        let scroll = &rest.scroll;
        let over = scroll.bounds().contains(&event.position);
        let (offset, most) = if over {
            (scroll.offset(), scroll.max_offset())
        } else {
            (Point::default(), Point::default())
        };
        let (along, across, offset, most) = match rest.side.get() {
            Side::Top | Side::Bottom => (by.y, by.x, offset.y, most.y),
            Side::Left | Side::Right => (by.x, by.y, offset.x, most.x),
        };
        if along.abs() <= across.abs() {
            return false;
        }
        let none = px(0.5);
        let outward = match rest.side.get() {
            Side::Bottom | Side::Right => along > px(0.) && offset >= -none,
            Side::Top | Side::Left => along < px(0.) && offset <= none - most,
        };
        most <= none || outward
    }

    fn pan(&self, event: &ScrollEvent, window: &mut Window, cx: &mut App) {
        let rest = &self.0.rest;
        let by = event.delta.pixel_delta(window.line_height());
        let mut pan = rest.pan.get();
        if event.touch_phase == TouchPhase::Started {
            pan = Pan::Scrolls;
        }
        if pan == Pan::Scrolls && self.takes(event, by) {
            self.hold(Point::default(), true, cx);
            pan = Pan::Moves(Point::default());
        }
        let ends = matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let mut next = pan;
        match pan {
            Pan::Moves(sum) => {
                let sum = sum + by;
                next = Pan::Moves(sum);
                rest.pan.set(next);
                if !by.x.is_zero() || !by.y.is_zero() {
                    self.haul(Some(sum), window, cx);
                }
                if event.touch_phase == TouchPhase::Cancelled {
                    self.cancel_hold(window);
                } else if ends {
                    self.haul(None, window, cx);
                }
                if ends {
                    next = Pan::Spent;
                }
            }
            Pan::Scrolls if ends => next = Pan::Away,
            Pan::Scrolls | Pan::Away | Pan::Spent => {}
        }
        rest.pan.set(next);
        if matches!(pan, Pan::Moves(_) | Pan::Spent) {
            cx.stop_propagation();
        }
    }
}

/// Lays its panel out at the size it shows, above the backdrop.
pub(super) struct Sheet {
    pub popup: Popup,
    pub panel: AnyElement,
    pub backdrop: Option<Div>,
    pub drawn: Option<AnyElement>,
    pub open: bool,
    pub seconds: f32,
}

impl Sheet {
    fn measure(&mut self, layer: Size<Pixels>, window: &mut Window, cx: &mut App) -> Pixels {
        let rest = &self.popup.0.rest;
        let upright = matches!(rest.side.get(), Side::Left | Side::Right);
        let known = rest
            .setup
            .borrow()
            .as_ref()
            .and_then(|snaps| snaps.content)
            .map(px);
        known.unwrap_or_else(|| {
            let free = if upright {
                size(
                    AvailableSpace::MaxContent,
                    AvailableSpace::Definite(layer.height),
                )
            } else {
                size(
                    AvailableSpace::Definite(layer.width),
                    AvailableSpace::MaxContent,
                )
            };
            let natural = self.panel.layout_as_root(free, window, cx);
            if upright {
                natural.width
            } else {
                natural.height
            }
        })
    }
}

impl Element for Sheet {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = gpui::Style {
            size: size(relative(1.).into(), relative(1.).into()),
            ..gpui::Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let content = self.measure(bounds.size, window, cx).as_f32();
        let popup = self.popup.clone();
        let rest = &popup.0.rest;
        let side = rest.side.get();
        let available = match side {
            Side::Top | Side::Bottom => bounds.size.height,
            Side::Left | Side::Right => bounds.size.width,
        }
        .as_f32();
        let before = rest.stops.borrow().clone();
        let resized = rest.available.replace(available).to_bits() != available.to_bits();
        if let Some(point) = rest.measure(available, content)
            && self.open
        {
            let popup = popup.clone();
            window.defer(cx, move |window, cx| popup.report(point, window, cx));
        }
        if *rest.stops.borrow() != before {
            // The handle says the size, and it was built before this measurement.
            window.request_animation_frame();
        }
        let shown = rest.step(self.open, resized, self.seconds, window, cx);
        // Below the smallest stop the panel keeps its size and leaves.
        let length = shown.max(rest.size(0));
        let (shown_px, length_px) = (px(shown), px(length));
        let Bounds { origin, size: full } = bounds;
        let (at, room) = match side {
            Side::Top => (
                point(px(0.), shown_px - length_px),
                size(full.width, length_px),
            ),
            Side::Bottom => (
                point(px(0.), full.height - shown_px),
                size(full.width, length_px),
            ),
            Side::Left => (
                point(shown_px - length_px, px(0.)),
                size(length_px, full.height),
            ),
            Side::Right => (
                point(full.width - shown_px, px(0.)),
                size(length_px, full.height),
            ),
        };
        if let Some(backdrop) = self.backdrop.take() {
            let shade = rest.stops.borrow().shade(shown, rest.clear());
            let mut backdrop = if self.open && rest.is_clear() {
                backdrop.size_full().opacity(shade).into_any_element()
            } else {
                let backdrop = popup.backdrop(backdrop);
                backdrop.opacity(shade).into_any_element()
            };
            backdrop.prepaint_as_root(origin, full.map(AvailableSpace::Definite), window, cx);
            self.drawn = Some(backdrop);
        }
        self.panel
            .layout_as_root(room.map(AvailableSpace::Definite), window, cx);
        self.panel.prepaint_at(origin + at, window, cx);
        if self.open {
            // Above the panel, which hides what is below it from the pointer.
            let area = Bounds::new(origin + at, room);
            let hitbox = window.insert_hitbox(area, HitboxBehavior::Normal);
            return Some(hitbox);
        }
        None
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        area: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(area) = area.take() {
            let popup = self.popup.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && event.source == ScrollSource::Touch
                    && (area.should_handle_scroll(window) || popup.0.rest.pans())
                {
                    popup.pan(event, window, cx);
                }
            });
        }
        if let Some(backdrop) = self.drawn.as_mut() {
            backdrop.paint(window, cx);
        }
        self.popup.follow(window);
        self.panel.paint(window, cx);
    }
}
