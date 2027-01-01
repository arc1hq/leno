//! Scroll bars over a view. Keep a [`ScrollArea`] in the view that draws it.
//! Bind the outer element with [`ScrollArea::control`], the scrolling one
//! with [`ScrollArea::view`], and place [`ScrollArea::bars`] above both.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AccessibleAction, AnyElement, App, AvailableSpace, Bounds, DispatchPhase, Div, FocusHandle,
    Hitbox, HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollHandle, SharedString, Stateful, Task,
    TouchDragEvent, TouchPhase, Window, canvas, div, point, prelude::*, px, size,
};
pub use leno::behavior::roving::Orientation;
pub use leno::pattern::scroll_area::{Bar, Edges, PAGE, Thumb};

use crate::fade::Fade;

/// How far one arrow key scrolls, in pixels.
const LINE: f32 = 40.;

/// How long the bars stay after the last scroll.
const LINGER: Duration = Duration::from_millis(800);

const BOTH: [Orientation; 2] = [Orientation::Vertical, Orientation::Horizontal];

/// The directions that scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl Axis {
    pub fn includes(self, orientation: Orientation) -> bool {
        match self {
            Self::Vertical => orientation == Orientation::Vertical,
            Self::Horizontal => orientation == Orientation::Horizontal,
            Self::Both => true,
        }
    }
}

/// Where the bars sit, in pixels, and how they appear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rail {
    /// The width that takes the pointer.
    pub width: f32,
    /// Space before and after the thumb's travel.
    pub inset: f32,
    /// The shortest thumb.
    pub least: f32,
    /// Seconds a bar takes to appear and leave. Reduced motion skips it.
    pub fade: f32,
    /// Put the vertical bar on the left.
    pub rtl: bool,
}

#[derive(Clone, Copy)]
struct Held {
    orientation: Orientation,
    from: Point<Pixels>,
    offset: f32,
}

struct State {
    id: SharedString,
    scroll: ScrollHandle,
    focus: FocusHandle,
    held: Cell<Option<Held>>,
    /// The thumb under the pointer.
    hot: Cell<Option<Orientation>>,
    over: Cell<bool>,
    scrolls: Cell<bool>,
    seen: Cell<Option<Point<Pixels>>>,
    linger: RefCell<Option<Task<()>>>,
    fade: Fade,
}

/// A clonable handle to one scrolling view.
#[derive(Clone)]
pub struct ScrollArea(Rc<State>);

/// One bar in window coordinates.
#[derive(Clone)]
struct Place {
    orientation: Orientation,
    bar: Bar,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
}

/// A bar whose hit areas are in this frame.
#[derive(Clone)]
struct Target {
    place: Place,
    track: Hitbox,
    thumb: Hitbox,
}

struct Frame {
    area: Hitbox,
    targets: Vec<Target>,
    thumbs: Vec<AnyElement>,
}

impl ScrollArea {
    pub fn new(id: impl Into<SharedString>, cx: &App) -> Self {
        Self(Rc::new(State {
            id: id.into(),
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            held: Cell::default(),
            hot: Cell::default(),
            over: Cell::default(),
            scrolls: Cell::default(),
            seen: Cell::default(),
            linger: RefCell::default(),
            fade: Fade::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    /// GPUI's own handle, for scrolling to an item or to the end.
    pub fn handle(&self) -> &ScrollHandle {
        &self.0.scroll
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.0.focus
    }

    /// Whether the area has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Whether the content was larger than the view in the last frame.
    pub fn is_scrollable(&self) -> bool {
        self.0.scrolls.get()
    }

    /// The distance scrolled from the left or top, in pixels.
    pub fn offset(&self, orientation: Orientation) -> f32 {
        let offset = self.0.scroll.offset();
        -along(offset, orientation)
    }

    /// Scroll to a distance from the left or top. Request a new frame after it.
    pub fn set_offset(&self, orientation: Orientation, to: f32) {
        let mut offset = self.0.scroll.offset();
        match orientation {
            Orientation::Horizontal => offset.x = px(-to),
            Orientation::Vertical => offset.y = px(-to),
        }
        self.0.scroll.set_offset(offset);
    }

    /// Keep the right end in view while it is there, also when the content grows.
    /// Text from right to left starts there. Call it in every render, before
    /// [`view`](Self::view).
    pub fn hold_right(&self) {
        let mut offset = self.0.scroll.offset();
        if offset.x <= -self.0.scroll.max_offset().x {
            // The layout of this frame stops it at the end.
            offset.x = px(f32::MIN);
            self.0.scroll.set_offset(offset);
        }
    }

    /// The view measured over its content.
    pub fn bar(&self, orientation: Orientation) -> Bar {
        let view = self.0.scroll.bounds().size;
        let view = along(point(view.width, view.height), orientation);
        Bar::new(view, view + along(self.0.scroll.max_offset(), orientation))
    }

    /// The bar's travel, its thumb and where they are.
    fn place(&self, orientation: Orientation, rail: Rail) -> Option<Place> {
        let view = self.0.scroll.bounds();
        let bar = self.bar(orientation);
        let crossed = BOTH.iter().all(|&o| self.bar(o).reach() > 0.);
        let corner = if crossed { rail.width } else { 0. };
        let length = along(point(view.size.width, view.size.height), orientation);
        let length = (length - rail.inset * 2. - corner).max(0.);
        let bar = bar.track(length).least(rail.least);
        let thumb = bar.thumb(self.offset(orientation))?;
        let (inset, width) = (px(rail.inset), px(rail.width));
        let (track, thumb) = match orientation {
            Orientation::Vertical => {
                let left = if rail.rtl {
                    view.left()
                } else {
                    view.right() - width
                };
                let origin = point(left, view.top() + inset);
                (
                    Bounds::new(origin, size(width, px(length))),
                    Bounds::new(
                        origin + point(px(0.), px(thumb.start)),
                        size(width, px(thumb.length)),
                    ),
                )
            }
            Orientation::Horizontal => {
                let start = if rail.rtl { px(corner) } else { px(0.) };
                let origin = point(view.left() + inset + start, view.bottom() - width);
                (
                    Bounds::new(origin, size(px(length), width)),
                    Bounds::new(
                        origin + point(px(thumb.start), px(0.)),
                        size(px(thumb.length), width),
                    ),
                )
            }
        };
        Some(Place {
            orientation,
            bar,
            track,
            thumb,
        })
    }

    /// Bind the outer element, which takes focus while there is more to see.
    /// Give it an ID and an accessible name.
    pub fn control(&self, element: Stateful<Div>) -> Stateful<Div> {
        let area = self.clone();
        let element = element
            .role(Role::ScrollView)
            .a11y_synthetic_children(move |tree| {
                let node = tree.parent_node();
                let x = area.bar(Orientation::Horizontal).reach();
                let y = area.bar(Orientation::Vertical).reach();
                if x > 0. {
                    node.set_scroll_x_min(0.);
                    node.set_scroll_x_max(x.into());
                    node.set_scroll_x(area.offset(Orientation::Horizontal).into());
                }
                if y > 0. {
                    node.set_scroll_y_min(0.);
                    node.set_scroll_y_max(y.into());
                    node.set_scroll_y(area.offset(Orientation::Vertical).into());
                }
            });
        if !self.is_scrollable() {
            return element;
        }
        let area = self.clone();
        let element = element
            .track_focus(&self.0.focus.clone().tab_stop(true))
            .on_key_down(move |event, window, cx| area.key(event, window, cx));
        [
            (AccessibleAction::ScrollUp, Orientation::Vertical, -PAGE),
            (AccessibleAction::ScrollDown, Orientation::Vertical, PAGE),
            (AccessibleAction::ScrollLeft, Orientation::Horizontal, -PAGE),
            (AccessibleAction::ScrollRight, Orientation::Horizontal, PAGE),
        ]
        .into_iter()
        .filter(|(_, orientation, _)| self.bar(*orientation).reach() > 0.)
        .fold(element, |element, (action, orientation, pages)| {
            let area = self.clone();
            element.on_a11y_action(action, move |_, window, _| {
                let to = area.offset(orientation) + pages * area.extent(orientation);
                area.move_to(orientation, to, window);
            })
        })
    }

    /// Bind the element that clips and scrolls its children. Only its direct
    /// children count toward the size of the content.
    pub fn view(&self, element: Stateful<Div>, axis: Axis) -> Stateful<Div> {
        let element = match axis {
            Axis::Vertical => element.overflow_y_scroll().overflow_x_hidden(),
            Axis::Horizontal => element.overflow_x_scroll().overflow_y_hidden(),
            Axis::Both => element.overflow_scroll(),
        };
        element.track_scroll(&self.0.scroll)
    }

    /// Draw the bars over the area. The builder receives each bar's
    /// orientation and whether the pointer is on its thumb, and fills the
    /// thumb's hit area.
    pub fn bars(
        &self,
        rail: Rail,
        face: impl Fn(Orientation, bool) -> AnyElement + 'static,
    ) -> impl IntoElement {
        let area = self.clone();
        let place = move |bounds, window: &mut Window, cx: &mut App| {
            area.settle(window, cx);
            area.frame(bounds, rail, &face, window, cx)
        };
        let area = self.clone();
        let paint = move |_, mut frame: Frame, window: &mut Window, cx: &mut App| {
            for thumb in &mut frame.thumbs {
                thumb.paint(window, cx);
            }
            area.listen(frame, rail, window);
        };
        canvas(place, paint).absolute().inset_0().size_full()
    }

    /// Catch up with the layout and the scrolling of this frame.
    fn settle(&self, window: &mut Window, cx: &mut App) {
        let scrolls = BOTH.iter().any(|&o| self.bar(o).reach() > 0.);
        if self.0.scrolls.replace(scrolls) != scrolls {
            // The Tab stop was decided before the layout.
            window.defer(cx, |window, _| window.refresh());
        }
        let offset = self.0.scroll.offset();
        if self
            .0
            .seen
            .replace(Some(offset))
            .is_none_or(|o| o == offset)
        {
            return;
        }
        let state = Rc::downgrade(&self.0);
        let timer = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(LINGER).await;
            cx.update(|window, _| {
                if let Some(state) = state.upgrade() {
                    let done = state.linger.take();
                    window.refresh();
                    drop(done);
                }
            })
            .ok();
        });
        self.0.linger.replace(Some(timer));
    }

    fn frame(
        &self,
        bounds: Bounds<Pixels>,
        rail: Rail,
        face: &impl Fn(Orientation, bool) -> AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Frame {
        let state = &self.0;
        let area = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let held = state.held.get().map(|held| held.orientation);
        let wanted = state.over.get() || held.is_some() || state.linger.borrow().is_some();
        let opacity = state.fade.follow(wanted, rail.fade, window, cx);
        let mut frame = Frame {
            area,
            targets: Vec::new(),
            thumbs: Vec::new(),
        };
        if opacity <= 0. && !wanted {
            return frame;
        }
        for place in BOTH.iter().filter_map(|&o| self.place(o, rail)) {
            let hot = held.or(state.hot.get()) == Some(place.orientation);
            let mut thumb = div()
                .w(place.thumb.size.width)
                .h(place.thumb.size.height)
                .opacity(opacity)
                .child(face(place.orientation, hot))
                .into_any_element();
            let space = place.thumb.size.map(AvailableSpace::Definite);
            thumb.prepaint_as_root(place.thumb.origin, space, window, cx);
            frame.thumbs.push(thumb);
            let track = window.insert_hitbox(place.track, HitboxBehavior::BlockMouseExceptScroll);
            frame.targets.push(Target {
                thumb: window.insert_hitbox(place.thumb, HitboxBehavior::Normal),
                track,
                place,
            });
        }
        frame
    }

    fn listen(&self, frame: Frame, rail: Rail, window: &mut Window) {
        let view = window.current_view();
        let Frame { area, targets, .. } = frame;
        let thumbs: Vec<_> = targets
            .iter()
            .map(|target| (target.place.orientation, target.thumb.clone()))
            .collect();
        window.on_mouse_event({
            let this = self.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                // The thumbs block hover, but not scrolling, on the area below.
                let over = area.should_handle_scroll(window);
                let hot = thumbs
                    .iter()
                    .find(|(_, thumb)| thumb.is_hovered(window))
                    .map(|(orientation, _)| *orientation);
                let left = this.0.over.replace(over) != over;
                if this.0.hot.replace(hot) != hot || left {
                    cx.notify(view);
                }
                if event.dragging() {
                    this.drag(event.position, rail, window);
                } else {
                    this.release(window);
                }
            }
        });
        window.on_mouse_event({
            let this = self.clone();
            move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && this.0.over.replace(false) {
                    this.0.hot.set(None);
                    cx.notify(view);
                }
            }
        });
        window.on_mouse_event({
            let this = self.clone();
            move |event: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    this.release(window);
                }
            }
        });
        let press = {
            let this = self.clone();
            move |position, window: &mut Window, cx: &mut App| {
                // A touch may follow a key, which leaves nothing hovered.
                let hit = targets
                    .iter()
                    .find(|t| t.track.should_handle_scroll(window));
                if let Some(target) = hit {
                    this.press(&target.place, position, window);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }
        };
        window.on_mouse_event({
            let press = press.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    press(event.position, window, cx);
                }
            }
        });
        let this = self.clone();
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            match (phase, event.phase) {
                (DispatchPhase::Bubble, TouchPhase::Started) => {
                    press(event.start_position, window, cx);
                }
                (DispatchPhase::Capture, TouchPhase::Moved) => {
                    this.drag(event.position, rail, window);
                }
                (DispatchPhase::Capture, TouchPhase::Ended | TouchPhase::Cancelled) => {
                    this.release(window);
                }
                (DispatchPhase::Capture, TouchPhase::Started)
                | (
                    DispatchPhase::Bubble,
                    TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled,
                ) => {}
            }
        });
    }

    /// Take hold of the thumb, or page toward a press beside it.
    fn press(&self, place: &Place, position: Point<Pixels>, window: &mut Window) {
        let orientation = place.orientation;
        let offset = self.offset(orientation);
        if place.thumb.contains(&position) {
            self.0.held.set(Some(Held {
                orientation,
                from: position,
                offset,
            }));
            window.refresh();
        } else {
            let at = along(position - place.track.origin, orientation);
            self.move_to(orientation, place.bar.page(offset, at), window);
        }
    }

    /// Follow the pointer anywhere, including outside the window.
    fn drag(&self, position: Point<Pixels>, rail: Rail, window: &mut Window) {
        if let Some(held) = self.0.held.get()
            && let Some(place) = self.place(held.orientation, rail)
        {
            let moved = along(position - held.from, held.orientation);
            let to = place.bar.drag(held.offset, moved);
            self.move_to(held.orientation, to, window);
        }
    }

    fn release(&self, window: &mut Window) {
        if self.0.held.take().is_some() {
            window.refresh();
        }
    }

    fn extent(&self, orientation: Orientation) -> f32 {
        let view = self.0.scroll.bounds().size;
        along(point(view.width, view.height), orientation)
    }

    /// Returns whether the content moved.
    fn move_to(&self, orientation: Orientation, to: f32, window: &mut Window) -> bool {
        let to = to.clamp(0., self.bar(orientation).reach());
        let moved = (to - self.offset(orientation)).abs() > f32::EPSILON;
        if moved {
            self.set_offset(orientation, to);
            window.refresh();
        }
        moved
    }

    /// A key that moves nothing stays unhandled, so an outer area can use it.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        let shift = stroke.modifiers.shift;
        if window.default_prevented() || (stroke.modifiers.modified() && !shift) {
            return;
        }
        // It types in a field and presses a button inside.
        if stroke.key == "space" && !self.0.focus.is_focused(window) {
            return;
        }
        let main = if self.bar(Orientation::Vertical).reach() > 0. {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        };
        let page = self.extent(main) * PAGE;
        let (orientation, to) = match (stroke.key.as_str(), shift) {
            ("space", true) | ("pageup", false) => (main, self.offset(main) - page),
            ("space" | "pagedown", false) => (main, self.offset(main) + page),
            ("home", false) => (main, 0.),
            ("end", false) => (main, f32::INFINITY),
            ("up", false) => (
                Orientation::Vertical,
                self.offset(Orientation::Vertical) - LINE,
            ),
            ("down", false) => (
                Orientation::Vertical,
                self.offset(Orientation::Vertical) + LINE,
            ),
            ("left", false) => (
                Orientation::Horizontal,
                self.offset(Orientation::Horizontal) - LINE,
            ),
            ("right", false) => (
                Orientation::Horizontal,
                self.offset(Orientation::Horizontal) + LINE,
            ),
            _ => return,
        };
        if self.move_to(orientation, to, window) {
            window.prevent_default();
            cx.stop_propagation();
        }
    }
}

fn along(at: Point<Pixels>, orientation: Orientation) -> f32 {
    match orientation {
        Orientation::Horizontal => at.x.as_f32(),
        Orientation::Vertical => at.y.as_f32(),
    }
}
