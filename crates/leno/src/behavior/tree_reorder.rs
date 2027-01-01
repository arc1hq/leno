// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/tree-reorder.md")]

mod target;
#[cfg(test)]
mod tests;

pub use target::*;

use super::reorder::{Draft, Key, KeyEvent, Layout, Message, Moves, Outcome, drop_index};
use crate::{Point, Rect};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<K> {
    pub key: K,
    pub depth: usize,
}

impl<K> Row<K> {
    pub fn new(key: K, depth: usize) -> Self {
        Self { key, depth }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place<K> {
    pub parent: Option<K>,
    pub index: usize,
    pub total: usize,
    pub level: usize,
}

pub fn tree_reorder_message<K>(
    message: &Message<K, Place<K>>,
    label: &str,
    parent_label: Option<&str>,
) -> String {
    let place = &message.place;
    let parent = parent_label
        .filter(|name| !name.is_empty() && place.parent.is_some())
        .map_or_else(String::new, |name| format!(" in {name}"));
    let at = format!(
        "level {}{parent}, position {} of {}",
        place.level,
        place.index + 1,
        place.total
    );
    message.format(label, &at, "at")
}

pub fn subtree_end<K>(rows: &[Row<K>], index: usize) -> usize {
    let Some(row) = rows.get(index) else {
        return rows.len();
    };
    let mut end = index + 1;
    while end < rows.len() && rows[end].depth > row.depth {
        end += 1;
    }
    end
}

pub fn place_of<K>(rows: &[Row<K>], index: usize) -> Option<(Option<usize>, usize)> {
    let depth = rows.get(index)?.depth;
    let mut position = 0;
    for i in (0..index).rev() {
        if rows[i].depth < depth {
            return Some((Some(i), position));
        }
        if rows[i].depth == depth {
            position += 1;
        }
    }
    Some((None, position))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthRange {
    pub min: usize,
    pub max: usize,
}

pub fn depth_range<K>(
    above: Option<&Row<K>>,
    below: Option<&Row<K>>,
    max_depth: Option<usize>,
) -> DepthRange {
    DepthRange {
        min: below.map_or(0, |row| row.depth),
        max: above
            .map_or(0, |row| row.depth.saturating_add(1))
            .min(max_depth.unwrap_or(usize::MAX)),
    }
}

fn find<K: PartialEq>(rows: &[Row<K>], key: &K) -> Option<usize> {
    rows.iter().position(|row| &row.key == key)
}

pub fn moved_rows<K: Clone + PartialEq>(
    rows: &[Row<K>],
    key: &K,
    before: Option<&K>,
    depth: usize,
) -> Vec<Row<K>> {
    let Some(from) = find(rows, key) else {
        return rows.to_vec();
    };
    let end = subtree_end(rows, from);
    let mut rest = rows.to_vec();
    let block: Vec<_> = rest.drain(from..end).collect();
    let at = match before {
        Some(k) => {
            let Some(index) = find(&rest, k) else {
                return rows.to_vec();
            };
            index
        }
        None => rest.len(),
    };
    rest.splice(
        at..at,
        block
            .into_iter()
            .map(|row| Row::new(row.key, depth.saturating_add(row.depth - rows[from].depth))),
    );
    rest
}

struct Slots<'a, K> {
    others: Vec<&'a Row<K>>,
    branches: Option<&'a [K]>,
    slot: usize,
    depth: usize,
    max_depth: Option<usize>,
}

impl<'a, K: PartialEq> Slots<'a, K> {
    fn new(
        rows: &'a [Row<K>],
        from: usize,
        max_depth: Option<usize>,
        branches: Option<&'a [K]>,
        mut visible: impl FnMut(&K) -> bool,
    ) -> Self {
        let end = subtree_end(rows, from);
        let depth = rows[from].depth;
        let max_depth = max_depth.map(|max| {
            let height = rows[from..end]
                .iter()
                .map(|r| r.depth - depth)
                .max()
                .unwrap_or_default();
            max.saturating_sub(height)
        });
        let mut others: Vec<_> = rows[..from].iter().filter(|r| visible(&r.key)).collect();
        let slot = others.len();
        others.extend(rows[end..].iter().filter(|r| visible(&r.key)));
        Self {
            others,
            branches,
            slot,
            depth,
            max_depth,
        }
    }

    fn fit(&self, slot: usize, depth: usize) -> Option<(Option<&'a K>, usize)> {
        let at = slot.min(self.others.len());
        let above = at.checked_sub(1).map(|i| self.others[i]);
        let below = self.others.get(at).copied();
        let holds = above.is_none_or(|row| {
            let branches = self.branches;
            branches.is_none_or(|keys| keys.contains(&row.key))
        });
        let limit = above.filter(|_| !holds).map(|row| row.depth);
        let limit = [limit, self.max_depth].into_iter().flatten().min();
        let range = depth_range(above, below, limit);
        (range.min <= range.max).then(|| (below.map(|r| &r.key), depth.clamp(range.min, range.max)))
    }
}

fn placed_rows<K: Clone + PartialEq>(
    rows: &[Row<K>],
    key: &K,
    before: Option<&K>,
    depth: usize,
    options: &Outline<K>,
) -> Option<Vec<Row<K>>> {
    let branches = options.branches.as_deref();
    let slots = Slots::new(rows, find(rows, key)?, options.max_depth, branches, |_| {
        true
    });
    let at = match before {
        Some(k) => slots.others.iter().position(|r| &r.key == k)?,
        None => slots.others.len(),
    };
    let (before, depth) = slots.fit(at, depth)?;
    Some(moved_rows(rows, key, before, depth))
}

fn anchor_in<'a, K: PartialEq>(
    rows: &[Row<K>],
    at: usize,
    rest: &'a [Row<K>],
) -> Option<(Option<&'a K>, usize)> {
    let depth = rows[at].depth;
    let parent = place_of(rows, at)?.0.map(|i| &rows[i].key);
    let sibling = |row: &Row<K>| {
        if row.depth != depth {
            return None;
        }
        let found = find(rest, &row.key)?;
        let new_parent = place_of(rest, found)?.0.map(|i| &rest[i].key);
        (parent == new_parent).then_some(found)
    };
    if let Some(i) = rows[..at]
        .iter()
        .rev()
        .take_while(|r| r.depth >= depth)
        .find_map(sibling)
    {
        return Some((
            rest.get(subtree_end(rest, i)).map(|r| &r.key),
            rest[i].depth,
        ));
    }
    if let Some(i) = rows[at + 1..]
        .iter()
        .take_while(|r| r.depth >= depth)
        .find_map(sibling)
    {
        return Some((Some(&rest[i].key), rest[i].depth));
    }
    let Some(key) = parent else {
        return Some((rest.first().map(|r| &r.key), 0));
    };
    let i = find(rest, key)?;
    Some((
        rest.get(i + 1).map(|r| &r.key),
        rest[i].depth.saturating_add(1),
    ))
}

pub type TreeReorder<K> = Moves<K, Vec<Row<K>>, Outline<K>>;
pub type TreeOutcome<K> = Outcome<K, Vec<Row<K>>, Place<K>>;

#[derive(Clone, Debug)]
pub struct Outline<K> {
    pub max_depth: Option<usize>,
    pub indent: f32,
    pub disabled: Vec<K>,
    pub visible: Option<Vec<K>>,
    /// The rows that may hold others. A drag over the middle of one drops into
    /// it. `None` lets every row hold others, and a drag then only lands
    /// between rows.
    pub branches: Option<Vec<K>>,
    aim: usize,
}

impl<K: PartialEq> Outline<K> {
    fn shown(&self, key: &K) -> bool {
        self.visible.as_ref().is_none_or(|keys| keys.contains(key))
    }

    fn slots<'a>(&'a self, draft: &'a Draft<K, Vec<Row<K>>>) -> Option<Slots<'a, K>> {
        let from = find(&draft.value, &draft.key)?;
        let branches = self.branches.as_deref();
        Some(Slots::new(
            &draft.value,
            from,
            self.max_depth,
            branches,
            |k| self.shown(k),
        ))
    }
}

impl<K: Clone + PartialEq> Layout<K, Vec<Row<K>>> for Outline<K> {
    type Place = Place<K>;
    const STOP_KEYS: bool = true;
    const GROUP: bool = false;

    fn pick(&mut self, rows: &Vec<Row<K>>, key: &K) -> Option<(Vec<K>, Vec<Row<K>>)> {
        let at = find(rows, key)?;
        if self.disabled.contains(key) {
            return None;
        }
        self.aim = rows[at].depth;
        let keys = rows[at..subtree_end(rows, at)]
            .iter()
            .map(|r| r.key.clone())
            .collect();
        Some((keys, rows.clone()))
    }

    fn rebase(
        &self,
        draft: &Draft<K, Vec<Row<K>>>,
        rows: &Vec<Row<K>>,
    ) -> Option<(Vec<K>, Vec<Row<K>>)> {
        let from = find(rows, &draft.key)?;
        let end = subtree_end(rows, from);
        let keys = rows[from..end].iter().map(|r| r.key.clone()).collect();
        if !draft.moved {
            return Some((keys, rows.clone()));
        }
        let at = find(&draft.value, &draft.key)?;
        let rest: Vec<_> = rows[..from].iter().chain(&rows[end..]).cloned().collect();
        let (before, depth) = anchor_in(&draft.value, at, &rest).unwrap_or_else(|| {
            let next = draft.value[at..]
                .iter()
                .find(|r| !draft.keys.contains(&r.key) && find(&rest, &r.key).is_some());
            (next.map(|r| &r.key), draft.value[at].depth)
        });
        let value =
            placed_rows(rows, &draft.key, before, depth, self).unwrap_or_else(|| rows.clone());
        Some((keys, value))
    }

    fn locate(
        &self,
        _: &Vec<Row<K>>,
        draft: &Draft<K, Vec<Row<K>>>,
        rows: &Vec<Row<K>>,
    ) -> Place<K> {
        let at = find(rows, &draft.key).unwrap_or_default();
        let (parent, index) = place_of(rows, at).unwrap_or_default();
        let depth = rows[at].depth;
        let total = index
            + rows[at..]
                .iter()
                .take_while(|r| r.depth >= depth)
                .filter(|r| r.depth == depth)
                .count();
        Place {
            parent: parent.map(|i| rows[i].key.clone()),
            index,
            total,
            level: depth.saturating_add(1),
        }
    }

    fn step(&mut self, draft: &Draft<K, Vec<Row<K>>>, event: KeyEvent) -> Option<Vec<Row<K>>> {
        if event.modified {
            return None;
        }
        let slots = self.slots(draft)?;
        let key = event.logical();
        let target = match key {
            Key::Up => (0..slots.slot).rev().find_map(|i| slots.fit(i, self.aim)),
            Key::Down => (slots.slot + 1..=slots.others.len()).find_map(|i| slots.fit(i, self.aim)),
            Key::Home => slots.fit(0, self.aim),
            Key::End => slots.fit(slots.others.len(), self.aim),
            Key::Right => slots.fit(slots.slot, slots.depth.saturating_add(1)),
            Key::Left => slots.fit(slots.slot, slots.depth.saturating_sub(1)),
            Key::Tab | Key::Other | Key::Enter | Key::Space | Key::Escape => return None,
        };
        let Some((before, depth)) = target else {
            return Some(draft.value.clone());
        };
        let next = moved_rows(&draft.value, &draft.key, before, depth);
        if matches!(key, Key::Left | Key::Right) && next != draft.value {
            self.aim = depth;
        }
        Some(next)
    }
}

impl<K: Clone + PartialEq> TreeReorder<K> {
    pub fn new(rows: Vec<Row<K>>) -> Self {
        Self::start(
            rows,
            Outline {
                max_depth: None,
                indent: 24.0,
                disabled: Vec::new(),
                visible: None,
                branches: None,
                aim: 0,
            },
        )
    }

    pub fn rows(&self) -> &[Row<K>] {
        self.shown()
    }

    pub fn place(&mut self, slot: usize, depth: usize) -> TreeOutcome<K> {
        let Some(draft) = self.draft() else {
            return Outcome::default();
        };
        let Some((before, fitted)) = self.options.slots(draft).and_then(|s| s.fit(slot, depth))
        else {
            return Outcome::default();
        };
        self.update(moved_rows(&draft.value, &draft.key, before, fitted))
    }

    pub fn move_item(&self, key: &K, before: Option<&K>, depth: usize) -> TreeOutcome<K> {
        let Some(next) = placed_rows(self.latest(), key, before, depth, &self.options) else {
            return Outcome::default();
        };
        self.imperative(key, next)
    }

    pub fn pointer_move(
        &mut self,
        start: Point,
        point: Point,
        rtl: bool,
        rect: impl Fn(&K) -> Option<Rect>,
    ) -> TreeOutcome<K> {
        let Some(draft) = self.pointer() else {
            return Outcome::default();
        };
        let Some(from) = find(&draft.value, &draft.key) else {
            return Outcome::default();
        };
        let (mut middles, mut onto) = (Vec::new(), None);
        let branches = self.options.branches.as_deref();
        let max = self.options.max_depth;
        let slots = Slots::new(&draft.value, from, max, branches, |key| {
            if !self.options.shown(key) {
                return false;
            }
            let Some(rect) = rect(key) else {
                return false;
            };
            if self.options.onto(key, rect, point) {
                onto = Some(middles.len());
            }
            middles.push(rect[1] + rect[3] / 2.0);
            true
        });
        let into = onto.and_then(|at| {
            let depth = slots.others.get(at)?.depth.saturating_add(1);
            slots
                .fit(at + 1, depth)
                .filter(|(_, fitted)| *fitted == depth)
        });
        if let Some((before, depth)) = into {
            return self.update(moved_rows(&draft.value, &draft.key, before, depth));
        }
        let slot = drop_index(&middles, point[1], false);
        let sideways = (point[0] - start[0]) * if rtl { -1.0 } else { 1.0 };
        let indent = self.options.indent;
        let depth = self
            .options
            .aim
            .saturating_add_signed(indent_steps(sideways, indent));
        let Some((before, fitted)) = slots.fit(slot, depth) else {
            return Outcome::default();
        };
        self.update(moved_rows(&draft.value, &draft.key, before, fitted))
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "The rounded level offset saturates at the signed index bounds"
)]
fn indent_steps(sideways: f32, indent: f32) -> isize {
    if indent.is_finite() && indent > 0.0 {
        (sideways / indent + 0.5).floor() as isize
    } else {
        0
    }
}
