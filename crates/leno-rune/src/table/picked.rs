//! Whole rows, held by key so that they survive a new order.

use std::collections::HashSet;
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub(super) struct Picked {
    keys: Rc<HashSet<String>>,
    /// The rows from before the range that the anchor starts.
    base: Rc<HashSet<String>>,
    anchor: Option<String>,
}

impl Picked {
    pub(super) fn keys(&self) -> &HashSet<String> {
        &self.keys
    }

    pub(super) fn set(&mut self, keys: HashSet<String>) {
        self.keys = Rc::new(keys);
        self.base = self.keys.clone();
        self.anchor = None;
    }

    pub(super) fn only(&mut self, key: String) {
        self.keys = Rc::new([key.clone()].into());
        self.base = Rc::default();
        self.anchor = Some(key);
    }

    pub(super) fn toggle(&mut self, key: String) {
        let keys = Rc::make_mut(&mut self.keys);
        if !keys.remove(&key) {
            keys.insert(key.clone());
        }
        self.base = self.keys.clone();
        self.anchor = Some(key);
    }

    /// Pick every row from the anchor to a row. `from` is the anchor when
    /// there is none yet.
    pub(super) fn extend(&mut self, listed: &[String], from: usize, to: usize) {
        let held = self.anchor.as_ref();
        let held = held.and_then(|held| listed.iter().position(|key| key == held));
        let anchor = held.unwrap_or(from);
        if held.is_none() {
            self.anchor = listed.get(anchor).cloned();
        }
        let mut keys = HashSet::clone(&self.base);
        let range = listed.get(anchor.min(to)..=anchor.max(to));
        keys.extend(range.into_iter().flatten().cloned());
        self.keys = Rc::new(keys);
    }
}
