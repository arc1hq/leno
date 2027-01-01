//! Drawing a move over a list that keeps the layout it had before the move.

use super::{KeyEvent, Orientation, Reorder, ReorderOutcome, Start, columns_of};
use crate::{Point, Rect};

/// One thing in a list. A disabled item stays in the list, but nobody can pick it up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item<K = String> {
    pub key: K,
    /// What announcements call it.
    pub label: String,
    pub disabled: bool,
}

impl<K> Item<K> {
    pub fn new(key: impl Into<K>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// How a pointer holds an item. Both points are in the space of the boxes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// The held point, from the top left of the item.
    pub at: Point,
    pub pointer: Point,
}

/// Sort an app's own items into an accepted order. Items that the order does
/// not name go last.
pub fn sort_to<T, K: PartialEq>(items: &mut [T], order: &[K], key: impl Fn(&T) -> &K) {
    items.sort_by_cached_key(|item| {
        let key = key(item);
        order.iter().position(|k| k == key).unwrap_or(order.len())
    });
}

impl Orientation {
    /// The box of each item, in the order of `laid`, once the list shows the
    /// order `shown`. Items in a line keep their sizes and the gaps between
    /// them. Items in a grid take the corner of their new cell.
    pub fn arranged<K: PartialEq>(self, laid: &[(K, Rect)], shown: &[K], rtl: bool) -> Vec<Rect> {
        let order: Vec<usize> = shown
            .iter()
            .filter_map(|key| laid.iter().position(|(k, _)| k == key))
            .collect();
        let mut boxes: Vec<Rect> = laid.iter().map(|(_, rect)| *rect).collect();
        if let Self::Grid { .. } = self {
            let mut cells = (0..laid.len()).filter(|at| order.contains(at));
            for &at in &order {
                if let Some(cell) = cells.next() {
                    let [x, y, ..] = laid[cell].1;
                    boxes[at][0] = if rtl {
                        x + laid[cell].1[2] - boxes[at][2]
                    } else {
                        x
                    };
                    boxes[at][1] = y;
                }
            }
            return boxes;
        }
        let axis = usize::from(self == Self::Vertical);
        let back = rtl && self == Self::Horizontal;
        let start = |[x, y, w, h]: Rect| {
            let (from, size) = ([x, y][axis], [w, h][axis]);
            if back { -from - size } else { from }
        };
        let size = |rect: Rect| rect[axis + 2];
        let Some((_, first)) = laid.first() else {
            return boxes;
        };
        let mut next = start(*first);
        for (place, &at) in order.iter().enumerate() {
            let rect = laid[at].1;
            boxes[at][axis] = if back { -next - size(rect) } else { next };
            next += size(rect);
            if let (Some((_, this)), Some((_, after))) = (laid.get(place), laid.get(place + 1)) {
                next += start(*after) - start(*this) - size(*this);
            }
        }
        boxes
    }

    /// The box of a held item. It stays inside the list, and in a line it
    /// moves only along that line.
    fn carried<K>(self, laid: &[(K, Rect)], rect: Rect, grip: Grip) -> Rect {
        let mut held = rect;
        for axis in 0..2 {
            let fixed = match self {
                Self::Vertical => axis == 0,
                Self::Horizontal => axis == 1,
                Self::Grid { .. } => false,
            };
            if fixed {
                continue;
            }
            let edge = |(_, r): &(K, Rect)| (r[axis], r[axis] + r[axis + 2]);
            let first = laid.iter().map(|r| edge(r).0).fold(f32::INFINITY, f32::min);
            let last = laid
                .iter()
                .map(|r| edge(r).1)
                .fold(f32::NEG_INFINITY, f32::max);
            let to = grip.pointer[axis] - grip.at[axis];
            held[axis] = to.min(last - rect[axis + 2]).max(first);
        }
        held
    }
}

impl<K: Clone + PartialEq> Reorder<K> {
    /// The item that a key goes to while nothing is picked up.
    pub fn neighbor(&self, key: &K, event: KeyEvent) -> Option<&K> {
        if event.modified || event.prevented || self.draft().is_some() {
            return None;
        }
        let order = self.order();
        let at = order.iter().position(|k| k == key)?;
        let last = order.len().checked_sub(1)?;
        order.get(self.options.orientation.step(at, last, event)?)
    }

    /// Count the columns of a grid from the boxes that it was laid out with.
    pub fn measure(&mut self, laid: &[(K, Rect)]) {
        if let Orientation::Grid { columns } = &mut self.options.orientation {
            let tops: Vec<_> = laid.iter().map(|(_, rect)| rect[1]).collect();
            *columns = columns_of(&tops);
        }
    }

    /// Move the dragged items to where the pointer holds them, in a list that
    /// stays laid out as `laid`. Draw them with [`offsets`](Self::offsets).
    pub fn carry(&mut self, laid: &[(K, Rect)], grip: Grip, rtl: bool) -> ReorderOutcome<K> {
        let Some(draft) = self.pointer() else {
            return ReorderOutcome::default();
        };
        let boxes = self.options.orientation.arranged(laid, &draft.value, rtl);
        let find = |key: &K| laid.iter().position(|(k, _)| k == key).map(|at| boxes[at]);
        let Some(rect) = find(&draft.key) else {
            return ReorderOutcome::default();
        };
        let start = Start {
            at: [rect[0] + grip.at[0], rect[1] + grip.at[1]],
            rect,
        };
        let keys: Vec<_> = laid.iter().map(|(key, _)| key.clone()).collect();
        self.pointer_move(start, grip.pointer, [0.0; 2], rtl, |key| {
            keys.iter().position(|k| k == key).map(|at| boxes[at])
        })
    }

    /// How far to draw each item of `laid` from its laid out place. Dragged
    /// items follow the `grip` and the others make room.
    pub fn offsets(&self, laid: &[(K, Rect)], grip: Option<Grip>, rtl: bool) -> Vec<Point> {
        let orientation = self.options.orientation;
        let boxes = orientation.arranged(laid, self.order(), rtl);
        let held = self.pointer().zip(grip).and_then(|(draft, grip)| {
            let at = laid.iter().position(|(key, _)| *key == draft.key)?;
            let [x, y, ..] = orientation.carried(laid, laid[at].1, grip);
            Some([x - boxes[at][0], y - boxes[at][1]])
        });
        laid.iter()
            .zip(boxes)
            .map(|((key, from), to)| {
                let [dx, dy] = held.filter(|_| self.moving(key)).unwrap_or_default();
                [to[0] - from[0] + dx, to[1] - from[1] + dy]
            })
            .collect()
    }
}
