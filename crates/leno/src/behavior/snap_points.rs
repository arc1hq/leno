// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/snap-points.md")]

#[cfg(test)]
mod tests;

use super::{
    roving::{Arrow, Key},
    swipe::{self, Direction, Swipe},
};
use crate::{
    Ms, Side,
    util::gesture::{project_distance, resist, resist_slope, unresist},
};

/// How far a panel can be pulled past its largest or smallest stop.
pub const BAND: f32 = 24.0;
const STIFFNESS: f32 = 1.0;
const SAME: f32 = 1.0;
const BEYOND: f32 = 0.5;

/// A size at which a panel can rest, measured from the edge it comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapPoint {
    /// A share of the available space, from 0 to 1.
    Fraction(f32),
    Points(f32),
    /// As large as the content.
    Content,
}

/// The measurements that snap points depend on, along the panel's axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub available: f32,
    /// The size the panel takes by itself. Infinite while it is not measured,
    /// which leaves [`SnapPoint::Content`] out.
    pub content: f32,
    /// The largest size a stop can have, such as the available space less a gap
    /// that shows the page. Pass `content` too, with `min`, for a panel that
    /// should not outgrow its content.
    pub limit: f32,
}

impl SnapPoint {
    fn extent(self, room: Room) -> f32 {
        let extent = match self {
            SnapPoint::Fraction(share) => share * room.available,
            SnapPoint::Points(points) => points,
            SnapPoint::Content => room.content,
        };
        // `min` would turn an unusable point into the largest size.
        if extent.is_finite() {
            extent.min(room.limit)
        } else {
            f32::NAN
        }
    }
}

/// A snap point with its measured size.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub point: SnapPoint,
    pub extent: f32,
    /// Every snap point that came out at this size.
    points: Vec<SnapPoint>,
}

/// The stops of a panel, from small to large.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stops(Vec<Stop>);

/// A move from one stop to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To the next larger stop, and from the largest to the smallest. This is
    /// what pressing a handle does.
    Cycle,
    Expand,
    Collapse,
    First,
    Last,
}

impl Step {
    /// What a key does on the handle of a panel at `side`.
    pub fn from_key(key: Key, side: Side) -> Option<Self> {
        let arrow = match key {
            Key::Home => return Some(Step::First),
            Key::End => return Some(Step::Last),
            Key::Arrow(arrow) => arrow,
            Key::PageUp | Key::PageDown | Key::Other => return None,
        };
        match (side, arrow) {
            (Side::Bottom, Arrow::Up)
            | (Side::Top, Arrow::Down)
            | (Side::Left, Arrow::Right)
            | (Side::Right, Arrow::Left) => Some(Step::Expand),
            (Side::Bottom, Arrow::Down)
            | (Side::Top, Arrow::Up)
            | (Side::Left, Arrow::Left)
            | (Side::Right, Arrow::Right) => Some(Step::Collapse),
            (Side::Top | Side::Bottom, Arrow::Left | Arrow::Right)
            | (Side::Left | Side::Right, Arrow::Up | Arrow::Down) => None,
        }
    }
}

impl Stops {
    /// Measure snap points. Points less than a unit apart become one stop, named
    /// by the one written last. Points without a size are left out.
    pub fn measure(points: &[SnapPoint], room: Room) -> Self {
        let mut measured: Vec<_> = points
            .iter()
            .map(|point| (*point, point.extent(room)))
            .enumerate()
            .filter(|(_, (_, extent))| *extent > 0.0 && extent.is_finite())
            .collect();
        measured.sort_by(|(_, (_, a)), (_, (_, b))| a.total_cmp(b));
        let mut stops = Vec::<(usize, Stop)>::new();
        for (index, (point, extent)) in measured {
            if let Some((named_by, stop)) = stops.last_mut()
                && extent - stop.extent < SAME
            {
                stop.extent = extent;
                stop.points.push(point);
                if index > *named_by {
                    *named_by = index;
                    stop.point = point;
                }
                continue;
            }
            let points = vec![point];
            stops.push((
                index,
                Stop {
                    point,
                    extent,
                    points,
                },
            ));
        }
        Self(stops.into_iter().map(|(_, stop)| stop).collect())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Stop> {
        self.0.iter()
    }

    pub fn get(&self, index: usize) -> Option<&Stop> {
        self.0.get(index)
    }

    /// The stop for a snap point, also when it shares the stop with others.
    pub fn find(&self, point: SnapPoint) -> Option<usize> {
        self.0.iter().position(|stop| stop.points.contains(&point))
    }

    /// The stop to move to from `at`. Stays at the ends, except for `Cycle`.
    pub fn step(&self, at: usize, step: Step) -> Option<usize> {
        let last = self.len().checked_sub(1)?;
        Some(match step {
            Step::Cycle if at >= last => 0,
            Step::Cycle | Step::Expand => last.min(at.saturating_add(1)),
            Step::Collapse => last.min(at.saturating_sub(1)),
            Step::First => 0,
            Step::Last => last,
        })
    }

    /// The stop closest to a size, for a panel whose snap point is gone.
    pub fn nearest(&self, extent: f32) -> Option<usize> {
        let near = |(_, a): &(usize, &Stop), (_, b): &(usize, &Stop)| {
            let (a, b) = ((a.extent - extent).abs(), (b.extent - extent).abs());
            a.total_cmp(&b)
        };
        self.0.iter().enumerate().min_by(near).map(|(at, _)| at)
    }

    /// How dark the backdrop is behind a panel that shows `extent`, from 0 to 1.
    /// It reaches 1 at the smallest stop. With `clear`, the largest stop that
    /// keeps the page usable, it starts there and reaches 1 at the next one.
    pub fn shade(&self, extent: f32, clear: Option<usize>) -> f32 {
        let size = |at: usize| self.get(at).map(|stop| stop.extent);
        let (from, to) = match clear {
            Some(at) => (size(at), at.checked_add(1).and_then(size)),
            None => (Some(0.0), size(0)),
        };
        match (from, to) {
            (Some(from), Some(to)) => ((extent - from) / (to - from)).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    fn ends(&self) -> Option<(f32, f32)> {
        Some((self.0.first()?.extent, self.0.last()?.extent))
    }
}

impl<'a> IntoIterator for &'a Stops {
    type Item = &'a Stop;
    type IntoIter = std::slice::Iter<'a, Stop>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Where something released in motion comes to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fling {
    /// The share of its speed that it keeps each millisecond.
    pub rate: f32,
    /// Below this speed, in units per second, the nearest place wins.
    pub min_speed: f32,
    /// Whether it can pass a place on its way.
    pub skips: bool,
}

impl Default for Fling {
    fn default() -> Self {
        Self {
            rate: 0.99,
            min_speed: swipe::FLICK,
            skips: true,
        }
    }
}

impl Fling {
    /// The index in `places`, which ascend, on which a release at `from` lands.
    /// A fling moves on by at least one place. `None` only without places.
    pub fn land(self, places: &[f32], from: f32, speed: f32) -> Option<usize> {
        let nearest = |to: f32| {
            let near = |(_, a): &(usize, &f32), (_, b): &(usize, &f32)| {
                (**a - to).abs().total_cmp(&(**b - to).abs())
            };
            places.iter().enumerate().min_by(near).map(|(at, _)| at)
        };
        if speed.abs() < self.min_speed || !speed.is_finite() {
            return nearest(from);
        }
        let growing = speed > 0.0;
        let next = if growing {
            places.iter().position(|place| *place > from + BEYOND)
        } else {
            places.iter().rposition(|place| *place < from - BEYOND)
        };
        let travel = project_distance(speed / 1000.0, self.rate).unwrap_or(0.0);
        let target = nearest(from + travel)?;
        Some(match next {
            None => target,
            Some(next) if !self.skips => next,
            Some(next) if growing => target.max(next),
            Some(next) => target.min(next),
        })
    }
}

/// Where a panel goes after a drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Settle on this stop.
    Stop(usize),
    Close,
    /// The drag asked to close a panel that cannot. Settle on the smallest stop.
    Refused,
    /// A press without a drag, or a canceled drag. Go on to where the panel was.
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    pub landing: Landing,
    /// Units per second on screen, positive while the panel grows. Start the
    /// spring with it.
    pub speed: f32,
}

/// One drag of a panel between its stops. Pass it the same inputs as a
/// [`Swipe`], which decides when the drag starts and along which axis.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapDrag {
    swipe: Swipe,
    side: Side,
    stops: Stops,
    closable: bool,
    fling: Fling,
    /// The size when the drag began, before the band.
    from: f32,
}

impl SnapDrag {
    /// Take hold of a panel at `side` while it shows `shown` units of itself,
    /// which may be in the middle of a motion.
    pub fn new(side: Side, stops: Stops, shown: f32) -> Self {
        let out = Direction::from(side);
        let back = match out {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        };
        let shown = shown.max(0.0);
        let drag = Self {
            swipe: Swipe::new(&[out, back]).threshold(0.0),
            side,
            stops,
            closable: true,
            fling: Fling::default(),
            from: shown,
        };
        Self {
            from: drag.unband(shown),
            ..drag
        }
    }

    /// Whether the drag can close the panel.
    #[must_use]
    pub fn closable(mut self, closable: bool) -> Self {
        let shown = self.band(self.from);
        self.closable = closable;
        self.from = self.unband(shown);
        self
    }

    #[must_use]
    pub fn fling(mut self, fling: Fling) -> Self {
        self.fling = fling;
        self
    }

    /// Use new stops, when the window or the content changes size during a drag.
    pub fn set_stops(&mut self, stops: Stops) {
        self.stops = stops;
    }

    pub fn taking(&self) -> bool {
        self.swipe.taking()
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.swipe.wake_at()
    }

    /// How much of the panel to show now.
    pub fn extent(&self) -> f32 {
        self.band(self.raw())
    }

    fn raw(&self) -> f32 {
        let [dx, dy] = self.swipe.offset();
        let [x, y] = self.side.toward();
        self.from - dx * x - dy * y
    }

    /// The smallest size without resistance, and the largest.
    fn free(&self) -> (f32, f32) {
        let (smallest, largest) = self.stops.ends().unwrap_or((self.from, self.from));
        (if self.closable { 0.0 } else { smallest }, largest)
    }

    fn band(&self, raw: f32) -> f32 {
        let (least, most) = self.free();
        let over = resist(raw - most, BAND, STIFFNESS);
        let under = resist(least - raw, BAND, STIFFNESS);
        if self.closable {
            raw.clamp(0.0, most) + over
        } else {
            raw.clamp(least, most) + over - under
        }
    }

    fn unband(&self, shown: f32) -> f32 {
        let (least, most) = self.free();
        let over = unresist(shown - most, BAND, STIFFNESS);
        let under = unresist(least - shown, BAND, STIFFNESS);
        shown.clamp(least, most) + over - under
    }

    fn slope(&self, raw: f32) -> f32 {
        let (least, most) = self.free();
        resist_slope((raw - most).max(least - raw), BAND, STIFFNESS)
    }

    /// Returns where to go once the drag ends.
    pub fn on(&mut self, input: swipe::Input) -> Option<Release> {
        let raw = self.raw();
        let swipe::Release::Dismissed(toward, throw) = self.swipe.on(input)? else {
            return Some(Release {
                landing: Landing::Stay,
                speed: 0.0,
            });
        };
        let speed = if toward == Direction::from(self.side) {
            -throw.speed
        } else {
            throw.speed
        };
        let shown = self.band(raw);
        let shown_speed = speed * self.slope(raw);
        let places: Vec<f32> = std::iter::once(0.0)
            .chain(self.stops.iter().map(|stop| stop.extent))
            .collect();
        let stop = |from, speed| {
            let place = self.fling.land(&places, from, speed)?;
            place.checked_sub(1)
        };
        // The band hides how far the pointer went, so a wish to close is judged
        // by the pointer.
        let landing = match stop(shown, shown_speed) {
            _ if self.stops.is_empty() => Landing::Stay,
            _ if !self.closable && stop(raw, speed).is_none() => Landing::Refused,
            Some(at) => Landing::Stop(at),
            None if self.closable => Landing::Close,
            None => Landing::Stop(0),
        };
        Some(Release {
            landing,
            speed: shown_speed,
        })
    }
}
