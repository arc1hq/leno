// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/carousel.md")]
// Positions count slides, not pixels, so a resize never moves the carousel.
#![expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "slide counts are far below what f32 and i64 hold exactly"
)]

#[cfg(test)]
mod tests;

use crate::Ms;
use crate::behavior::auto_close::{self, AutoClose, Hold};
use crate::behavior::roving::{Nav, Orientation};
use crate::behavior::swipe::{self, Direction, FLICK, Release, Swipe};
use crate::util::gesture::{Spring, rubber_band};

/// Half a pixel from the end nobody sees the rest of the motion.
const ARRIVED: f32 = 0.5;

/// How slides divide into pages. A page is one viewport of slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pages {
    slides: usize,
    view: usize,
    looping: bool,
}

impl Pages {
    /// One slide in view at a time.
    pub fn new(slides: usize) -> Pages {
        Pages {
            slides,
            view: 1,
            looping: false,
        }
    }

    /// Shows `count` slides side by side.
    #[must_use]
    pub fn view(mut self, count: usize) -> Pages {
        self.view = count.max(1);
        self
    }

    /// The last page is followed by the first.
    #[must_use]
    pub fn looping(mut self, looping: bool) -> Pages {
        self.looping = looping;
        self
    }

    /// The number of slides.
    pub fn slide_count(self) -> usize {
        self.slides
    }

    /// The number of pages, at least one.
    pub fn count(self) -> usize {
        self.slides.div_ceil(self.view).max(1)
    }

    /// The first slide of a page. Without looping, the last page is filled with slides of
    /// the page before it, so no page has empty places.
    pub fn lead(self, page: usize) -> usize {
        let lead = page.min(self.count() - 1) * self.view;
        if self.wraps() {
            lead
        } else {
            lead.min(self.slides.saturating_sub(self.view))
        }
    }

    /// The slides of a page, in the order they are shown.
    pub fn slides(self, page: usize) -> impl Iterator<Item = usize> {
        let lead = self.lead(page);
        (0..self.view.min(self.slides)).map(move |at| (lead + at) % self.slides)
    }

    /// Whether a page shows this slide.
    pub fn shows(self, page: usize, slide: usize) -> bool {
        self.slides(page).any(|shown| shown == slide)
    }

    /// The first page that shows this slide.
    pub fn page_of(self, slide: usize) -> usize {
        (slide / self.view).min(self.count() - 1)
    }

    /// The page this navigation leads to, or `None` at an end.
    pub fn to(self, page: usize, nav: Nav) -> Option<usize> {
        let (index, count) = (page.min(self.count() - 1) as i64, self.count() as i64);
        let to = self.moved(index, nav)?;
        usize::try_from(to.rem_euclid(count)).ok()
    }

    /// Says in English which slides a page shows, like "Slide 2 of 5".
    pub fn describe(self, page: usize) -> String {
        let count = self.slides;
        let first = self.lead(page) + 1;
        match self.slides(page).last() {
            None => "No slides".to_owned(),
            Some(last) if last + 1 == first => format!("Slide {first} of {count}"),
            Some(last) if self.view == 2 => format!("Slides {first} and {} of {count}", last + 1),
            Some(last) => format!("Slides {first} to {} of {count}", last + 1),
        }
    }

    /// The length of a slide that lets a page fill the viewport, with a gap between slides.
    pub fn slide_length(self, viewport: f32, gap: f32) -> f32 {
        let view = self.view as f32;
        ((viewport - gap * (view - 1.0)) / view).max(0.0)
    }

    /// Where a slide goes, in slides from the start of the viewport, when the carousel
    /// is at `position`. Looping slides move to the side they are needed on.
    pub fn place(self, slide: usize, position: f32) -> f32 {
        let at = slide as f32 - position;
        if !self.wraps() {
            return at;
        }
        let round = self.slides as f32;
        let at = at.rem_euclid(round);
        if at > round - 1.0 { at - round } else { at }
    }

    fn wraps(self) -> bool {
        self.looping && self.slides > self.view
    }

    /// Looping pages go on without end in both directions: page `count` is the first again.
    fn moved(self, index: i64, nav: Nav) -> Option<i64> {
        let count = self.count() as i64;
        let first = index - index.rem_euclid(count);
        let to = match nav {
            Nav::Next | Nav::PageDown | Nav::NextGroup => index + 1,
            Nav::Previous | Nav::PageUp | Nav::PreviousGroup => index - 1,
            Nav::First => first,
            Nav::Last => first + count - 1,
        };
        (to != index && (self.wraps() || (0..count).contains(&to))).then_some(to)
    }

    fn page(self, index: i64) -> usize {
        usize::try_from(index.rem_euclid(self.count() as i64)).unwrap_or_default()
    }

    fn lead_at(self, index: i64) -> f32 {
        let round = index.div_euclid(self.count() as i64) * self.slides as i64;
        (round + self.lead(self.page(index)) as i64) as f32
    }

    /// Of these pages, the one that starts closest to `position`.
    fn closest(self, indexes: impl Iterator<Item = i64>, position: f32) -> Option<i64> {
        let distance = |index: &i64| (self.lead_at(*index) - position).abs();
        indexes.min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    fn nearest(self, position: f32) -> i64 {
        let count = self.count() as i64;
        let first = if self.wraps() {
            (position / self.slides as f32).floor() as i64 * count
        } else {
            0
        };
        let last = first + count - i64::from(!self.wraps());
        self.closest(first..=last, position).unwrap_or(first)
    }

    /// The occurrence of a page that is closest to `position`.
    fn occurrence(self, page: usize, position: f32) -> i64 {
        let page = page.min(self.count() - 1) as i64;
        if !self.wraps() {
            return page;
        }
        let count = self.count() as i64;
        let round = (position / self.slides as f32).floor() as i64;
        let around = (round - 1..=round + 1).map(|round| round * count + page);
        self.closest(around, position).unwrap_or(page)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Rest,
    /// A hand holds it, and took it at this position.
    Held {
        from: f32,
    },
    /// It springs to the page. The spring measures what is left.
    Settles {
        spring: Spring,
        since: Ms,
    },
}

/// Where the carousel is, under a hand or on its way to a page.
///
/// The app owns the page. [`Track::turn`] and [`Track::drag`] propose one and move towards
/// it, and [`Track::follow`] moves back when the app keeps the page it had.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pages: Pages,
    /// The page it is at or moves to, counted on without end while looping.
    index: i64,
    /// The page the app last had.
    page: usize,
    motion: Motion,
    swipe: Swipe,
    orientation: Orientation,
    rtl: bool,
    step: f32,
    settle: f64,
}

impl Track {
    pub fn new(pages: Pages, page: usize, orientation: Orientation) -> Track {
        let page = page.min(pages.count() - 1);
        let along = match orientation {
            Orientation::Horizontal => [Direction::Left, Direction::Right],
            Orientation::Vertical => [Direction::Up, Direction::Down],
        };
        Track {
            pages,
            index: page as i64,
            page,
            motion: Motion::Rest,
            swipe: Swipe::new(&along),
            orientation,
            rtl: false,
            step: 0.0,
            settle: 0.0,
        }
    }

    /// Slides of a horizontal carousel run from right to left.
    pub fn rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    /// The distance from one slide to the next in pixels: its length and the gap.
    /// Drags do nothing until it is known.
    pub fn measure(&mut self, step: f32) {
        self.step = step.max(0.0);
    }

    /// How long a page takes to settle. Zero jumps to it, for reduced motion.
    pub fn settle(&mut self, seconds: f64) {
        self.settle = seconds;
    }

    pub fn pages(&self) -> Pages {
        self.pages
    }

    /// The page it is at or moves to.
    pub fn page(&self) -> usize {
        self.pages.page(self.index)
    }

    /// Takes what the app shows now. Call it after each proposal and whenever the app draws:
    /// a page the app refused or changed by itself is moved to from here.
    pub fn follow(&mut self, pages: Pages, page: usize, now: Ms) {
        let page = page.min(pages.count() - 1);
        self.page = page;
        if pages != self.pages {
            self.pages = pages;
            self.index = page as i64;
            self.motion = Motion::Rest;
            self.swipe.on(swipe::Input::Cancel);
            return;
        }
        if self.page() == page || self.held() {
            return;
        }
        let index = pages.occurrence(page, self.position(now));
        self.glide(index, now);
    }

    /// Turns to another page and returns it. Further turns count from there, so quick
    /// presses add up. `None` at an end, or while a hand holds the carousel.
    pub fn turn(&mut self, nav: Nav, now: Ms) -> Option<usize> {
        if self.held() {
            return None;
        }
        let index = self.pages.moved(self.index, nav)?;
        self.glide(index, now);
        Some(self.page())
    }

    /// Follows a pointer or a trackpad, in pixels. Returns the page it was let go at when
    /// that differs from the one the app has. A flick turns one page.
    pub fn drag(&mut self, input: swipe::Input, now: Ms) -> Option<usize> {
        if self.pages.count() == 1 || self.step <= 0.0 {
            return None;
        }
        let (position, speed) = self.sample(now);
        let held = self.held();
        let release = self.swipe.on(input);
        let pressed = matches!(input, swipe::Input::Down { .. });
        if !held && (pressed || self.swipe.taking()) {
            self.motion = Motion::Held { from: position };
        }
        let release = release.filter(|_| held)?;
        let (index, speed) = match release {
            Release::Dismissed(direction, throw) => {
                let ahead = self.ahead(direction);
                let index = if throw.speed >= FLICK {
                    self.flicked(position, ahead)
                } else {
                    self.pages.nearest(position)
                };
                let speed = throw.speed / self.step;
                (index, if ahead { speed } else { -speed })
            }
            Release::Back if matches!(input, swipe::Input::Cancel) => (self.index, 0.0),
            Release::Back => (self.pages.nearest(position), speed),
        };
        self.launch(index, position, speed, now);
        (self.page() != self.page).then(|| self.page())
    }

    /// Whether a drag moves the carousel, so the press is no click and the trackpad
    /// scrolls nothing else.
    pub fn taking(&self) -> bool {
        self.swipe.taking()
    }

    /// Where it is, in slides. Give it to [`Pages::place`].
    pub fn position(&self, now: Ms) -> f32 {
        self.sample(now).0
    }

    /// Ends a motion that has arrived. Returns whether it still moves, so needs a new frame.
    pub fn tick(&mut self, now: Ms) -> bool {
        let Motion::Settles { spring, since } = self.motion else {
            return false;
        };
        let (left, speed) = spring.sample(elapsed(now, since));
        let near = f64::from(ARRIVED / self.step.max(1.0));
        // The speed it loses in a frame is less than what is left to go.
        if left.abs() > near || speed.abs() * 16.0 > near {
            return true;
        }
        self.arrive();
        false
    }

    /// When to send [`swipe::Input::Wake`]: a trackpad may never say that the fingers left.
    pub fn wake_at(&self) -> Option<Ms> {
        self.swipe.wake_at()
    }

    fn held(&self) -> bool {
        matches!(self.motion, Motion::Held { .. })
    }

    fn ahead(&self, direction: Direction) -> bool {
        match direction {
            Direction::Left => !self.rtl,
            Direction::Right => self.rtl,
            Direction::Up => true,
            Direction::Down => false,
        }
    }

    /// The position in slides and its speed in slides a second.
    fn sample(&self, now: Ms) -> (f32, f32) {
        let target = self.pages.lead_at(self.index);
        match self.motion {
            Motion::Rest => (target, 0.0),
            Motion::Settles { spring, since } => {
                let (left, speed) = spring.sample(elapsed(now, since));
                (target + left as f32, (speed * 1000.0) as f32)
            }
            Motion::Held { from } => {
                let [x, y] = self.swipe.offset();
                let moved = match self.orientation {
                    Orientation::Horizontal if self.rtl => x,
                    Orientation::Horizontal => -x,
                    Orientation::Vertical => -y,
                };
                (self.resisted(from + moved / self.step), 0.0)
            }
        }
    }

    /// Past the ends it follows the hand less and less.
    fn resisted(&self, position: f32) -> f32 {
        let end = self.pages.lead(self.pages.count() - 1) as f32;
        if self.pages.wraps() || (0.0..=end).contains(&position) {
            return position;
        }
        let bound = position.clamp(0.0, end);
        let over = position - bound;
        bound + rubber_band(over.abs(), self.pages.view as f32).copysign(over)
    }

    /// A flick goes to the page next to the one it started from, however fast it was.
    fn flicked(&self, position: f32, ahead: bool) -> i64 {
        let near = self.index - 1..=self.index + 1;
        let nearest = self.pages.nearest(position);
        let index = if ahead {
            let next = near.into_iter().find(|i| self.raw_lead(*i) > position);
            next.unwrap_or(self.index + 1).max(nearest)
        } else {
            let next = near.rev().find(|i| self.raw_lead(*i) < position);
            next.unwrap_or(self.index - 1).min(nearest)
        };
        if self.pages.wraps() {
            index
        } else {
            index.clamp(0, self.pages.count() as i64 - 1)
        }
    }

    /// Like `lead_at`, with pages beyond the ends out of reach.
    fn raw_lead(&self, index: i64) -> f32 {
        if self.pages.wraps() || (0..self.pages.count() as i64).contains(&index) {
            self.pages.lead_at(index)
        } else if index < 0 {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        }
    }

    fn glide(&mut self, index: i64, now: Ms) {
        let (position, speed) = self.sample(now);
        self.launch(index, position, speed, now);
    }

    fn launch(&mut self, index: i64, position: f32, speed: f32, now: Ms) {
        self.index = index;
        let left = f64::from(position - self.pages.lead_at(index));
        // No spring for a settle time of zero: it is there at once.
        match Spring::new(self.settle, 1.0, left, f64::from(speed) / 1000.0) {
            Some(spring) => self.motion = Motion::Settles { spring, since: now },
            None => self.arrive(),
        }
    }

    fn arrive(&mut self) {
        self.motion = Motion::Rest;
        self.index = self.page() as i64;
    }
}

fn elapsed(now: Ms, since: Ms) -> f64 {
    now.since(since).as_secs() * 1000.0
}

/// Turns pages by itself, and waits while someone looks closer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Autoplay {
    every: Ms,
    timer: AutoClose,
}

impl Autoplay {
    /// Stopped. Start it unless people asked for less motion.
    pub fn new(every: Ms) -> Autoplay {
        Autoplay {
            every,
            timer: AutoClose::new(),
        }
    }

    /// Whether it turns pages, also while something holds it. Show a pause button when it
    /// does and a play button when it does not.
    pub fn is_playing(&self) -> bool {
        self.timer.is_on()
    }

    /// Starts a full interval.
    pub fn play(&mut self, now: Ms) {
        let after = self.every;
        self.timer.on(auto_close::Input::Start { after }, now);
    }

    /// Stops until [`Autoplay::play`]. For the pause button, for keyboard focus that moves
    /// in, and for people who turn a page themselves.
    pub fn stop(&mut self, now: Ms) {
        self.timer.on(auto_close::Input::Stop, now);
    }

    /// Waits while the pointer rests on it or the window is in the background, and goes on
    /// with the time that was left.
    pub fn hold(&mut self, hold: Hold, on: bool, now: Ms) {
        self.timer.on(auto_close::Input::Hold(hold, on), now);
    }

    /// When to call [`Autoplay::due`].
    pub fn wake_at(&self) -> Option<Ms> {
        self.timer.wake_at()
    }

    /// Whether to turn the page now. The next interval starts with it.
    pub fn due(&mut self, now: Ms) -> bool {
        let due = !self.timer.on(auto_close::Input::Wake, now).is_empty();
        if due {
            self.play(now);
        }
        due
    }
}
