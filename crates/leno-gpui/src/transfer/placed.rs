use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, LongPressEvent, MouseButton,
    MouseDownEvent, Pixels, SharedString, TouchPhase, Window, point, px,
};
use web_time::Instant;

use super::{Board, Parts};
use crate::{scroll_area::Orientation, spring::Spring};

/// How close to its place a card comes to rest, in pixels.
const NEAR: f32 = 0.5;

/// Where a card belongs, and its way there.
#[derive(Clone, Debug)]
pub(super) struct Place {
    pub bounds: Bounds<Pixels>,
    column: SharedString,
    row: usize,
    /// The top within the column, however far that is scrolled.
    top: Spring,
    moving: bool,
}

impl Place {
    /// How far the card still is from its place.
    fn follow(
        &mut self,
        column: &SharedString,
        row: usize,
        top: f32,
        slide: f32,
        now: Instant,
    ) -> f32 {
        let same = self.column == *column;
        // Other changes, such as a narrower window, move cards at once.
        let slides = same && (self.moving || self.row != row);
        self.column.clone_from(column);
        self.row = row;
        self.moving = self
            .top
            .step(top, if slides { slide } else { 0. }, NEAR, now);
        self.top.value() - top
    }
}

/// A card that slides to its place. See [`Parts::card`].
pub struct Placed {
    child: AnyElement,
    board: Board,
    /// Missing while the card is disabled.
    parts: Option<Parts>,
    key: SharedString,
    column: SharedString,
    row: usize,
    slide: f32,
}

impl Placed {
    pub(super) fn new(
        child: impl IntoElement,
        board: Board,
        parts: Option<Parts>,
        key: SharedString,
    ) -> Self {
        Self {
            child: child.into_any_element(),
            board,
            parts,
            key,
            column: SharedString::default(),
            row: 0,
            slide: 0.,
        }
    }

    pub(super) fn at(mut self, column: SharedString, row: usize) -> Self {
        (self.column, self.row) = (column, row);
        self
    }

    pub(super) fn slide(mut self, seconds: f32) -> Self {
        self.slide = seconds;
        self
    }

    fn offset(&self, bounds: Bounds<Pixels>, window: &Window, cx: &App) -> f32 {
        let state = &self.board.0;
        let Some(area) = self.board.column_area(&self.column) else {
            return 0.;
        };
        let start = area.handle().bounds().top().as_f32() - area.offset(Orientation::Vertical);
        let top = bounds.top().as_f32() - start;
        let mut places = state.places.borrow_mut();
        let place = places.entry(self.key.clone()).or_insert_with(|| Place {
            bounds,
            column: self.column.clone(),
            row: self.row,
            top: Spring::new(top),
            moving: false,
        });
        place.bounds = bounds;
        let slide = if cx.reduce_motion() { 0. } else { self.slide };
        let now = cx.background_executor().now();
        let offset = place.follow(&self.column, self.row, top, slide, now);
        if place.moving {
            window.request_animation_frame();
        }
        offset
    }
}

impl Element for Placed {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let offset = point(px(0.), px(self.offset(bounds, window, cx)));
        let seen = Bounds::new(bounds.origin + offset, bounds.size);
        let hitbox = window.insert_hitbox(seen, HitboxBehavior::Normal);
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        // These come before the child's, which hear a press first.
        if let Some(parts) = self.parts.take() {
            let (touch, over) = (parts.clone(), hitbox.clone());
            let (key, held) = (self.key.clone(), self.key.clone());
            let hitbox = hitbox.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                {
                    parts.0.down(&key, event.position);
                }
            });
            // A swipe scrolls, so a finger has to rest on a card to pick it up.
            window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.phase == TouchPhase::Started
                    && over.is_hovered(window)
                {
                    touch.0.down(&held, event.start_position);
                    touch.0.grab(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        }
        self.child.paint(window, cx);
    }
}
