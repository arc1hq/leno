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
}

impl<K> Default for Movement<K> {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            origin: [0.0; 2],
            keys: vec![],
            draft: None,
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

impl<K: Clone + PartialEq> Movement<K> {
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

    pub fn cancel(&mut self) {
        self.draft = None;
        self.keys.clear();
    }

    pub fn finish(&mut self, items: &[Item<K>]) -> Option<Change<K>> {
        self.keys.clear();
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
