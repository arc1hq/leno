// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/collection.md")]

use std::borrow::Cow;

#[must_use]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item<'a, K> {
    pub key: K,
    pub label: Option<Cow<'a, str>>,
    pub enabled: bool,
}

impl<'a, K> Item<'a, K> {
    pub fn new(key: K) -> Self {
        Self {
            key,
            label: None,
            enabled: true,
        }
    }

    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collection<'a, K> {
    items: Vec<Item<'a, K>>,
    starts: Vec<usize>,
}

impl<K> Default for Collection<'_, K> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            starts: Vec::new(),
        }
    }
}

impl<'a, K> FromIterator<Item<'a, K>> for Collection<'a, K> {
    fn from_iter<I: IntoIterator<Item = Item<'a, K>>>(items: I) -> Self {
        Collection::default().group(items)
    }
}

impl<'a, K> Collection<'a, K> {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn group(mut self, items: impl IntoIterator<Item = Item<'a, K>>) -> Self {
        let start = self.items.len();
        self.items.extend(items);
        if self.items.len() > start {
            self.starts.push(start);
        }
        self
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[Item<'a, K>] {
        &self.items
    }

    pub fn key(&self, at: usize) -> Option<&K> {
        self.items.get(at).map(|item| &item.key)
    }

    pub fn reachable(&self, at: usize) -> bool {
        self.items.get(at).is_some_and(|item| item.enabled)
    }

    pub fn labels<'s>(&'s self) -> Vec<Option<&'s str>> {
        let label = |item: &'s Item<'a, K>| item.label.as_deref().filter(|_| item.enabled);
        self.items.iter().map(label).collect()
    }

    pub fn groups(&self) -> &[usize] {
        &self.starts
    }

    pub fn group_of(&self, at: usize) -> usize {
        self.starts
            .iter()
            .rposition(|start| *start <= at)
            .unwrap_or(0)
    }

    pub fn leads(&self, at: usize) -> bool {
        let start = self.starts.get(self.group_of(at)).copied().unwrap_or(0);
        self.reachable(at) && (start..at).all(|before| !self.reachable(before))
    }

    pub fn first(&self) -> Option<usize> {
        (0..self.len()).find(|at| self.reachable(*at))
    }

    pub fn last(&self) -> Option<usize> {
        (0..self.len()).rev().find(|at| self.reachable(*at))
    }
}

impl<K: PartialEq> Collection<'_, K> {
    pub fn position(&self, key: &K) -> Option<usize> {
        self.items.iter().position(|item| &item.key == key)
    }

    pub fn reaches(&self, key: &K) -> Option<usize> {
        self.position(key).filter(|at| self.reachable(*at))
    }
}
