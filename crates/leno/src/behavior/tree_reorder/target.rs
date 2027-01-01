//! Showing where a branch would land, and giving the app its new items.

use std::collections::HashMap;
use std::hash::Hash;

use super::{Outline, Place, Row, TreeReorder};
use crate::behavior::reorder::Proposal;
use crate::behavior::tree_collection::{TreeItemData, TreeRow, tree_data_nodes};
use crate::{Ms, Point, Rect};

/// How long a drag rests on a closed branch before it opens.
pub const REST: Ms = Ms(600);

/// Where to draw the place that a moved branch would take. Levels start at one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target<K> {
    /// A line along the top of the first row.
    Before(K, usize),
    /// A line along the bottom of a row.
    After(K, usize),
    /// Inside a row that shows no children.
    Into(K),
}

/// A move that the app may apply, by taking `items` or from the place alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved<K = String> {
    pub key: K,
    /// `None` for the outermost items.
    pub parent: Option<K>,
    /// The place among the children of `parent`, from 0.
    pub index: usize,
    /// Every item after the move.
    pub items: Vec<TreeItemData<K>>,
}

impl<K: Clone + Eq + Hash> Moved<K> {
    /// Apply a proposal to the items that the tree showed.
    pub fn new(items: &[TreeItemData<K>], change: &Proposal<K, Vec<Row<K>>, Place<K>>) -> Self {
        Self {
            key: change.key.clone(),
            parent: change.place.parent.clone(),
            index: change.place.index,
            items: moved_items(items, &change.value),
        }
    }
}

/// The items of a tree as rows, including those in closed branches.
pub fn rows_of<K: Clone>(items: &[TreeItemData<K>]) -> Vec<Row<K>> {
    tree_data_nodes(items)
        .iter()
        .map(|row| Row::new(row.item.value.clone(), row.level - 1))
        .collect()
}

/// Put items where `rows` has them. A branch that loses its last child stays a
/// branch. Items that `rows` does not name are left out.
pub fn moved_items<K: Clone + Eq + Hash>(
    items: &[TreeItemData<K>],
    rows: &[Row<K>],
) -> Vec<TreeItemData<K>> {
    fn take<K: Clone + Eq + Hash>(
        rows: &mut std::iter::Peekable<std::slice::Iter<'_, Row<K>>>,
        depth: usize,
        from: &HashMap<&K, &TreeItemData<K>>,
    ) -> Vec<TreeItemData<K>> {
        let mut items = Vec::new();
        while let Some(row) = rows.next_if(|row| row.depth >= depth) {
            let below = take(rows, row.depth + 1, from);
            let Some(item) = from.get(&row.key) else {
                continue;
            };
            let branch = item.children.is_some() || !below.is_empty();
            items.push(TreeItemData {
                value: item.value.clone(),
                label: item.label.clone(),
                children: branch.then_some(below),
                disabled: item.disabled,
                href: item.href.clone(),
            });
        }
        items
    }
    let from = tree_data_nodes(items)
        .into_iter()
        .map(|row| (&row.item.value, row.item))
        .collect();
    take(&mut rows.iter().peekable(), 0, &from)
}

/// The closed branch under a resting drag, which opens after [`REST`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rest<K>(Option<(K, Ms)>);

impl<K> Default for Rest<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: Clone + PartialEq> Rest<K> {
    /// Report the closed branch under the pointer.
    pub fn over(&mut self, key: Option<&K>, now: Ms) {
        if self.0.as_ref().map(|(on, _)| on) != key {
            self.0 = key.map(|key| (key.clone(), now.after(REST)));
        }
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.0.as_ref().map(|(_, due)| *due)
    }

    /// The branch to open now.
    pub fn take(&mut self, now: Ms) -> Option<K> {
        self.0.take_if(|(_, due)| now >= *due).map(|(key, _)| key)
    }
}

impl<K: PartialEq> Outline<K> {
    /// Whether a drag at `point` drops into this row rather than beside it.
    pub(super) fn onto(&self, key: &K, [_, top, _, height]: Rect, point: Point) -> bool {
        let branch = self.branches.as_ref().is_some_and(|b| b.contains(key));
        branch && (point[1] - top - height / 2.0).abs() <= height / 4.0
    }
}

impl<K: Clone + Eq + Hash> TreeReorder<K> {
    /// Take the app's items and the rows that are in view. Disabled items stay
    /// where they are, and only branches hold others.
    pub fn reflect(&mut self, items: &[TreeItemData<K>], shown: &[TreeRow<'_, K>]) {
        let keys = |keep: fn(&TreeItemData<K>) -> bool| {
            tree_data_nodes(items)
                .iter()
                .filter(|row| keep(row.item))
                .map(|row| row.item.value.clone())
                .collect::<Vec<_>>()
        };
        self.options.disabled = keys(|item| item.disabled);
        self.options.branches = Some(keys(|item| item.children.is_some() && !item.disabled));
        let visible = shown.iter().map(|row| row.item.value.clone());
        self.options.visible = Some(visible.collect());
        self.sync(rows_of(items), Ms::ZERO);
    }
}

impl<K: Clone + PartialEq> TreeReorder<K> {
    /// The branch whose middle a drag is over.
    pub fn over(&self, point: Point, rect: impl Fn(&K) -> Option<Rect>) -> Option<&K> {
        let draft = self.pointer()?;
        let rows = draft.value.iter().map(|row| &row.key);
        rows.filter(|key| !draft.keys.contains(key) && self.options.shown(key))
            .find(|key| rect(key).is_some_and(|rect| self.options.onto(key, rect, point)))
    }

    /// Where the moved branch would land, or `None` while that is where it is.
    pub fn target(&self) -> Option<Target<K>> {
        self.proposal()?;
        let slots = self.options.slots(self.draft()?)?;
        let below = slots.others.get(slots.slot);
        let level = slots.depth.saturating_add(1);
        let Some(above) = slots.slot.checked_sub(1).map(|at| slots.others[at]) else {
            return Some(Target::Before(below?.key.clone(), level));
        };
        let inside = above.depth < slots.depth;
        let bare = below.is_none_or(|row| row.depth <= above.depth);
        Some(if inside && bare {
            Target::Into(above.key.clone())
        } else {
            Target::After(above.key.clone(), level)
        })
    }
}
