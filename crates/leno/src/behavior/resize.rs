// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/resize.md")]

#[cfg(test)]
mod tests;

pub use super::roving::{Arrow, Key, KeyEvent};
use super::{
    drag,
    movement::{Grid, Guide, spoken},
};
use crate::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    North,
    East,
    South,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
    Move,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Vertical,
    Horizontal,
    NorthEastSouthWest,
    NorthWestSouthEast,
    Move,
}

impl Handle {
    /// The eight around a box. Corners come last, so that they lie on the edges.
    pub const AROUND: [Self; 8] = [
        Self::North,
        Self::East,
        Self::South,
        Self::West,
        Self::NorthEast,
        Self::NorthWest,
        Self::SouthEast,
        Self::SouthWest,
    ];

    /// What people hear on the handle.
    pub fn label(self) -> &'static str {
        match self {
            Self::North => "Resize from the top edge",
            Self::East => "Resize from the right edge",
            Self::South => "Resize from the bottom edge",
            Self::West => "Resize from the left edge",
            Self::NorthEast => "Resize from the top right corner",
            Self::NorthWest => "Resize from the top left corner",
            Self::SouthEast => "Resize from the bottom right corner",
            Self::SouthWest => "Resize from the bottom left corner",
            Self::Move => "Move",
        }
    }

    /// Where the handle sits on a box.
    pub fn point(self, [x, y, w, h]: Rect) -> Point {
        let [horizontal, vertical] = self.axes();
        let along = |edge, start: f32, length: f32| match edge {
            Edge::Near => start,
            Edge::Middle => start + length / 2.0,
            Edge::Far => start + length,
        };
        [along(horizontal, x, w), along(vertical, y, h)]
    }

    /// The area that takes a press: a square on a corner, the whole length of an
    /// edge, or the box itself for a move. `reach` goes to both sides of the
    /// edge, and inward at most a quarter of the box.
    pub fn area(self, [x, y, w, h]: Rect, reach: f32) -> Rect {
        if self == Self::Move {
            return [x, y, w, h];
        }
        let [horizontal, vertical] = self.axes();
        let along = |edge, start: f32, length: f32| {
            let inner = reach.min(length / 4.0);
            match edge {
                Edge::Near => [start - reach, reach + inner],
                Edge::Middle => [start, length],
                Edge::Far => [start + length - inner, inner + reach],
            }
        };
        let [left, width] = along(horizontal, x, w);
        let [top, height] = along(vertical, y, h);
        [left, top, width, height]
    }

    pub fn cursor(self) -> Cursor {
        match self {
            Self::North | Self::South => Cursor::Vertical,
            Self::East | Self::West => Cursor::Horizontal,
            Self::NorthEast | Self::SouthWest => Cursor::NorthEastSouthWest,
            Self::NorthWest | Self::SouthEast => Cursor::NorthWestSouthEast,
            Self::Move => Cursor::Move,
        }
    }

    fn corner([dx, dy]: Point) -> Self {
        match (dx < 0.0, dy < 0.0) {
            (false, false) => Self::SouthEast,
            (true, false) => Self::SouthWest,
            (false, true) => Self::NorthEast,
            (true, true) => Self::NorthWest,
        }
    }

    fn axes(self) -> [Edge; 2] {
        use Edge::{Far, Middle, Near};
        match self {
            Self::North => [Middle, Near],
            Self::East => [Far, Middle],
            Self::South => [Middle, Far],
            Self::West => [Near, Middle],
            Self::NorthEast => [Far, Near],
            Self::NorthWest => [Near, Near],
            Self::SouthEast => [Far, Far],
            Self::SouthWest => [Near, Far],
            Self::Move => [Middle, Middle],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Near,
    Middle,
    Far,
}

#[derive(Clone, Copy, Debug)]
struct Axis {
    edge: Edge,
    origin: f32,
    length: f32,
    start: f32,
    end: f32,
    max: f32,
}

impl Axis {
    fn room(self) -> f32 {
        let room = match self.edge {
            Edge::Near => self.origin + self.length - self.start,
            Edge::Far => self.end - self.origin,
            Edge::Middle => {
                let center = self.origin + self.length / 2.0;
                2.0 * (center - self.start).min(self.end - center)
            }
        };
        self.max.min(room).max(0.0)
    }

    fn extent(self, delta: f32) -> f32 {
        match self.edge {
            Edge::Near => self.length - delta,
            Edge::Far => self.length + delta,
            Edge::Middle => self.length,
        }
    }

    fn position(self, extent: f32) -> f32 {
        match self.edge {
            Edge::Near => self.origin + self.length - extent,
            Edge::Middle => self.origin + (self.length - extent) / 2.0,
            Edge::Far => self.origin,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub bounds: Option<Rect>,
    pub min: Point,
    pub max: Point,
    pub aspect: Option<f32>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bounds: None,
            min: [1.0; 2],
            max: [f32::INFINITY; 2],
            aspect: None,
        }
    }
}

pub fn resize_box(from: Rect, handle: Handle, delta: Point, limits: Limits) -> Rect {
    let [left, top, right, bottom] = limits.bounds.map_or(
        [
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::INFINITY,
        ],
        |[x, y, w, h]| [x, y, x + w, y + h],
    );
    let [x, y, w, h] = from;
    if handle == Handle::Move {
        return [
            (x + delta[0]).max(left).min((right - w).max(left)),
            (y + delta[1]).max(top).min((bottom - h).max(top)),
            w,
            h,
        ];
    }
    let [horizontal, vertical] = handle.axes();
    let ax = Axis {
        edge: horizontal,
        origin: x,
        length: w,
        start: left,
        end: right,
        max: limits.max[0],
    };
    let ay = Axis {
        edge: vertical,
        origin: y,
        length: h,
        start: top,
        end: bottom,
        max: limits.max[1],
    };
    let mut width = ax.extent(delta[0]);
    let mut height = ay.extent(delta[1]);
    let [min_w, min_h] = limits.min.map(|n| n.max(0.0));
    if let Some(ratio) = limits.aspect.filter(|r| r.is_finite() && *r > 0.0) {
        let y_leads = if w > 0.0 && h > 0.0 {
            (height / h - 1.0).abs() > (width / w - 1.0).abs()
        } else {
            height * ratio > width
        };
        if horizontal == Edge::Middle || (vertical != Edge::Middle && y_leads) {
            width = height * ratio;
        }
        width = width
            .max(min_w)
            .max(min_h * ratio)
            .min(ax.room())
            .min(ay.room() * ratio);
        height = width / ratio;
    } else {
        width = width.max(min_w).min(ax.room().max(min_w));
        height = height.max(min_h).min(ay.room().max(min_h));
    }
    [ax.position(width), ay.position(height), width, height]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Drag,
    ResizeKey,
    Imperative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change<K> {
    pub key: K,
    pub handle: Handle,
    pub rect: Rect,
    pub reason: Reason,
}

impl<K> Change<K> {
    pub fn message(&self, label: &str) -> String {
        let [x, y, w, h] = self.rect.map(spoken);
        if self.handle == Handle::Move {
            format!("{label} moved to {x}, {y}.")
        } else {
            format!("{label} resized to {w} by {h}.")
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft<K> {
    pub key: K,
    pub handle: Handle,
    pub rect: Rect,
    pub guides: Vec<Guide>,
}

#[derive(Clone, Debug, PartialEq)]
struct Press<K> {
    key: K,
    from: Rect,
    origin: Point,
    handle: Option<Handle>,
    shift: bool,
    pushed: bool,
}

impl<K> Press<K> {
    fn limits(&self, mut limits: Limits) -> Limits {
        if self.shift && limits.aspect.is_none() {
            limits.aspect = Some(if self.handle.is_some() && self.from[3] > 0.0 {
                self.from[2] / self.from[3]
            } else {
                1.0
            });
        }
        limits
    }
}

fn snap_to_grid(rect: Rect, handle: Handle, grid: Grid, limits: Limits) -> Rect {
    let [x, y, w, h] = rect;
    let delta = if handle == Handle::Move {
        [grid.round(x) - x, grid.round(y) - y]
    } else {
        let [horizontal, vertical] = handle.axes();
        let adjust = |edge: Edge, length| match edge {
            Edge::Near => length - grid.round(length),
            Edge::Far => grid.round(length) - length,
            Edge::Middle => 0.0,
        };
        [adjust(horizontal, w), adjust(vertical, h)]
    };
    resize_box(rect, handle, delta, limits)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resize<K> {
    pub grid: Grid,
    pub limits: Limits,
    pub disabled: bool,
    press: Option<Press<K>>,
    draft: Option<Draft<K>>,
}

impl<K> Default for Resize<K> {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            limits: Limits::default(),
            disabled: false,
            press: None,
            draft: None,
        }
    }
}

impl<K: Clone + PartialEq> Resize<K> {
    pub fn draft(&self) -> Option<&Draft<K>> {
        self.draft.as_ref()
    }

    pub fn shown(&self, key: &K, current: Option<Rect>) -> Option<Rect> {
        self.draft()
            .filter(|d| &d.key == key)
            .map(|d| d.rect)
            .or(current)
    }

    pub fn resize_to(&self, key: K, current: Option<Rect>, rect: Rect) -> Option<Change<K>> {
        (current != Some(rect) && rect.iter().all(|n| n.is_finite())).then_some(Change {
            key,
            handle: Handle::SouthEast,
            rect,
            reason: Reason::Imperative,
        })
    }

    pub fn resize_by(&self, key: K, from: Rect, handle: Handle, delta: Point) -> Option<Change<K>> {
        if self.disabled {
            return None;
        }
        let rect = resize_box(from, handle, delta, self.limits);
        let mut proposal = self.resize_to(key, Some(from), rect)?;
        proposal.handle = handle;
        Some(proposal)
    }

    pub fn key(&self, key: K, from: Rect, handle: Handle, event: KeyEvent) -> Option<Change<K>> {
        if event.ignored() || event.modifiers.command {
            return None;
        }
        let input = event.key;
        let vertical = matches!(handle, Handle::North | Handle::South);
        let horizontal = matches!(handle, Handle::West | Handle::East);
        let delta = match input {
            Key::Other => return None,
            Key::Arrow(arrow) => {
                let d = self.grid.nudge(arrow, event.modifiers.shift);
                if (horizontal && d[1] != 0.0) || (vertical && d[0] != 0.0) {
                    return None;
                }
                d
            }
            Key::PageUp | Key::PageDown | Key::Home | Key::End => {
                if !vertical && !horizontal {
                    return None;
                }
                let direction = if matches!(handle, Handle::North | Handle::West) {
                    -1.0
                } else {
                    1.0
                };
                let page = if vertical {
                    -self.grid.by(true)
                } else {
                    direction * self.grid.by(true)
                };
                let by = match input {
                    Key::PageUp => page,
                    Key::PageDown => -page,
                    Key::Home => -direction * f32::INFINITY,
                    Key::End => direction * f32::INFINITY,
                    Key::Arrow(_) | Key::Other => return None,
                };
                if vertical { [0.0, by] } else { [by, 0.0] }
            }
        };
        let mut proposal = self.resize_by(key, from, handle, delta)?;
        proposal.reason = Reason::ResizeKey;
        Some(proposal)
    }

    pub fn begin(&mut self, key: K, from: Rect, handle: Handle, origin: Point) -> bool {
        self.start(Press {
            key,
            from,
            handle: Some(handle),
            shift: false,
            pushed: false,
            origin,
        })
    }

    pub fn draw(&mut self, key: K, at: Point, origin: Point) -> bool {
        self.start(Press {
            key,
            from: [at[0], at[1], 0.0, 0.0],
            handle: None,
            shift: false,
            pushed: false,
            origin,
        })
    }

    fn start(&mut self, press: Press<K>) -> bool {
        if self.disabled || self.press.is_some() {
            return false;
        }
        self.press = Some(press);
        true
    }

    pub fn update(&mut self, to: Point, shift: bool) -> bool {
        self.snap(to, shift, |_, _, rect| (rect, vec![]))
    }

    pub fn snap(
        &mut self,
        to: Point,
        shift: bool,
        snap: impl FnOnce(&K, Handle, Rect) -> (Rect, Vec<Guide>),
    ) -> bool {
        let Some(press) = &mut self.press else {
            return false;
        };
        if self.disabled
            || (self.draft.is_none() && !drag::threshold(press.origin, to, drag::THRESHOLD))
        {
            return false;
        }
        let delta = self.grid.delta(press.origin, to);
        let handle = press.handle.unwrap_or_else(|| Handle::corner(delta));
        press.shift = shift;
        let fitted = resize_box(press.from, handle, delta, press.limits(self.limits));
        let (rect, guides) = snap(&press.key, handle, fitted);
        self.draft = Some(Draft {
            key: press.key.clone(),
            handle,
            rect,
            guides,
        });
        true
    }

    /// Resize the draft by units of the box, for arrow keys that resize until
    /// [`finish`](Self::finish) keeps the box or [`cancel`](Self::cancel) puts it
    /// back. Start with [`begin`](Self::begin).
    pub fn push(&mut self, by: Point) -> bool {
        let Some(press) = self.press.as_mut().filter(|_| !self.disabled) else {
            return false;
        };
        let Some(handle) = press.handle else {
            return false;
        };
        let from = self.draft.as_ref().map_or(press.from, |draft| draft.rect);
        press.pushed = true;
        let limits = press.limits(self.limits);
        let rect = resize_box(from, handle, by, limits);
        self.draft = Some(Draft {
            key: press.key.clone(),
            handle,
            rect: snap_to_grid(rect, handle, self.grid, limits),
            guides: vec![],
        });
        true
    }

    /// Show the draft on the grid, where [`finish`](Self::finish) would leave
    /// it. Call it after [`update`](Self::update) when the grid is coarse enough
    /// to see.
    pub fn settle(&mut self) {
        if let (Some(press), Some(draft)) = (&self.press, &mut self.draft) {
            let limits = press.limits(self.limits);
            draft.rect = snap_to_grid(draft.rect, draft.handle, self.grid, limits);
        }
    }

    /// The content under the pointer moved by `by`, such as a view that pans
    /// during the drag. Call [`update`](Self::update) next.
    pub fn shift(&mut self, by: Point) {
        if let Some(press) = &mut self.press {
            press.origin = std::array::from_fn(|i| press.origin[i] + by[i]);
        }
    }

    /// Whether a box is held, even before it changed.
    pub fn active(&self) -> bool {
        self.press.is_some()
    }

    pub fn cancel(&mut self) {
        self.press = None;
        self.draft = None;
    }

    pub fn finish(&mut self) -> Option<Change<K>> {
        let press = self.press.take()?;
        let draft = self.draft.take()?;
        if self.disabled {
            return None;
        }
        let rect = snap_to_grid(
            draft.rect,
            draft.handle,
            self.grid,
            press.limits(self.limits),
        );
        let mut change = self.resize_to(draft.key, press.handle.map(|_| press.from), rect)?;
        change.reason = if press.pushed {
            Reason::ResizeKey
        } else {
            Reason::Drag
        };
        change.handle = draft.handle;
        Some(change)
    }
}
