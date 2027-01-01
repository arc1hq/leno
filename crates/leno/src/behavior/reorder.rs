// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/reorder.md")]

mod laid;
mod session;
#[cfg(test)]
mod tests;

pub use laid::*;
pub use session::*;

use super::drag::{Options, THRESHOLD};
use crate::{Point, Rect};

pub const DRAG_OPTIONS: Options = Options {
    threshold: THRESHOLD,
    lock_mouse: false,
    cancel_on_escape: true,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    #[default]
    Vertical,
    Horizontal,
    Grid {
        columns: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub index: usize,
    pub total: usize,
}

pub fn reorder_message<K>(message: &Message<K, Place>, label: &str) -> String {
    let Place { index, total } = message.place;
    message.format(label, &format!("position {} of {total}", index + 1), "at")
}

pub fn drop_index(middles: &[f32], pointer: f32, reversed: bool) -> usize {
    middles
        .iter()
        .filter(|&&mid| {
            if reversed {
                mid > pointer
            } else {
                mid < pointer
            }
        })
        .count()
}

pub fn grid_drop_index(rects: &[Rect], [x, y]: Point, reversed: bool) -> usize {
    rects
        .iter()
        .filter(|&&[left, top, width, height]| {
            let middle = left + width / 2.0;
            let passed = if reversed { x < middle } else { x > middle };
            y > top + height || (y >= top && passed)
        })
        .count()
}

pub fn columns_of(tops: &[f32]) -> usize {
    tops.iter()
        .take_while(|&&top| (top - tops[0]).abs() < 1.0)
        .count()
        .max(1)
}

pub fn moved_to<K: Clone + PartialEq>(order: &[K], keys: &[K], index: usize) -> Vec<K> {
    let (block, mut rest): (Vec<_>, Vec<_>) =
        order.iter().cloned().partition(|key| keys.contains(key));
    let to = index.min(rest.len());
    rest.splice(to..to, block);
    rest
}

pub(crate) fn before<K: PartialEq>(order: &[K], key: &K, keys: &[K]) -> usize {
    order
        .iter()
        .take_while(|k| *k != key)
        .filter(|k| !keys.contains(k))
        .count()
}

/// Where `keys`, what is left of a held block, go among the items that stay:
/// after the last one that was before the block.
pub(crate) fn anchor<K: PartialEq>(previous: &[K], held: &[K], now: &[K], keys: &[K]) -> usize {
    let rest = || now.iter().filter(|k| !keys.contains(k));
    previous
        .iter()
        .take_while(|k| Some(*k) != held.first())
        .filter_map(|k| rest().position(|other| other == k))
        .last()
        .map_or(0, |at| at + 1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub at: Point,
    pub rect: Rect,
}

impl Start {
    pub fn translation(self, point: Point, layout: Point) -> Point {
        [
            point[0] - self.at[0] - (layout[0] - self.rect[0]),
            point[1] - self.at[1] - (layout[1] - self.rect[1]),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Turn {
    travel: Point,
    forward: bool,
}

#[derive(Clone, Debug)]
pub struct List<K> {
    pub orientation: Orientation,
    pub disabled: Vec<K>,
    pub group: Vec<K>,
    turn: Option<Turn>,
}

pub type Reorder<K> = Moves<K, Vec<K>, List<K>>;
pub type ReorderOutcome<K> = Outcome<K, Vec<K>, Place>;

impl<K: Clone + PartialEq> Layout<K, Vec<K>> for List<K> {
    type Place = Place;

    fn pick(&mut self, order: &Vec<K>, key: &K) -> Option<(Vec<K>, Vec<K>)> {
        if !order.contains(key) || self.disabled.contains(key) {
            return None;
        }
        self.turn = None;
        let keys: Vec<_> = order
            .iter()
            .filter(|k| *k == key || (self.group.contains(k) && !self.disabled.contains(k)))
            .cloned()
            .collect();
        let value = moved_to(order, &keys, before(order, key, &keys));
        Some((keys, value))
    }

    fn rebase(&self, draft: &Draft<K, Vec<K>>, order: &Vec<K>) -> Option<(Vec<K>, Vec<K>)> {
        if !order.contains(&draft.key) {
            return None;
        }
        // An item that was disabled since stays behind. The held one is the host's to end.
        let goes = |key: &K| *key == draft.key || !self.disabled.contains(key);
        let keys: Vec<_> = order
            .iter()
            .filter(|k| draft.keys.contains(k) && goes(k))
            .cloned()
            .collect();
        let index = if draft.moved {
            anchor(&draft.value, &draft.keys, order, &keys)
        } else {
            before(order, &draft.key, &keys)
        };
        let value = moved_to(order, &keys, index);
        Some((keys, value))
    }

    fn locate(&self, _: &Vec<K>, draft: &Draft<K, Vec<K>>, shown: &Vec<K>) -> Place {
        Place {
            index: shown
                .iter()
                .position(|k| k == &draft.key)
                .unwrap_or_default(),
            total: shown.len(),
        }
    }

    fn step(&mut self, draft: &Draft<K, Vec<K>>, event: KeyEvent) -> Option<Vec<K>> {
        if event.modified {
            return None;
        }
        let index = before(&draft.value, &draft.key, &draft.keys);
        let end = draft.value.len() - draft.keys.len();
        let next = self.orientation.step(index, end, event)?;
        Some(moved_to(&draft.value, &draft.keys, next))
    }
}

impl<K: Clone + PartialEq> Reorder<K> {
    pub fn new(order: Vec<K>) -> Self {
        Self::start(
            order,
            List {
                orientation: Orientation::Vertical,
                disabled: Vec::new(),
                group: Vec::new(),
                turn: None,
            },
        )
    }

    pub fn order(&self) -> &[K] {
        self.shown()
    }

    pub fn move_to(&mut self, index: usize) -> ReorderOutcome<K> {
        let Some(draft) = self.draft() else {
            return Outcome::default();
        };
        self.update(moved_to(&draft.value, &draft.keys, index))
    }

    pub fn move_item(&self, key: &K, index: usize) -> ReorderOutcome<K> {
        self.imperative(
            key,
            moved_to(self.latest(), std::slice::from_ref(key), index),
        )
    }

    pub fn pointer_move(
        &mut self,
        start: Start,
        point: Point,
        scrolled: Point,
        rtl: bool,
        rect: impl Fn(&K) -> Option<Rect>,
    ) -> ReorderOutcome<K> {
        let Some(draft) = self.pointer() else {
            return Outcome::default();
        };
        let index = before(&draft.value, &draft.key, &draft.keys);
        let rects: Vec<_> = draft
            .value
            .iter()
            .filter(|k| !draft.keys.contains(k))
            .filter_map(rect)
            .collect();
        let orientation = self.options.orientation;
        let reversed = rtl && orientation != Orientation::Vertical;
        let next = orientation.index_at(start, point, index, &rects, reversed);
        if next == index {
            return Outcome::default();
        }
        let forward = next > index;
        let travel = [point[0] + scrolled[0], point[1] + scrolled[1]];
        if let Some(turn) = self.options.turn
            && turn.forward != forward
        {
            let dx = (travel[0] - turn.travel[0]) * if reversed { -1.0 } else { 1.0 };
            let dy = travel[1] - turn.travel[1];
            let along = match orientation {
                Orientation::Grid { .. } if dy.abs() >= start.rect[3] / 2.0 => dy,
                Orientation::Vertical => dy,
                Orientation::Horizontal | Orientation::Grid { .. } => dx,
            };
            if (if forward { along } else { -along }) <= THRESHOLD {
                return Outcome::default();
            }
        }
        self.options.turn = Some(Turn { travel, forward });
        self.move_to(next)
    }
}

impl Orientation {
    /// Where a key goes from `index` when `end` is the last place.
    fn step(self, index: usize, end: usize, event: KeyEvent) -> Option<usize> {
        Some(match (event.logical(), self) {
            (Key::Home, _) => 0,
            (Key::End, _) => end,
            (Key::Up, Self::Grid { columns }) => index.checked_sub(columns.max(1)).unwrap_or(index),
            (Key::Down, Self::Grid { columns }) => index
                .checked_add(columns.max(1))
                .filter(|i| *i <= end)
                .unwrap_or(index),
            (Key::Left, Self::Horizontal | Self::Grid { .. }) | (Key::Up, Self::Vertical) => {
                index.saturating_sub(1)
            }
            (Key::Right, Self::Horizontal | Self::Grid { .. }) | (Key::Down, Self::Vertical) => {
                (index + 1).min(end)
            }
            _ => return None,
        })
    }

    fn index_at(
        self,
        start: Start,
        [x, y]: Point,
        index: usize,
        rects: &[Rect],
        reversed: bool,
    ) -> usize {
        let vertical = self == Self::Vertical;
        let at = |x, y| match self {
            Self::Grid { .. } => grid_drop_index(rects, [x, y], reversed),
            Self::Vertical => rects
                .iter()
                .filter(|&&[_, top, _, height]| top + height / 2.0 < y)
                .count(),
            Self::Horizontal => rects
                .iter()
                .filter(|&&[left, _, width, _]| {
                    let middle = left + width / 2.0;
                    if reversed { middle > x } else { middle < x }
                })
                .count(),
        };
        let [left, top, width, height] = start.rect;
        let left = left + x - start.at[0];
        let top = top + y - start.at[1];
        let mid_x = left + width / 2.0;
        let mid_y = top + height / 2.0;
        let (a, b) = if vertical {
            (at(mid_x, top), at(mid_x, top + height))
        } else {
            (at(left, mid_y), at(left + width, mid_y))
        };
        let (back, ahead) = (a.min(b), a.max(b));
        match (ahead > index, back < index) {
            (true, true) => at(mid_x, mid_y),
            (true, false) => ahead,
            (false, true) => back,
            (false, false) => index,
        }
    }
}
