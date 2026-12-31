// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/selection.md")]

use std::cmp::Ordering;
use std::ops::RangeInclusive;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection<T> {
    picked: Vec<T>,
    pivot: Option<T>,
    head: Option<T>,
}

impl<T> Default for Selection<T> {
    fn default() -> Selection<T> {
        Selection {
            picked: Vec::new(),
            pivot: None,
            head: None,
        }
    }
}

fn between(a: usize, b: usize) -> RangeInclusive<usize> {
    a.min(b)..=a.max(b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeAnchor<K> {
    pub key: K,
    pub base: Vec<K>,
}

impl<K: Clone + PartialEq> RangeAnchor<K> {
    pub fn extend(
        &self,
        order: &[K],
        to: &K,
        additive: bool,
        selectable: impl Fn(&K) -> bool,
    ) -> Option<Vec<K>> {
        let position = |key: &K| order.iter().position(|k| k == key);
        let range = order.get(between(position(&self.key)?, position(to)?))?;
        let mut next = if additive {
            self.base.clone()
        } else {
            Vec::new()
        };
        for key in range {
            if selectable(key) && !next.contains(key) {
                next.push(key.clone());
            }
        }
        Some(next)
    }
}

fn ends(clicked: usize, pivot: usize, head: usize) -> (usize, usize) {
    let low = pivot.min(head);
    let high = pivot.max(head);
    if clicked > high {
        return (low, clicked);
    }
    if clicked < low {
        return (high, clicked);
    }
    match clicked.cmp(&pivot) {
        Ordering::Equal => (pivot, pivot),
        Ordering::Greater => (pivot, clicked - 1),
        Ordering::Less => (pivot, clicked + 1),
    }
}

impl<T: Clone + PartialEq> Selection<T> {
    pub fn of(picked: Vec<T>) -> Selection<T> {
        let mut unique = Vec::with_capacity(picked.len());
        for item in picked {
            if !unique.contains(&item) {
                unique.push(item);
            }
        }
        Self::from_unique(unique)
    }

    pub(super) fn from_unique(picked: Vec<T>) -> Selection<T> {
        Selection {
            picked,
            ..Selection::default()
        }
    }

    pub fn picked(&self) -> &[T] {
        &self.picked
    }

    pub fn len(&self) -> usize {
        self.picked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    pub fn contains(&self, item: &T) -> bool {
        self.picked.contains(item)
    }

    pub fn holds_all(&self, listed: &[T]) -> bool {
        !listed.is_empty() && listed.iter().all(|item| self.contains(item))
    }

    pub fn clear(&mut self) {
        *self = Selection::default();
    }

    pub fn toggle(&mut self, item: &T) {
        if let Some(at) = self.picked.iter().position(|held| held == item) {
            self.picked.remove(at);
            self.pivot = None;
            self.head = None;
            return;
        }
        self.picked.push(item.clone());
        self.anchor_at(item);
    }

    pub fn toggle_all(&mut self, listed: &[T]) {
        if self.holds_all(listed) {
            self.clear();
            return;
        }
        *self = Self::of(listed.to_vec());
    }

    pub fn keep(&mut self, listed: &[T]) {
        self.picked.retain(|held| listed.contains(held));
        let shown = |end: &Option<T>| end.as_ref().is_some_and(|end| listed.contains(end));
        if !shown(&self.pivot) {
            self.pivot = None;
        }
        if !shown(&self.head) {
            self.head = None;
        }
    }

    pub fn range(&mut self, listed: &[T], item: &T) {
        let at = |item: &T| listed.iter().position(|held| held == item);
        let Some(clicked) = at(item) else {
            if self.pivot.is_some() {
                self.add(item);
                self.anchor_at(item);
            }
            return;
        };
        let (Some(pivot), Some(head)) = (&self.pivot, &self.head) else {
            self.start(listed, clicked);
            return;
        };
        let (Some(pivot), Some(head)) = (at(pivot), at(head)) else {
            self.add(item);
            self.anchor_at(item);
            return;
        };
        if clicked == head {
            return;
        }
        let (pivot_to, head_to) = ends(clicked, pivot, head);
        let dropped = &listed[between(pivot, head)];
        self.picked.retain(|held| !dropped.contains(held));
        self.span(listed, pivot_to, head_to);
    }

    fn start(&mut self, listed: &[T], clicked: usize) {
        let at = |item: &T| listed.iter().position(|held| held == item);
        let mut shown = self.picked.iter().filter_map(at);
        let Some(first) = shown.next() else {
            self.toggle(&listed[clicked]);
            return;
        };
        let (low, high) = shown.fold((first, first), |(low, high), i| (low.min(i), high.max(i)));
        let anchor = if clicked.abs_diff(low) >= clicked.abs_diff(high) {
            low
        } else {
            high
        };
        self.span(listed, anchor, clicked);
    }

    fn span(&mut self, listed: &[T], pivot: usize, head: usize) {
        for item in listed.get(between(pivot, head)).unwrap_or_default() {
            self.add(item);
        }
        self.pivot = listed.get(pivot).cloned();
        self.head = listed.get(head).cloned();
    }

    fn add(&mut self, item: &T) {
        if !self.contains(item) {
            self.picked.push(item.clone());
        }
    }

    fn anchor_at(&mut self, item: &T) {
        self.pivot = Some(item.clone());
        self.head = Some(item.clone());
    }
}

#[cfg(test)]
mod tests;
