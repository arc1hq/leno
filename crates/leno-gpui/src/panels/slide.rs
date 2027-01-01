//! Panels that slide in from an edge of the window and follow a drag back out.

use std::cell::{Cell, RefCell};

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Div, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Stateful, TouchDragEvent, TouchPhase, Window, canvas, point, prelude::*, px,
};
use leno::{
    Ms, Reason, Side,
    behavior::{
        popup_controller::{Close, Input, Source},
        swipe::{self, Release, Swipe},
    },
};
use web_time::Instant;

use super::Popup;
use crate::spring::Spring;

/// The share of its extent a panel still has to move when it counts as settled.
const NEAR: f32 = 0.001;

struct Grab {
    at: Point<Pixels>,
    since: Instant,
    touch: bool,
    /// The share that showed when the drag began.
    shown: f32,
    swipe: Swipe,
}

/// How much of the panel shows, from 0 to 1.
pub(super) struct Slide {
    spring: Cell<Spring>,
    side: Cell<Side>,
    extent: Cell<f32>,
    grab: RefCell<Option<Grab>>,
}

impl Default for Slide {
    fn default() -> Self {
        Self {
            spring: Cell::new(Spring::new(0.)),
            side: Cell::default(),
            extent: Cell::default(),
            grab: RefCell::default(),
        }
    }
}

impl Slide {
    pub fn visible(&self) -> bool {
        self.spring.get().value() > 0.
    }

    pub fn reset(&self) {
        self.let_go();
        self.spring.set(Spring::new(0.));
    }

    pub fn let_go(&self) {
        self.grab.take();
    }

    /// Move out from now on, even while the page is away.
    pub fn close(&self, cx: &App) {
        self.let_go();
        let mut spring = self.spring.get();
        spring.aim(0., cx.background_executor().now());
        self.spring.set(spring);
    }

    /// The share to show in this frame.
    pub fn step(&self, open: bool, side: Side, seconds: f32, window: &Window, cx: &App) -> f32 {
        self.side.set(side);
        let mut spring = self.spring.get();
        if let Some(grab) = self.grab.borrow().as_ref() {
            let offset = grab.swipe.offset();
            let out = match side {
                Side::Top => -offset[1],
                Side::Bottom => offset[1],
                Side::Left => -offset[0],
                Side::Right => offset[0],
            };
            spring = Spring::new(grab.shown - out / self.extent.get().max(1.));
        } else {
            let seconds = if cx.reduce_motion() { 0. } else { seconds };
            let now = cx.background_executor().now();
            if spring.step(f32::from(open), seconds, NEAR, now) {
                window.request_animation_frame();
            }
        }
        // A fast flick carries the panel past the edge, where it is gone.
        if !open && spring.value() <= 0. {
            spring = Spring::new(0.);
        }
        self.spring.set(spring);
        spring.value()
    }
}

impl Popup {
    fn is_dragging(&self) -> bool {
        self.0.slide.grab.borrow().is_some() || self.0.rest.is_held()
    }

    /// Let a drag on this part of an edge panel move the panel, and close it
    /// past half way or on a flick. With [`Snaps`](super::Snaps) it also rests
    /// at their sizes. The keyboard has Escape and the panel's own
    /// actions.
    pub fn drag_area(&self, part: Stateful<Div>) -> Stateful<Div> {
        let popup = self.clone();
        let touch = self.clone();
        let sensor = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox: Hitbox, window, _| {
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.phase == TouchPhase::Started
                        && hitbox.should_handle_scroll(window)
                        && touch.grab(event.start_position, true, cx)
                    {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                });
            },
        );
        part.relative()
            .child(sensor.absolute().inset_0())
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                popup.grab(event.position, false, cx);
            })
    }

    fn grab(&self, at: Point<Pixels>, touch: bool, cx: &App) -> bool {
        if !self.is_open() {
            return false;
        }
        if self.0.rest.active() {
            self.hold(at, touch, cx);
            return true;
        }
        let slide = &self.0.slide;
        let mut swipe = Swipe::new(&[slide.side.get().into()]).extent(slide.extent.get());
        swipe.on(swipe::Input::Down { now: Ms::ZERO });
        slide.grab.replace(Some(Grab {
            at,
            since: cx.background_executor().now(),
            touch,
            shown: slide.spring.get().value(),
            swipe,
        }));
        true
    }

    fn drag(&self, at: Option<Point<Pixels>>, window: &mut Window, cx: &mut App) {
        if self.haul(at, window, cx) {
            return;
        }
        let slide = &self.0.slide;
        let now = cx.background_executor().now();
        let Some((release, touch)) = slide.grab.borrow_mut().as_mut().map(|grab| {
            let now = Ms::secs(now.saturating_duration_since(grab.since).as_secs_f64());
            let input = match at {
                Some(at) => {
                    let by = at - grab.at;
                    swipe::Input::Move {
                        dx: by.x.as_f32(),
                        dy: by.y.as_f32(),
                        now,
                    }
                }
                None => swipe::Input::Up { now },
            };
            (grab.swipe.on(input), grab.touch)
        }) else {
            return;
        };
        window.refresh();
        let Some(release) = release else {
            return;
        };
        slide.let_go();
        if let Release::Dismissed(_, throw) = release {
            let speed = -throw.speed / slide.extent.get().max(1.);
            let from = slide.spring.get().value();
            slide.spring.set(Spring::moving(from, speed));
            let source = if touch { Source::Touch } else { Source::Mouse };
            self.send(Input::Close(Close::new(Reason::Swipe, source)), window, cx);
        }
    }

    /// Follow a drag anywhere, including outside the window.
    pub(super) fn follow(&self, window: &mut Window) {
        let popup = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && popup.is_dragging() {
                popup.drag(event.dragging().then_some(event.position), window, cx);
            }
        });
        let popup = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                popup.drag(None, window, cx);
            }
        });
        let popup = self.clone();
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => popup.drag(Some(event.position), window, cx),
                TouchPhase::Ended => popup.drag(None, window, cx),
                TouchPhase::Cancelled => {
                    popup.cancel_hold(window);
                    popup.0.slide.let_go();
                    window.refresh();
                }
            }
        });
    }
}

/// Moves its panel along the edge's axis without changing its layout.
pub(super) struct Slider {
    pub popup: Popup,
    pub panel: AnyElement,
    pub side: Side,
    pub shown: f32,
}

impl Element for Slider {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.panel.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let hidden = 1. - self.shown;
        let (extent, by) = match self.side {
            Side::Top => (
                bounds.size.height,
                point(px(0.), -bounds.size.height * hidden),
            ),
            Side::Bottom => (
                bounds.size.height,
                point(px(0.), bounds.size.height * hidden),
            ),
            Side::Left => (
                bounds.size.width,
                point(-bounds.size.width * hidden, px(0.)),
            ),
            Side::Right => (bounds.size.width, point(bounds.size.width * hidden, px(0.))),
        };
        self.popup.0.slide.extent.set(extent.as_f32());
        window.with_element_offset(by, |window| self.panel.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.popup.follow(window);
        self.panel.paint(window, cx);
    }
}
