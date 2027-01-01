// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/auto-scroll.md")]

use crate::{Point, Rect};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inset {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scroller<K> {
    pub key: K,
    pub parent: Option<K>,
    pub bounds: Rect,
    pub inset: Inset,
    pub offset: Point,
    pub limit: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scroll<K> {
    pub key: K,
    pub by: Point,
    pub since_start: Point,
}

#[derive(Clone, Debug)]
pub struct AutoScroll<K> {
    pub edge: f32,
    pub speed: f32,
    point: Option<Point>,
    last: Option<K>,
    starts: Vec<(K, Point)>,
}

/// How near an edge scrolling starts.
pub(crate) const EDGE: f32 = 48.0;
/// The most that a frame scrolls.
pub(crate) const SPEED: f32 = 18.0;

impl<K> Default for AutoScroll<K> {
    fn default() -> Self {
        Self {
            edge: EDGE,
            speed: SPEED,
            point: None,
            last: None,
            starts: Vec::new(),
        }
    }
}

pub(crate) fn velocity(at: f32, start: f32, end: f32, edge: f32, speed: f32) -> f32 {
    let band = edge.min((end - start) / 3.0);
    if band <= 0.0 {
        return 0.0;
    }
    let distance = if at < start + band {
        at - start - band
    } else if at > end - band {
        at - end + band
    } else {
        0.0
    };
    speed * (distance / band).clamp(-1.0, 1.0)
}

impl<K: Clone + Eq> AutoScroll<K> {
    pub fn update(&mut self, point: Point) {
        self.point = Some(point);
    }

    pub fn stop(&mut self) {
        self.point = None;
        self.last = None;
        self.starts.clear();
    }

    pub fn tick(&mut self, hit: Option<&K>, scrollers: &[Scroller<K>]) -> Vec<Scroll<K>> {
        let Some(point) = self.point else {
            return Vec::new();
        };
        let find = |key: &K| scrollers.iter().find(|s| &s.key == key);
        let chain = |key: Option<&K>| {
            std::iter::successors(key.and_then(find), |s| s.parent.as_ref().and_then(find))
                .take(scrollers.len())
        };
        let mut first = hit.and_then(find);
        if let Some(last) = self.last.as_ref().and_then(find)
            && (hit.is_none() || chain(last.parent.as_ref()).any(|s| Some(&s.key) == hit))
        {
            first = Some(last);
        }
        self.last = first.map(|s| s.key.clone());
        let mut used = [false; 2];
        let mut effects = Vec::new();
        for target in chain(self.last.as_ref()) {
            let [x, y, width, height] = target.bounds;
            let inset = target.inset;
            let ranges = [
                (x, x + width, inset.left, inset.right),
                (y, y + height, inset.top, inset.bottom),
            ];
            let mut by = [0.0; 2];
            let mut after = target.offset;
            for axis in 0..2 {
                let (cross_min, cross_max, _, _) = ranges[1 - axis];
                if used[axis]
                    || !(cross_min..=cross_max).contains(&point[1 - axis])
                    || !target.limit[axis].is_finite()
                    || target.limit[axis] <= 0.0
                {
                    continue;
                }
                let (start, end, leading, trailing) = ranges[axis];
                let speed = velocity(
                    point[axis],
                    start + leading,
                    end - trailing,
                    self.edge,
                    self.speed,
                );
                let offset = target.offset[axis];
                after[axis] = (offset + speed).clamp(0.0, target.limit[axis]);
                by[axis] = after[axis] - offset;
                used[axis] = by[axis] != 0.0;
            }
            if by.iter().all(|&delta| delta == 0.0) {
                continue;
            }
            let start =
                if let Some((_, start)) = self.starts.iter().find(|(key, _)| *key == target.key) {
                    *start
                } else {
                    self.starts.push((target.key.clone(), target.offset));
                    target.offset
                };
            effects.push(Scroll {
                key: target.key.clone(),
                by,
                since_start: [after[0] - start[0], after[1] - start[1]],
            });
            if used == [true; 2] {
                break;
            }
        }
        effects
    }
}

/// The offset closest to `offset` at which a view of this size shows the
/// content between `from` and `to`. Of content that is longer, the start shows.
pub fn reveal(offset: f32, size: f32, [from, to]: [f32; 2]) -> f32 {
    offset.max(to - size).min(from).max(0.0)
}

#[cfg(test)]
mod tests;
