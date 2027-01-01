//! Pages of slides to drag, scroll and step through. Keep a [`Carousel`] in the
//! view and call [`Carousel::bind`] on every render. Bind the parts with the
//! [`Shown`] it returns: [`Shown::region`] holds the others.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Div, FocusHandle, KeyDownEvent, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollEvent, SharedString, Stateful,
    Subscription, Task, TouchPhase, Window, accesskit::Live, canvas, div, prelude::*, px, relative,
};
use leno::{
    Ms,
    behavior::{
        auto_close::Hold,
        roving::{Activation, Arrow, Nav},
        swipe::{self, Wheel},
    },
    pattern::carousel::{Autoplay, Track},
};
pub use leno::{behavior::roving::Orientation, pattern::carousel::Pages};
use web_time::Instant;

use crate::{Status, choices, tabs};

/// What a carousel shows now.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub pages: Pages,
    /// The page of the app. A turn only proposes another one.
    pub page: usize,
    pub orientation: Orientation,
    /// Horizontal slides run from right to left.
    pub rtl: bool,
    /// The space between two slides, in pixels.
    pub gap: f32,
    /// How long a page takes to settle, in seconds. Zero skips the motion, which
    /// also happens when people ask for less motion.
    pub settle: f32,
    /// Turns the page by itself after this long. Show [`Shown::play`] with it.
    pub autoplay: Option<Duration>,
}

impl Options {
    pub fn new(pages: Pages, page: usize) -> Self {
        Self {
            pages,
            page,
            orientation: Orientation::Horizontal,
            rtl: false,
            gap: 0.,
            settle: 0.4,
            autoplay: None,
        }
    }
}

/// Who turned the page. People hear about their own turns only, and a dot
/// already tells its slides when it takes focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Person,
    Dot,
    Timer,
}

struct State {
    origin: Instant,
    track: RefCell<Track>,
    orientation: Cell<Orientation>,
    /// Groups the focus of everything in the region.
    scope: FocusHandle,
    slides: RefCell<Vec<FocusHandle>>,
    autoplay: RefCell<Option<(Duration, Autoplay)>>,
    over: Cell<bool>,
    inside: Cell<bool>,
    calm: Cell<bool>,
    /// Where the pointer went down.
    grab: Cell<Option<Point<Pixels>>>,
    escape: RefCell<Option<Subscription>>,
    /// A page to announce once the app shows it.
    asked: Cell<Option<usize>>,
    said: RefCell<(usize, Option<SharedString>)>,
    timer: RefCell<Option<Task<()>>>,
}

/// A clonable handle to where a carousel is between its pages.
#[derive(Clone)]
pub struct Carousel(Rc<State>);

type Send = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

impl Carousel {
    pub fn new(cx: &App) -> Self {
        let orientation = Orientation::default();
        Self(Rc::new(State {
            origin: cx.background_executor().now(),
            track: RefCell::new(Track::new(Pages::new(0), 0, orientation)),
            orientation: Cell::new(orientation),
            scope: cx.focus_handle(),
            slides: RefCell::default(),
            autoplay: RefCell::default(),
            over: Cell::default(),
            inside: Cell::default(),
            calm: Cell::default(),
            grab: Cell::default(),
            escape: RefCell::default(),
            asked: Cell::default(),
            said: RefCell::default(),
            timer: RefCell::default(),
        }))
    }

    /// Whether it turns pages by itself, also while the pointer makes it wait.
    pub fn is_playing(&self) -> bool {
        let autoplay = self.0.autoplay.borrow();
        autoplay.as_ref().is_some_and(|(_, it)| it.is_playing())
    }

    /// The focus of a slide. It is no Tab stop: focus moves there when the slide that
    /// had it leaves.
    pub fn slide_focus(&self, slide: usize) -> Option<FocusHandle> {
        self.0.slides.borrow().get(slide).cloned()
    }

    /// Take what the app shows now. `on_turn` proposes a page: show it, or keep the
    /// old one and the slides move back.
    pub fn bind(
        &self,
        options: Options,
        on_turn: impl Fn(&usize, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Shown {
        let now = self.now(cx);
        let still = cx.reduce_motion();
        if self.0.orientation.replace(options.orientation) != options.orientation {
            let track = Track::new(options.pages, options.page, options.orientation);
            self.0.track.replace(track);
        }
        let (page, moves) = {
            let mut track = self.0.track.borrow_mut();
            track.rtl(options.rtl);
            track.settle(if still { 0. } else { options.settle.into() });
            track.follow(options.pages, options.page, now);
            let moves = track.tick(now);
            (options.page.min(options.pages.count() - 1), moves)
        };
        if moves {
            window.request_animation_frame();
        }
        if self.0.asked.take() == Some(page) {
            let words = options.pages.describe(page).into();
            self.0.said.replace_with(|(at, _)| (*at + 1, Some(words)));
        }
        self.keep_focus(options.pages, page, window, cx);
        let shown = Shown {
            carousel: self.clone(),
            options: Options { page, ..options },
            send: Rc::new(on_turn),
        };
        self.play_along(options.autoplay, still, window, cx);
        shown.schedule(window, cx);
        shown
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.saturating_duration_since(self.0.origin).as_secs_f64())
    }

    /// Focus in a slide that left goes to the page that took its place.
    fn keep_focus(&self, pages: Pages, page: usize, window: &mut Window, cx: &mut App) {
        let lost = {
            let mut slides = self.0.slides.borrow_mut();
            let gone = slides
                .iter()
                .enumerate()
                .any(|(at, slide)| !pages.shows(page, at) && slide.contains_focused(window, cx));
            slides.resize_with(pages.slide_count(), || cx.focus_handle());
            gone
        };
        if lost && let Some(slide) = self.slide_focus(pages.lead(page)) {
            slide.focus(window, cx);
        }
    }

    fn play_along(&self, every: Option<Duration>, still: bool, window: &Window, cx: &App) {
        let now = self.now(cx);
        let inside = self.0.scope.contains_focused(window, cx);
        let came_in = !self.0.inside.replace(inside) && inside;
        let calmed = !self.0.calm.replace(still) && still;
        let mut autoplay = self.0.autoplay.borrow_mut();
        let Some(every) = every else {
            autoplay.take();
            return;
        };
        if autoplay.as_ref().is_none_or(|(before, _)| *before != every) {
            let millis = u64::try_from(every.as_millis()).unwrap_or(u64::MAX);
            let mut fresh = Autoplay::new(Ms(millis));
            if !still {
                fresh.play(now);
            }
            *autoplay = Some((every, fresh));
        }
        if let Some((_, autoplay)) = autoplay.as_mut() {
            if calmed || (came_in && window.last_input_was_keyboard()) {
                autoplay.stop(now);
            }
            autoplay.hold(Hold::Hover, self.0.over.get(), now);
            autoplay.hold(Hold::Window, !window.is_window_active(), now);
            autoplay.hold(Hold::Aside, self.0.grab.get().is_some(), now);
        }
    }
}

/// The bindings for one render.
#[derive(Clone)]
#[must_use]
pub struct Shown {
    carousel: Carousel,
    options: Options,
    send: Send,
}

impl Shown {
    /// Bind the element around the slides and their buttons. Give it an ID and an
    /// accessible name. Arrow keys turn pages from anywhere inside.
    pub fn region(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (keys, hover) = (self.clone(), self.carousel.clone());
        element
            .role(Role::Region)
            .a11y_synthetic_children(|tree| {
                tree.parent_node().set_role_description("carousel");
            })
            .track_focus(&self.carousel.0.scope)
            .on_hover(move |over, window, _| {
                hover.0.over.set(*over);
                window.refresh();
            })
            .on_key_down(move |event, window, cx| keys.key(event, window, cx))
            .children(self.voice())
    }

    /// Bind the element that clips the slides and draw them with `slide`. A vertical
    /// carousel needs a height.
    ///
    /// The slides fill the viewport, and all of them are laid out, so the tallest one
    /// sets its height.
    pub fn viewport(
        &self,
        element: Stateful<Div>,
        slide: impl FnMut(usize, &mut Window, &mut App) -> AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let (press, scroll) = (self.clone(), self.clone());
        let across = self.vertical();
        // Half a gap goes around each slide, and as much is cut off at both ends.
        let half = px(-self.options.gap / 2.);
        let track = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .map(|track| match (across, self.options.rtl) {
                (true, _) => track.flex_col().my(half),
                (false, false) => track.flex_row().mx(half),
                (false, true) => track.flex_row_reverse().mx(half),
            })
            .children(self.slides(slide, window, cx))
            .child(self.listen());
        element
            .flex()
            .map(|el| if across { el.flex_col() } else { el.flex_row() })
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                press.press(event.position, window, cx);
            })
            .on_scroll(move |event, window, cx| {
                if scroll.scrolled(event, window, cx) {
                    cx.stop_propagation();
                }
            })
            .child(track)
    }

    /// Bind the button that goes back. Give it an ID and an accessible name.
    pub fn previous(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.step(element, Nav::Previous)
    }

    /// Bind the button that goes on. Give it an ID and an accessible name.
    pub fn next(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.step(element, Nav::Next)
    }

    pub fn has_previous(&self) -> bool {
        self.options.pages.to(self.page(), Nav::Previous).is_some()
    }

    pub fn has_next(&self) -> bool {
        self.options.pages.to(self.page(), Nav::Next).is_some()
    }

    /// The page the app shows, within the pages there are.
    pub fn page(&self) -> usize {
        self.options.page
    }

    /// Bind one dot for each page as a list of tabs with one Tab stop.
    pub fn dots(
        &self,
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        root: Div,
        mut face: impl FnMut(Stateful<Div>, bool) -> Stateful<Div>,
    ) -> tabs::BoundGroup {
        let Options { pages, page, .. } = self.options;
        let group = tabs::Group::tabs(id.into(), name)
            .tab_navigation(self.options.orientation, Activation::Automatic)
            .rtl(self.options.rtl);
        let group = (0..pages.count()).fold(group, |group, page| {
            group.item(page.to_string(), pages.describe(page), true)
        });
        let dots = self.clone();
        group.bind(
            root,
            &page.to_string(),
            move |element, _, on| face(element, on),
            move |key, window, cx| {
                if let Ok(page) = key.parse() {
                    dots.ask(page, By::Dot, window, cx);
                }
            },
        )
    }

    /// Bind the button that stops and starts [`Options::autoplay`]. Give it an ID, and a
    /// name that follows [`Carousel::is_playing`].
    pub fn play(&self, element: Stateful<Div>) -> Stateful<Div> {
        let carousel = self.carousel.clone();
        choices::button(element, Status::Enabled, move |_, window, cx| {
            let now = carousel.now(cx);
            if let Some((_, autoplay)) = carousel.0.autoplay.borrow_mut().as_mut() {
                if autoplay.is_playing() {
                    autoplay.stop(now);
                } else {
                    autoplay.play(now);
                }
            }
            window.refresh();
        })
    }

    fn vertical(&self) -> bool {
        self.options.orientation == Orientation::Vertical
    }

    /// At an end the button keeps its focus and says that it does nothing.
    fn step(&self, element: Stateful<Div>, nav: Nav) -> Stateful<Div> {
        let status = match self.options.pages.to(self.page(), nav) {
            Some(_) => Status::Enabled,
            None => Status::Unavailable,
        };
        let shown = self.clone();
        choices::button(element, status, move |_, window, cx| {
            shown.turn(nav, By::Person, window, cx);
        })
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "slide counts are far below what f32 holds exactly"
    )]
    fn slides(
        &self,
        mut slide: impl FnMut(usize, &mut Window, &mut App) -> AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Stateful<Div>> {
        let Options { pages, page, .. } = self.options;
        let now = self.carousel.now(cx);
        let position = self.carousel.0.track.borrow().position(now);
        let handles = self.carousel.0.slides.borrow().clone();
        let (count, half) = (handles.len(), px(self.options.gap / 2.));
        let share = pages.slide_length(1., 0.);
        let length = relative(share);
        handles
            .iter()
            .enumerate()
            .map(|(at, focus)| {
                let place = pages.place(at, position);
                let shown = pages.shows(page, at);
                // Each slide is laid out in its row, and moves from there.
                let shift = relative((place - at as f32) * share);
                let element = div()
                    .id(("slide", at))
                    .role(Role::Group)
                    .aria_label(format!("{} of {count}", at + 1))
                    .a11y_synthetic_children(move |tree| {
                        let node = tree.parent_node();
                        node.set_role_description("slide");
                        if !shown {
                            node.set_hidden();
                        }
                    })
                    .track_focus(focus)
                    .relative()
                    .flex_none()
                    .child(slide(at, window, cx));
                let element = match (self.vertical(), self.options.rtl) {
                    (true, _) => element.h(length).py(half).top(shift),
                    (false, false) => element.w(length).px(half).left(shift),
                    (false, true) => element.w(length).px(half).right(shift),
                };
                // Hidden, it keeps its place in the layout and takes no focus.
                if place > -1. && place * share < 1. {
                    element
                } else {
                    element.invisible()
                }
            })
            .collect()
    }

    /// A node that a screen reader speaks when it appears.
    fn voice(&self) -> Option<impl IntoElement + use<>> {
        let (serial, words) = self.carousel.0.said.borrow().clone();
        let words = words?;
        let node = div()
            .id(("announcement", serial))
            .absolute()
            .role(Role::Status)
            .aria_label(words.clone())
            .aria_value(words)
            .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite));
        Some(node)
    }

    fn turn(&self, nav: Nav, by: By, window: &mut Window, cx: &mut App) -> bool {
        let now = self.carousel.now(cx);
        let page = self.carousel.0.track.borrow_mut().turn(nav, now);
        if let Some(page) = page {
            self.ask(page, by, window, cx);
        }
        page.is_some()
    }

    fn ask(&self, page: usize, by: By, window: &mut Window, cx: &mut App) {
        let state = &self.carousel.0;
        if by != By::Timer
            && let Some((_, autoplay)) = state.autoplay.borrow_mut().as_mut()
        {
            autoplay.stop(self.carousel.now(cx));
        }
        state.asked.set((by == By::Person).then_some(page));
        window.refresh();
        (self.send)(&page, window, cx);
    }

    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let stroke = &event.keystroke;
        if stroke.modifiers.modified() || window.default_prevented() {
            return;
        }
        let arrow = |arrow: Arrow| {
            let arrow = arrow.inline(self.options.rtl && !self.vertical());
            Nav::arrow(arrow, self.options.orientation)
        };
        let nav = match stroke.key.as_str() {
            "left" => arrow(Arrow::Left),
            "right" => arrow(Arrow::Right),
            "up" => arrow(Arrow::Up),
            "down" => arrow(Arrow::Down),
            "home" => Some(Nav::First),
            "end" => Some(Nav::Last),
            _ => None,
        };
        if nav.is_some_and(|nav| self.turn(nav, By::Person, window, cx)) {
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    /// Feed a drag. Returns whether it moves the slides.
    fn drag(&self, input: swipe::Input, window: &mut Window, cx: &mut App) -> bool {
        let now = self.carousel.now(cx);
        let (taken, page) = {
            let mut track = self.carousel.0.track.borrow_mut();
            let taken = track.taking();
            let page = track.drag(input, now);
            (taken || track.taking(), page)
        };
        if let Some(page) = page {
            self.ask(page, By::Person, window, cx);
        }
        window.refresh();
        taken
    }

    fn press(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let state = &self.carousel.0;
        state.grab.set(Some(at));
        let now = self.carousel.now(cx);
        self.drag(swipe::Input::Down { now }, window, cx);
        // Focus may be anywhere while the pointer drags.
        let shown = self.clone();
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape" && shown.carousel.0.track.borrow().taking() {
                shown.release(swipe::Input::Cancel, window, cx);
                cx.stop_propagation();
            }
        });
        state.escape.replace(Some(escape));
    }

    fn release(&self, input: swipe::Input, window: &mut Window, cx: &mut App) -> bool {
        let state = Rc::downgrade(&self.carousel.0);
        self.carousel.0.grab.take();
        // This may run inside the subscription.
        cx.defer(move |_| {
            if let Some(state) = state.upgrade()
                && state.grab.get().is_none()
            {
                state.escape.take();
            }
        });
        self.drag(input, window, cx)
    }

    fn scrolled(&self, event: &ScrollEvent, window: &mut Window, cx: &mut App) -> bool {
        if !event.delta.precise() || self.carousel.0.grab.get().is_some() {
            return false;
        }
        let phase = match event.touch_phase {
            TouchPhase::Started => Wheel::Began,
            TouchPhase::Moved => Wheel::Moved,
            TouchPhase::Ended => Wheel::Ended,
            TouchPhase::Cancelled => return self.drag(swipe::Input::Cancel, window, cx),
        };
        let delta = event.delta.pixel_delta(px(0.));
        let input = swipe::Input::Wheel {
            dx: delta.x.as_f32(),
            dy: delta.y.as_f32(),
            phase,
            now: self.carousel.now(cx),
        };
        self.drag(input, window, cx)
    }

    /// Measures the slides and follows a drag anywhere, also outside the window.
    fn listen(&self) -> impl IntoElement + use<> {
        let (shown, vertical) = (self.clone(), self.vertical());
        let share = self.options.pages.slide_length(1., 0.);
        let carousel = self.carousel.clone();
        let place = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            let size = bounds.size;
            let length = if vertical { size.height } else { size.width };
            let mut track = carousel.0.track.borrow_mut();
            track.measure(length.as_f32() * share);
        };
        let listen = move |_, (), window: &mut Window, _: &mut App| {
            let moves = shown.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let Some(from) = moves.carousel.0.grab.get() else {
                    return;
                };
                if phase != DispatchPhase::Capture {
                    return;
                }
                let now = moves.carousel.now(cx);
                if event.dragging() {
                    let by = event.position - from;
                    let (dx, dy) = (by.x.as_f32(), by.y.as_f32());
                    moves.drag(swipe::Input::Move { dx, dy, now }, window, cx);
                } else {
                    moves.release(swipe::Input::Up { now }, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == MouseButton::Left
                    && shown.carousel.0.grab.get().is_some()
                {
                    let now = shown.carousel.now(cx);
                    // A drag that began on a button in a slide does not press it.
                    if shown.release(swipe::Input::Up { now }, window, cx) {
                        cx.stop_propagation();
                    }
                }
            });
        };
        canvas(place, listen).absolute().inset_0().size_full()
    }

    /// Wake for the next page, and for a trackpad that never said it ended.
    fn schedule(&self, window: &Window, cx: &App) {
        let state = &self.carousel.0;
        let autoplay = state.autoplay.borrow();
        let due = autoplay
            .as_ref()
            .and_then(|(_, autoplay)| autoplay.wake_at())
            .into_iter()
            .chain(state.track.borrow().wake_at())
            .min();
        let task = due.map(|due| {
            // Never zero, so a rounded clock cannot make this spin.
            let wait = Duration::from(due.since(self.carousel.now(cx)));
            let wait = wait.max(Duration::from_millis(1));
            let (state, send) = (Rc::downgrade(state), self.send.clone());
            let options = self.options;
            window.spawn(cx, async move |cx| {
                cx.background_executor().timer(wait).await;
                // The window may have closed.
                cx.update(|window, cx| {
                    if let Some(state) = state.upgrade() {
                        // Dropping the task that runs would end it here.
                        let running = state.timer.take();
                        let carousel = Carousel(state);
                        let shown = Shown {
                            carousel,
                            options,
                            send,
                        };
                        shown.wake(window, cx);
                        drop(running);
                    }
                })
                .ok();
            })
        });
        state.timer.replace(task);
    }

    fn wake(&self, window: &mut Window, cx: &mut App) {
        let now = self.carousel.now(cx);
        self.drag(swipe::Input::Wake { now }, window, cx);
        let due = self
            .carousel
            .0
            .autoplay
            .borrow_mut()
            .as_mut()
            .is_some_and(|(_, autoplay)| autoplay.due(now));
        // Without looping, the last page starts over.
        if due && !self.turn(Nav::Next, By::Timer, window, cx) {
            self.turn(Nav::First, By::Timer, window, cx);
        }
    }
}
