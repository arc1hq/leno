//! Whole rows, held by key so that they survive a new order.

use std::collections::HashSet;

use gpui::SharedString;

pub(super) type Keys<'a> = &'a dyn Fn(usize) -> SharedString;

#[derive(Clone, Debug, Default)]
pub(super) struct Picked {
    keys: HashSet<SharedString>,
    /// The rows from before the range that the anchor starts.
    base: HashSet<SharedString>,
    anchor: Option<SharedString>,
}

impl Picked {
    pub fn keys(&self) -> &HashSet<SharedString> {
        &self.keys
    }

    pub fn set(&mut self, keys: HashSet<SharedString>) {
        *self = Self {
            base: keys.clone(),
            keys,
            anchor: None,
        };
    }

    pub fn only(&mut self, key: SharedString) {
        *self = Self {
            keys: [key.clone()].into(),
            base: HashSet::new(),
            anchor: Some(key),
        };
    }

    pub fn toggle(&mut self, key: SharedString) {
        if !self.keys.remove(&key) {
            self.keys.insert(key.clone());
        }
        self.base = self.keys.clone();
        self.anchor = Some(key);
    }

    /// Pick every row from the anchor to a row. `from` is the anchor when
    /// there is none yet.
    pub fn extend(&mut self, rows: usize, keys: Keys<'_>, from: usize, to: usize) {
        let held = self.anchor.as_ref();
        let held = held.and_then(|held| (0..rows).find(|&row| keys(row) == *held));
        let anchor = held.unwrap_or(from);
        if held.is_none() {
            self.anchor = Some(keys(anchor));
        }
        self.keys = self.base.clone();
        self.keys
            .extend((anchor.min(to)..=anchor.max(to)).map(keys));
    }
}
