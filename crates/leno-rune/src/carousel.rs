//! Pages of slides to drag, scroll and step through. Keep one [`Carousel`] in app
//! state and call [`Carousel::bind`] in the view. Bind the parts with the
//! [`Shown`] it returns: [`Shown::region`] holds the others.
//!
//! Motion, trackpads and autoplay need [`Carousel::poll`] in the runtime's poll hook.

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leno::Ms;
use leno::behavior::auto_close::Hold;
use leno::behavior::roving::{Arrow, Nav};
use leno::behavior::swipe::{self, Wheel};
use leno::pattern::carousel::{Autoplay, Track};
use rune::{
    Cx, Direction, Drag, El, GesturePhase, Key, KeyEvent, Live, LiveRegion, Phase, Tx, WheelEvent,
    col, row,
};

pub use leno::behavior::roving::Orientation;
pub use leno::pattern::carousel::Pages;

use crate::button::{self, Status};
use crate::errand;
use crate::tabs::{self, Tab, Tabs};

/// What a carousel shows now.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub pages: Pages,
    /// The page of the app. A turn only proposes another one.
    pub page: usize,
    pub orientation: Orientation,
    /// Horizontal slides run from right to left.
    pub rtl: bool,
    /// The space between two slides, in points.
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
            gap: 0.0,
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

/// What the view found out and only a handler can do.
#[derive(Clone, Debug, Default, PartialEq)]
struct Errand {
    moves: bool,
    due: Option<Ms>,
    focus: Option<usize>,
    say: Option<String>,
}

/// Whether the app drew again after it was asked for a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Answer {
    #[default]
    Seen,
    Asked,
    /// Polls since this time found no new view.
    Missing(Ms),
}

#[derive(Debug)]
struct State {
    key: String,
    /// The frame clock a handler last saw. A view has none.
    clock: Cell<Ms>,
    track: RefCell<Track>,
    options: Cell<Options>,
    step: Cell<f32>,
    slides: RefCell<Vec<Live<[f32; 2]>>>,
    autoplay: RefCell<Option<(Duration, Autoplay)>>,
    calm: Cell<bool>,
    /// The slide that contains focus.
    holding: Cell<Option<usize>>,
    /// The slide that takes focus itself, after the one that had it left.
    landing: Cell<Option<usize>>,
    /// A page to announce once the app shows it.
    asked: Cell<Option<usize>>,
    answer: Cell<Answer>,
    errand: RefCell<Errand>,
    errands: Cell<usize>,
}

/// Where a carousel is between its pages. Clones share the same carousel.
#[derive(Clone, Debug)]
pub struct Carousel(Rc<State>);

type Send<S> = Rc<dyn Fn(&mut S, usize, &mut Tx)>;

impl Carousel {
    /// `key` must be unique in the window.
    pub fn new(key: impl Into<String>) -> Self {
        let options = Options::new(Pages::new(0), 0);
        Self(Rc::new(State {
            key: key.into(),
            clock: Cell::default(),
            track: RefCell::new(Track::new(options.pages, 0, options.orientation)),
            options: Cell::new(options),
            step: Cell::default(),
            slides: RefCell::default(),
            autoplay: RefCell::default(),
            calm: Cell::default(),
            holding: Cell::default(),
            landing: Cell::default(),
            asked: Cell::default(),
            answer: Cell::default(),
            errand: RefCell::default(),
            errands: Cell::default(),
        }))
    }

    /// Whether it turns pages by itself, also while the pointer makes it wait.
    pub fn is_playing(&self) -> bool {
        let autoplay = self.0.autoplay.borrow();
        autoplay.as_ref().is_some_and(|(_, it)| it.is_playing())
    }

    pub fn key(&self) -> &str {
        &self.0.key
    }

    /// The key of the element around a slide. It takes focus when the slide that had it
    /// leaves: draw a ring for it with [`El::focus_ring_for`] in the slide.
    pub fn slide_key(&self, slide: usize) -> String {
        format!("{}-slide-{slide}", self.0.key)
    }

    /// The key of the dot that shows a page.
    pub fn dot_key(&self, page: usize) -> String {
        format!("{}-dot-{page}", self.0.key)
    }

    /// Take what the app shows now. `on_turn` proposes a page: show it, or keep the
    /// old one and the slides move back.
    pub fn bind<S: 'static>(
        &self,
        options: Options,
        cx: &Cx<S>,
        on_turn: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> Shown<S> {
        let state = &self.0;
        let (now, still) = (state.clock.get(), cx.is_reduced_motion());
        state.answer.take();
        let page = options.page.min(options.pages.count() - 1);
        let options = Options { page, ..options };
        if state.options.replace(options).orientation != options.orientation {
            let track = Track::new(options.pages, page, options.orientation);
            state.track.replace(track);
        }
        {
            let mut track = state.track.borrow_mut();
            track.measure(state.step.get());
            track.rtl(options.rtl);
            track.settle(if still { 0.0 } else { options.settle.into() });
            track.follow(options.pages, page, now);
        }
        let count = options.pages.slide_count();
        state
            .slides
            .borrow_mut()
            .resize_with(count, || Live::new([0.0, 0.0]));
        self.play_along(options.autoplay, still, cx.window_focused());
        self.place();
        let asked = state.asked.take() == Some(page);
        let lost = state.holding.get();
        let lost = lost.is_some_and(|slide| !options.pages.shows(page, slide));
        if lost {
            state.holding.take();
            state.landing.set(Some(options.pages.lead(page)));
        }
        let moves = state.track.borrow_mut().tick(now);
        self.plan(Errand {
            moves,
            due: self.due(),
            focus: state.landing.get().filter(|_| lost),
            say: asked.then(|| options.pages.describe(page)),
        });
        Shown {
            carousel: self.clone(),
            options,
            send: Rc::new(on_turn),
        }
    }

    /// Move the slides and mind the clock. Returns the page to turn to, from autoplay or a
    /// trackpad whose end never arrived: show it as in the handler of [`Self::bind`], and
    /// return `true` from the poll hook.
    pub fn poll(&self, tx: &mut Tx) -> Option<usize> {
        let now = self.now(tx);
        self.mind_refusal(now);
        let released = self
            .0
            .track
            .borrow_mut()
            .drag(swipe::Input::Wake { now }, now);
        if let Some(page) = released {
            self.asked(page, By::Person, tx);
        }
        let due = {
            let mut autoplay = self.0.autoplay.borrow_mut();
            autoplay.as_mut().is_some_and(|(_, it)| it.due(now))
        };
        let played = due.then(|| {
            let mut track = self.0.track.borrow_mut();
            // Without looping, the last page starts over.
            let next = track.turn(Nav::Next, now);
            next.or_else(|| track.turn(Nav::First, now))
        });
        let played = played.flatten();
        if let Some(page) = played {
            self.asked(page, By::Timer, tx);
        }
        self.advance(tx);
        released.or(played)
    }

    /// An app can keep its page without drawing again, so no view moves the slides back.
    fn mind_refusal(&self, now: Ms) {
        let state = &self.0;
        match state.answer.get() {
            Answer::Seen => {}
            // The view of this frame comes after the poll.
            Answer::Asked => state.answer.set(Answer::Missing(now)),
            Answer::Missing(since) if since == now => {}
            Answer::Missing(_) => {
                state.answer.take();
                state.asked.take();
                let Options { pages, page, .. } = state.options.get();
                state.track.borrow_mut().follow(pages, page, now);
            }
        }
    }

    fn now(&self, tx: &Tx) -> Ms {
        let now = Ms::secs(tx.clock());
        self.0.clock.set(now);
        now
    }

    fn due(&self) -> Option<Ms> {
        let autoplay = self.0.autoplay.borrow();
        autoplay
            .as_ref()
            .and_then(|(_, autoplay)| autoplay.wake_at())
            .into_iter()
            .chain(self.0.track.borrow().wake_at())
            .min()
    }

    /// Ask for the frames and wakes that are needed from here.
    fn advance(&self, tx: &mut Tx) {
        let now = self.now(tx);
        let moves = self.0.track.borrow_mut().tick(now);
        self.place();
        if moves || self.0.answer.get() != Answer::Seen {
            tx.wake_after(Duration::ZERO);
        }
        if let Some(due) = self.due() {
            tx.wake_at(due.as_secs());
        }
    }

    /// Put each slide where it is now.
    #[expect(
        clippy::cast_precision_loss,
        reason = "slide counts are far below what f32 holds exactly"
    )]
    fn place(&self) {
        let state = &self.0;
        let Options {
            pages,
            orientation,
            rtl,
            ..
        } = state.options.get();
        let position = state.track.borrow().position(state.clock.get());
        for (at, slide) in state.slides.borrow().iter().enumerate() {
            // Each slide is laid out in its row, and moves from there.
            let shift = (pages.place(at, position) - at as f32) * state.step.get();
            slide.snap(match orientation {
                Orientation::Vertical => [0.0, shift],
                Orientation::Horizontal if rtl => [-shift, 0.0],
                Orientation::Horizontal => [shift, 0.0],
            });
        }
    }

    fn plan(&self, errand: Errand) {
        if *self.0.errand.borrow() != errand || errand.focus.is_some() || errand.say.is_some() {
            self.0.errands.set(self.0.errands.get() + 1);
            self.0.errand.replace(errand);
        }
    }

    /// A node that does the view's errand when it appears.
    fn runner(&self) -> El {
        let carousel = self.clone();
        errand::run(&self.0.key, self.0.errands.get(), move |tx| {
            let errand = carousel.0.errand.borrow().clone();
            if let Some(slide) = errand.focus {
                tx.focus(carousel.slide_key(slide), tx.focus_visible());
            }
            if let Some(words) = errand.say {
                tx.announce(words, LiveRegion::Polite);
            }
            carousel.advance(tx);
        })
    }

    fn play_along(&self, every: Option<Duration>, still: bool, active: bool) {
        let now = self.0.clock.get();
        let calmed = !self.0.calm.replace(still) && still;
        let mut autoplay = self.0.autoplay.borrow_mut();
        let Some(every) = every else {
            autoplay.take();
            return;
        };
        if autoplay.as_ref().is_none_or(|(before, _)| *before != every) {
            let mut fresh = Autoplay::new(Ms::secs(every.as_secs_f64()));
            if !still {
                fresh.play(now);
            }
            *autoplay = Some((every, fresh));
        }
        if let Some((_, autoplay)) = autoplay.as_mut() {
            if calmed {
                autoplay.stop(now);
            }
            autoplay.hold(Hold::Window, !active, now);
        }
    }

    fn hold(&self, hold: Hold, on: bool, tx: &mut Tx) {
        let now = self.now(tx);
        if let Some((_, autoplay)) = self.0.autoplay.borrow_mut().as_mut() {
            autoplay.hold(hold, on, now);
        }
        if let Some(due) = self.due() {
            tx.wake_at(due.as_secs());
        }
    }

    /// Stop autoplay for good. Returns whether it was playing, so its button changes.
    fn stop(&self, tx: &Tx) -> bool {
        let now = self.now(tx);
        let mut autoplay = self.0.autoplay.borrow_mut();
        let Some((_, autoplay)) = autoplay.as_mut() else {
            return false;
        };
        let played = autoplay.is_playing();
        autoplay.stop(now);
        played
    }

    fn asked(&self, page: usize, by: By, tx: &mut Tx) {
        if by != By::Timer {
            self.stop(tx);
        }
        self.0.asked.set((by == By::Person).then_some(page));
        self.0.answer.set(Answer::Asked);
        tx.wake_after(Duration::ZERO);
    }

    /// Feed a drag. Returns whether it moves the slides, and the page it was let go at.
    fn drag(&self, input: swipe::Input, tx: &mut Tx) -> (bool, Option<usize>) {
        let now = self.now(tx);
        let (taken, page) = {
            let mut track = self.0.track.borrow_mut();
            let taken = track.taking();
            let page = track.drag(input, now);
            (taken || track.taking(), page)
        };
        self.advance(tx);
        (taken, page)
    }

    fn focused(&self, slide: usize, inside: bool, tx: &mut Tx) {
        let state = &self.0;
        if inside {
            state.holding.set(Some(slide));
        } else if state.holding.get() == Some(slide) {
            state.holding.take();
        }
        tx.live_only();
    }

    /// A slide that took focus itself leaves the Tab order again.
    fn landed(&self, slide: usize, focused: bool, tx: &mut Tx) {
        if focused || self.0.landing.get() != Some(slide) {
            tx.live_only();
        } else {
            self.0.landing.take();
        }
    }
}

/// The bindings for one view.
#[must_use]
pub struct Shown<S> {
    carousel: Carousel,
    options: Options,
    send: Send<S>,
}

impl<S> Clone for Shown<S> {
    fn clone(&self) -> Self {
        Self {
            carousel: self.carousel.clone(),
            options: self.options,
            send: self.send.clone(),
        }
    }
}

impl<S: 'static> Shown<S> {
    /// Bind the element around the slides and their buttons. Give it an accessible name.
    /// Arrow keys turn pages from anywhere inside.
    pub fn region(&self, element: El) -> El {
        let (keys, hover, focus) = (self.clone(), self.carousel.clone(), self.carousel.clone());
        element
            .key(self.carousel.0.key.clone())
            .role("region")
            .role_description("carousel")
            .on_hover_change(move |_: &mut S, over, tx| {
                hover.hold(Hold::Hover, over, tx);
                tx.live_only();
            })
            .on_focus_within_change(move |_: &mut S, inside, tx| {
                if !(inside && tx.focus_visible() && focus.stop(tx)) {
                    tx.live_only();
                }
            })
            .on_key(move |s: &mut S, event, tx| keys.key(s, event, tx))
            .child(self.carousel.runner())
    }

    /// Bind the element that clips the slides and draw them with `slide`: a row, or a
    /// column with a height in a vertical carousel.
    ///
    /// Each slide sits in a row, so let it grow to fill its place. All of them are laid
    /// out, so the tallest one sets the height.
    pub fn viewport(&self, element: El, slide: impl FnMut(usize) -> El) -> El {
        let vertical = self.vertical();
        // Half a gap goes around each slide, and as much is cut off at both ends.
        let half = -self.options.gap / 2.0;
        let share = self.options.pages.slide_length(1.0, 0.0);
        let carousel = self.carousel.clone();
        let track = if vertical {
            col().my(half).min_h(0.0)
        } else {
            let way = if self.options.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            };
            row().mx(half).dir(way)
        };
        let track = track
            .grow(1.0)
            .min_w(0.0)
            .items_stretch()
            .on_layout_any(move |[_, _, width, height], tx| {
                let length = if vertical { height } else { width };
                carousel.0.step.set(length * share);
                carousel.0.track.borrow_mut().measure(length * share);
                carousel.place();
                tx.live_only();
            })
            .children(self.slides(slide));
        let element = if vertical {
            element.clip_y()
        } else {
            element.clip_x()
        };
        let (drags, wheels) = (self.clone(), self.clone());
        element
            .items_stretch()
            // A press on something in a slide stays a press until it moves along.
            .claims_drag_axis(!vertical)
            .on_drag(move |s: &mut S, drag: &mut Drag, tx| drags.dragged(s, drag, tx))
            .on_wheel(move |s: &mut S, event: WheelEvent, tx| wheels.wheel(s, &event, tx))
            .child(track)
    }

    /// Bind the button that goes back. Give it a key and an accessible name.
    pub fn previous(&self, element: El) -> El {
        self.step(element, Nav::Previous)
    }

    /// Bind the button that goes on. Give it a key and an accessible name.
    pub fn next(&self, element: El) -> El {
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

    /// Bind one dot for each page as a list of tabs with one Tab stop. Give `root` an
    /// accessible name.
    pub fn dots(&self, root: El, mut face: impl FnMut(bool) -> El) -> El {
        let Options { pages, page, .. } = self.options;
        let keys = (0..pages.count()).map(|page| Tab::new(self.carousel.dot_key(page)));
        let mut dots = Tabs::new(keys, Some(&self.carousel.dot_key(page)));
        dots.orientation = self.options.orientation;
        let root = tabs::list(root, &dots);
        root.children((0..pages.count()).map(|at| {
            let shown = self.clone();
            let dot = face(at == page).label(pages.describe(at));
            tabs::tab(dot, &dots, at, move |s, key, tx| {
                shown.ask(s, page_of(key), By::Dot, tx);
            })
        }))
    }

    /// Bind the button that stops and starts [`Options::autoplay`]. Give it a key, and a
    /// name that follows [`Carousel::is_playing`].
    pub fn play(&self, element: El) -> El {
        let carousel = self.carousel.clone();
        button::button(element, move |_: &mut S, tx| {
            let now = carousel.now(tx);
            if !carousel.stop(tx)
                && let Some((_, autoplay)) = carousel.0.autoplay.borrow_mut().as_mut()
            {
                autoplay.play(now);
            }
        })
    }

    fn vertical(&self) -> bool {
        self.options.orientation == Orientation::Vertical
    }

    /// At an end the button keeps its focus and says that it does nothing.
    fn step(&self, element: El, nav: Nav) -> El {
        let status = match self.options.pages.to(self.page(), nav) {
            Some(_) => Status::Enabled,
            None => Status::Unavailable,
        };
        let shown = self.clone();
        button::bind(element, status, move |s, tx| {
            shown.turn(s, nav, tx);
        })
    }

    fn slides(&self, mut slide: impl FnMut(usize) -> El) -> Vec<El> {
        let Options { pages, page, .. } = self.options;
        let (share, half) = (pages.slide_length(1.0, 0.0), self.options.gap / 2.0);
        let count = pages.slide_count();
        let landing = self.carousel.0.landing.get();
        let offsets = self.carousel.0.slides.borrow();
        offsets
            .iter()
            .enumerate()
            .map(|(at, offset)| {
                let element = if self.vertical() {
                    col().w_full().h_frac(share).py(half)
                } else {
                    // A row, so that a slide can grow without losing its own height.
                    row().w_frac(share).px(half).items_stretch()
                };
                let (within, itself) = (self.carousel.clone(), self.carousel.clone());
                let element = element
                    .key(self.carousel.slide_key(at))
                    .role("group")
                    .role_description("slide")
                    .label(format!("{} of {count}", at + 1))
                    .live_offset(offset)
                    .focusable(landing == Some(at))
                    .no_focus_ring()
                    .on_focus_within_change(move |_: &mut S, inside, tx| {
                        within.focused(at, inside, tx);
                    })
                    .on_focus_change(move |_: &mut S, focused, tx| {
                        itself.landed(at, focused, tx);
                    })
                    .child(slide(at));
                if pages.shows(page, at) {
                    element
                } else {
                    element.inert().a11y_hidden()
                }
            })
            .collect()
    }

    fn turn(&self, s: &mut S, nav: Nav, tx: &mut Tx) -> bool {
        let now = self.carousel.now(tx);
        let page = self.carousel.0.track.borrow_mut().turn(nav, now);
        if let Some(page) = page {
            self.ask(s, page, By::Person, tx);
        }
        page.is_some()
    }

    fn ask(&self, s: &mut S, page: usize, by: By, tx: &mut Tx) {
        self.carousel.asked(page, by, tx);
        (self.send)(s, page, tx);
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "leave unrelated Rune keys to the host"
    )]
    fn key(&self, s: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = event.mods;
        if mods.cmd || mods.ctrl || mods.alt || mods.logo || mods.shift {
            return false;
        }
        let arrow = |arrow: Arrow| {
            let arrow = arrow.inline(self.options.rtl && !self.vertical());
            Nav::arrow(arrow, self.options.orientation)
        };
        let nav = match event.key {
            Key::Left => arrow(Arrow::Left),
            Key::Right => arrow(Arrow::Right),
            Key::Up => arrow(Arrow::Up),
            Key::Down => arrow(Arrow::Down),
            Key::Home => Some(Nav::First),
            Key::End => Some(Nav::Last),
            _ => None,
        };
        nav.is_some_and(|nav| self.turn(s, nav, tx))
    }

    fn dragged(&self, s: &mut S, drag: &Drag, tx: &mut Tx) {
        let now = self.carousel.now(tx);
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
        self.carousel.hold(Hold::Aside, drag.phase != Phase::Up, tx);
        match self.carousel.drag(input, tx).1 {
            Some(page) => self.ask(s, page, By::Person, tx),
            None => tx.live_only(),
        }
    }

    fn wheel(&self, s: &mut S, event: &WheelEvent, tx: &mut Tx) -> bool {
        if !event.precise || event.momentum {
            return false;
        }
        let phase = match event.phase {
            GesturePhase::Began => Wheel::Began,
            GesturePhase::Moved => Wheel::Moved,
            GesturePhase::Ended => Wheel::Ended,
        };
        let input = if event.cancelled {
            swipe::Input::Cancel
        } else {
            swipe::Input::Wheel {
                dx: event.dx,
                dy: event.dy,
                phase,
                now: self.carousel.now(tx),
            }
        };
        let (taken, page) = self.carousel.drag(input, tx);
        match page {
            Some(page) => self.ask(s, page, By::Person, tx),
            None => tx.live_only(),
        }
        taken
    }
}

/// The page in the key of a dot. An arrow key reports the dot it moves to.
fn page_of(dot: &str) -> usize {
    let page = dot.rsplit('-').next();
    page.and_then(|page| page.parse().ok()).unwrap_or_default()
}
