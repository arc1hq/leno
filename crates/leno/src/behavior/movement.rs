// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/movement.md")]

#[cfg(test)]
mod tests;

use super::drag;
pub use super::roving::{Arrow, Key, KeyEvent};
use crate::{Point, Rect};

pub type Guide = [Point; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub step: f32,
    pub large_step: Option<f32>,
    pub scale: f32,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            step: 1.0,
            large_step: None,
            scale: 1.0,
        }
    }
}

fn positive(n: f32) -> Option<f32> {
    (n.is_finite() && n > 0.0).then_some(n)
}

impl Grid {
    pub fn round(self, value: f32) -> f32 {
        let step = positive(self.step).unwrap_or(1.0);
        let scaled = value / step;
        let lo = scaled.floor();
        (lo + if scaled - lo >= 0.5 { 1.0 } else { 0.0 }) * step
    }

    pub fn by(self, large: bool) -> f32 {
        let step = positive(self.step).unwrap_or(1.0);
        if large {
            self.large_step.and_then(positive).unwrap_or(step * 10.0)
        } else {
            step
        }
    }

    pub fn delta(self, from: Point, to: Point) -> Point {
        let scale = positive(self.scale).unwrap_or(1.0);
        [(to[0] - from[0]) / scale, (to[1] - from[1]) / scale]
    }

    pub fn nudge(self, arrow: Arrow, large: bool) -> Point {
        let by = self.by(large);
        match arrow {
            Arrow::Left => [-by, 0.0],
            Arrow::Right => [by, 0.0],
            Arrow::Up => [0.0, -by],
            Arrow::Down => [0.0, by],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item<K> {
    pub key: K,
    pub position: Point,
    pub bounds: Option<Rect>,
    pub enabled: bool,
}

impl<K> Item<K> {
    pub fn new(key: K, position: Point) -> Self {
        Self {
            key,
            position,
            bounds: None,
            enabled: true,
        }
    }

    fn place(&self, offset: Point, grid: Grid) -> Point {
        let mut point = [
            grid.round(self.position[0] + offset[0]),
            grid.round(self.position[1] + offset[1]),
        ];
        if let Some([x, y, w, h]) = self.bounds {
            point[0] = point[0].max(x).min(x + w.max(0.0));
            point[1] = point[1].max(y).min(y + h.max(0.0));
        }
        point
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Imperative,
    MoveKey,
    Drag,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change<K> {
    pub positions: Vec<(K, Point)>,
    pub reason: Reason,
}

impl<K> Change<K> {
    pub fn message(&self, label: &str) -> Option<String> {
        let (_, [x, y]) = self.positions.first()?;
        let count = self.positions.len();
        let subject = if count > 1 {
            format!("{count} items")
        } else {
            label.to_owned()
        };
        let [x, y] = [x, y].map(|n| spoken(*n));
        Some(format!("{subject} moved to {x}, {y}."))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft<K> {
    pub keys: Vec<K>,
    pub offset: Point,
    pub guides: Vec<Guide>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Movement<K> {
    pub grid: Grid,
    origin: Point,
    keys: Vec<K>,
    draft: Option<Draft<K>>,
    pushed: bool,
}

impl<K> Default for Movement<K> {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            origin: [0.0; 2],
            keys: vec![],
            draft: None,
            pushed: false,
        }
    }
}

fn proposed<'a, K: Clone + 'a>(
    items: impl IntoIterator<Item = &'a Item<K>>,
    offset: Point,
    grid: Grid,
    reason: Reason,
) -> Option<Change<K>> {
    let mut changed = false;
    let positions = items
        .into_iter()
        .filter(|i| i.enabled)
        .map(|item| {
            let next = item.place(offset, grid);
            changed |= !next.eq(&item.position);
            (item.key.clone(), next)
        })
        .collect();
    changed.then_some(Change { positions, reason })
}

pub fn move_by<K: Clone>(items: &[Item<K>], offset: Point) -> Option<Change<K>> {
    proposed(items, offset, Grid::default(), Reason::Imperative)
}

pub fn move_to<K: Clone>(item: &Item<K>, at: Point) -> Option<Change<K>> {
    move_by(
        std::slice::from_ref(item),
        [at[0] - item.position[0], at[1] - item.position[1]],
    )
}

/// The smallest box around two others.
pub(crate) fn union(one: Rect, two: Rect) -> Rect {
    let start: Point = std::array::from_fn(|i| one[i].min(two[i]));
    let size: Point =
        std::array::from_fn(|i| (one[i] + one[i + 2]).max(two[i] + two[i + 2]) - start[i]);
    [start[0], start[1], size[0], size[1]]
}

/// At most one decimal, for speech.
pub(crate) fn spoken(n: f32) -> f32 {
    (n * 10.0).round() / 10.0 + 0.0
}

fn clamp(at: f32, start: f32, length: f32) -> f32 {
    at.max(start).min(start + length.max(0.0))
}

/// Turn `offset` into one that every enabled item can move by. The first lands
/// on the grid, and the group stops where any of them meets its bounds. An item
/// that starts outside its bounds can only come closer.
pub fn together<'a, K: 'a>(
    items: impl IntoIterator<Item = &'a Item<K>>,
    offset: Point,
    grid: Grid,
) -> Point {
    let mut moved = offset;
    let mut first = true;
    for item in items.into_iter().filter(|item| item.enabled) {
        let at = item.position;
        if std::mem::take(&mut first) {
            moved = std::array::from_fn(|i| {
                if offset[i] == 0.0 {
                    0.0
                } else {
                    grid.round(at[i] + offset[i]) - at[i]
                }
            });
        }
        if let Some([x, y, w, h]) = item.bounds {
            for (i, (start, length)) in [(x, w), (y, h)].into_iter().enumerate() {
                let room = clamp(at[i] + moved[i], start, length) - at[i];
                if room * moved[i] <= 0.0 {
                    moved[i] = 0.0;
                } else if room.abs() < moved[i].abs() {
                    moved[i] = room;
                }
            }
        }
    }
    moved
}

/// The correction that lines `rect` up with the edges or center of another
/// rectangle at most `within` away, and the guides to draw once it is applied.
/// Each axis lines up on its own.
pub fn align(
    rect: Rect,
    others: impl IntoIterator<Item = Rect>,
    within: f32,
) -> (Point, Vec<Guide>) {
    let others: Vec<Rect> = others.into_iter().collect();
    let lines = |rect: &Rect, axis: usize| {
        let (start, length) = (rect[axis], rect[axis + 2]);
        [start, start + length / 2.0, start + length]
    };
    let mut by = [0.0; 2];
    for (axis, by) in by.iter_mut().enumerate() {
        let gaps = others.iter().flat_map(|other| {
            let other = lines(other, axis);
            let own = lines(&rect, axis);
            other
                .into_iter()
                .flat_map(move |to| own.map(|from| to - from))
        });
        *by = gaps
            .filter(|gap| gap.abs() <= within)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or_default();
    }
    let rect = [rect[0] + by[0], rect[1] + by[1], rect[2], rect[3]];
    let mut guides = Vec::new();
    for axis in 0..2 {
        let across = 1 - axis;
        for line in lines(&rect, axis) {
            let touching = others.iter().filter(|other| {
                let close = |at: f32| (at - line).abs() < 0.01;
                within > 0.0 && lines(other, axis).into_iter().any(close)
            });
            let ends = touching.fold(None, |ends: Option<[f32; 2]>, other| {
                let [low, high] = ends.unwrap_or([rect[across], rect[across] + rect[across + 2]]);
                let end = other[across] + other[across + 2];
                Some([low.min(other[across]), high.max(end)])
            });
            if let Some(ends) = ends {
                guides.push(ends.map(|end| if axis == 0 { [line, end] } else { [end, line] }));
            }
        }
    }
    (by, guides)
}

/// Where items that are held at `offset` land: [`together`] on the grid, then
/// [`align`]ed with the others unless that leaves their bounds. `held` has the
/// rectangles of the items before they moved.
pub fn land<K>(
    items: &[Item<K>],
    held: impl IntoIterator<Item = Rect>,
    others: impl IntoIterator<Item = Rect>,
    offset: Point,
    grid: Grid,
    within: f32,
) -> (Point, Vec<Guide>) {
    let offset = together(items, offset, grid);
    let whole = held.into_iter().reduce(union);
    let Some([x, y, w, h]) = whole.filter(|_| within > 0.0) else {
        return (offset, Vec::new());
    };
    let (by, guides) = align([x + offset[0], y + offset[1], w, h], others, within);
    let aligned = [offset[0] + by[0], offset[1] + by[1]];
    let fits = |item: &Item<K>| {
        item.bounds.is_none_or(|bounds| {
            (0..2).all(|i| {
                let at = item.position[i] + aligned[i];
                at >= bounds[i] && at <= bounds[i] + bounds[i + 2].max(0.0)
            })
        })
    };
    if items.iter().filter(|item| item.enabled).all(fits) {
        (aligned, guides)
    } else {
        (offset, Vec::new())
    }
}

impl<K: Clone + PartialEq> Movement<K> {
    /// Move the draft by units of the positions, for arrow keys that move
    /// items until [`release`](Self::release) keeps them or [`cancel`](Self::cancel)
    /// puts them back. Start with [`begin`](Self::begin).
    pub fn push(&mut self, by: Point) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        let draft = self.draft.get_or_insert_with(|| Draft {
            keys: self.keys.clone(),
            offset: [0.0; 2],
            guides: vec![],
        });
        draft.offset = [draft.offset[0] + by[0], draft.offset[1] + by[1]];
        draft.guides.clear();
        self.pushed = true;
        true
    }

    /// Like [`finish`](Self::finish), but every item moves by exactly the
    /// offset on screen. A group keeps its shape, and an aligned item stays on
    /// its guide. Bound the offset with [`together`] while it changes.
    pub fn release(&mut self, items: &[Item<K>]) -> Option<Change<K>> {
        self.keys.clear();
        let reason = if std::mem::take(&mut self.pushed) {
            Reason::MoveKey
        } else {
            Reason::Drag
        };
        let Draft { keys, offset, .. } = self.draft.take()?;
        let positions: Vec<_> = keys
            .iter()
            .filter_map(|key| items.iter().find(|item| &item.key == key && item.enabled))
            .map(|Item { key, position, .. }| {
                let [x, y] = *position;
                (key.clone(), [x + offset[0], y + offset[1]])
            })
            .collect();
        (!offset.eq(&[0.0; 2]) && !positions.is_empty()).then_some(Change { positions, reason })
    }

    pub fn key(&self, items: &[Item<K>], event: KeyEvent) -> Option<Change<K>> {
        let Key::Arrow(arrow) = event.key else {
            return None;
        };
        if event.prevented || !event.modifiers.alt {
            return None;
        }
        proposed(
            items,
            self.grid.nudge(arrow, event.modifiers.shift),
            self.grid,
            Reason::MoveKey,
        )
    }

    pub fn begin(&mut self, origin: Point, items: &[Item<K>]) -> bool {
        if !self.keys.is_empty() {
            return false;
        }
        self.keys = items
            .iter()
            .filter(|i| i.enabled)
            .map(|i| i.key.clone())
            .collect();
        self.origin = origin;
        !self.keys.is_empty()
    }

    pub fn draft(&self) -> Option<&Draft<K>> {
        self.draft.as_ref()
    }

    pub fn offset(&self, key: &K) -> Option<Point> {
        self.draft()
            .filter(|d| d.keys.contains(key))
            .map(|d| d.offset)
    }

    pub fn update(&mut self, to: Point) -> bool {
        self.snap(to, |_, delta| (delta, vec![]))
    }

    pub fn snap(
        &mut self,
        to: Point,
        snap: impl FnOnce(&[K], Point) -> (Point, Vec<Guide>),
    ) -> bool {
        if self.keys.is_empty()
            || (self.draft.is_none() && !drag::threshold(self.origin, to, drag::THRESHOLD))
        {
            return false;
        }
        let (offset, guides) = snap(&self.keys, self.grid.delta(self.origin, to));
        let draft = self.draft.get_or_insert_with(|| Draft {
            keys: self.keys.clone(),
            offset,
            guides: vec![],
        });
        draft.offset = offset;
        draft.guides = guides;
        true
    }

    /// The content under the pointer moved by `by`, such as a view that pans
    /// during the drag. Call [`snap`](Self::snap) or [`update`](Self::update) next.
    pub fn shift(&mut self, by: Point) {
        self.origin = std::array::from_fn(|i| self.origin[i] + by[i]);
    }

    /// Whether items are held, even before they moved.
    pub fn active(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn cancel(&mut self) {
        self.draft = None;
        self.keys.clear();
        self.pushed = false;
    }

    pub fn finish(&mut self, items: &[Item<K>]) -> Option<Change<K>> {
        self.keys.clear();
        self.pushed = false;
        let draft = self.draft.take()?;
        if draft.offset.eq(&[0.0; 2]) {
            return None;
        }
        let current = draft
            .keys
            .iter()
            .filter_map(|k| items.iter().find(|i| &i.key == k));
        proposed(current, draft.offset, self.grid, Reason::Drag)
    }
}
