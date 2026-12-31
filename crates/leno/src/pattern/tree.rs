// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! Navigate a tree by its visible rows and open its branches.
//!
//! The host keeps the items and what is selected. Draw [`Tree::rows`] and send
//! every event with the full set of items.
//!
//! ```
//! use leno::behavior::roving::Nav;
//! use leno::behavior::tree_collection::tree_from_paths;
//! use leno::pattern::tree::{Event, Input, Tree};
//!
//! let files = tree_from_paths(&["src/main.rs", "README.md"]);
//! let mut tree = Tree::new();
//! tree.on(Input::Nav(Nav::First), &files);
//! assert_eq!(tree.on(Input::In, &files), [Event::Opened("src".into(), true)]);
//! tree.on(Input::In, &files);
//! assert_eq!(tree.highlight(), Some(&"src/main.rs".to_owned()));
//! ```

#[cfg(test)]
mod tests;

use std::hash::Hash;

use crate::Ms;
use crate::behavior::collection::{Collection, Item};
use crate::behavior::listbox::{Effect, Input as List, Listbox, Reveal};
use crate::behavior::roving::Nav;
use crate::behavior::tree_collection::{TreeItemData, TreeRow, visible_tree_rows};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<K> {
    Nav(Nav),
    /// Open the branch, or move to its first child.
    In,
    /// Close the branch, or move to its parent.
    Out,
    Type {
        c: char,
        now: Ms,
    },
    Space {
        now: Ms,
    },
    Activate,
    Press(K),
    /// Open or close a branch from its chevron.
    Toggle(K),
    /// Open every closed branch beside the highlighted row.
    OpenSiblings,
    /// Keyboard focus arrived. Highlight a row if none is.
    Enter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    Opened(K, bool),
    Activate(K),
    Show(Reveal<K>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree<K> {
    open: Vec<K>,
    list: Listbox<K>,
}

impl<K: Clone + Eq + Hash> Default for Tree<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + Eq + Hash> Tree<K> {
    pub fn new() -> Self {
        Self {
            open: Vec::new(),
            list: Listbox::stopping(),
        }
    }

    #[must_use]
    pub fn opened(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.open = keys.into_iter().collect();
        self
    }

    pub fn open(&self) -> &[K] {
        &self.open
    }

    pub fn is_open(&self, key: &K) -> bool {
        self.open.contains(key)
    }

    pub fn highlight(&self) -> Option<&K> {
        self.list.held()
    }

    pub fn set_highlight(&mut self, key: K) {
        self.list.set_lit(key);
    }

    pub fn rows<'a>(&self, items: &'a [TreeItemData<K>]) -> Vec<TreeRow<'a, K>> {
        visible_tree_rows(items, &self.open)
    }

    pub fn on(&mut self, input: Input<K>, items: &[TreeItemData<K>]) -> Vec<Event<K>> {
        let rows = self.rows(items);
        self.recover(&rows, items);
        let at = self
            .highlight()
            .and_then(|key| rows.iter().position(|row| row.item.value == *key));
        let lit = at.and_then(|at| rows.get(at));
        match input {
            Input::Nav(nav) => self.list(List::Nav(nav), &rows),
            Input::Type { c, now } => self.list(List::Type { c, now }, &rows),
            Input::Space { now } => self.list(List::Space { now }, &rows),
            Input::Activate => self.list(List::Activate, &rows),
            Input::Press(key) => self.list(List::Press(key), &rows),
            Input::Enter if at.is_none() => self.list(List::Nav(Nav::First), &rows),
            Input::Enter => self.list(List::Show, &rows),
            Input::Toggle(key) => {
                let row = rows.iter().find(|row| row.item.value == key);
                let branch = row.is_some_and(|row| branch(row) && !row.item.disabled);
                let mut events = Vec::new();
                if branch {
                    let open = !self.is_open(&key);
                    self.list.set_lit(key.clone());
                    events.push(self.set_open(key, open));
                }
                events
            }
            Input::In => {
                let Some(row) = lit.filter(|row| branch(row)) else {
                    return Vec::new();
                };
                let key = row.item.value.clone();
                if !self.is_open(&key) {
                    return vec![self.set_open(key, true)];
                }
                let child = rows
                    .iter()
                    .find(|row| row.parent == Some(&key) && !row.item.disabled);
                self.light(child, &rows)
            }
            Input::Out => {
                let Some(row) = lit else {
                    return Vec::new();
                };
                let key = row.item.value.clone();
                if branch(row) && self.is_open(&key) {
                    return vec![self.set_open(key, false)];
                }
                let parent = rows
                    .iter()
                    .find(|other| row.parent == Some(&other.item.value));
                self.light(parent, &rows)
            }
            Input::OpenSiblings => {
                let Some(row) = lit else {
                    return Vec::new();
                };
                let closed: Vec<K> = rows
                    .iter()
                    .filter(|other| other.parent == row.parent && branch(other))
                    .filter(|other| !other.item.disabled && !other.open)
                    .map(|other| other.item.value.clone())
                    .collect();
                self.open.extend(closed.iter().cloned());
                closed
                    .into_iter()
                    .map(|key| Event::Opened(key, true))
                    .collect()
            }
        }
    }

    /// Hold the nearest visible ancestor when a branch closed over the highlight.
    fn recover(&mut self, rows: &[TreeRow<'_, K>], items: &[TreeItemData<K>]) {
        let Some(key) = self.highlight() else { return };
        if rows.iter().any(|row| row.item.value == *key) {
            return;
        }
        let shown = path(items, key).and_then(|path| {
            path.into_iter()
                .rev()
                .find(|key| rows.iter().any(|row| row.item.value == **key))
        });
        self.list.hold(shown.cloned());
    }

    fn set_open(&mut self, key: K, open: bool) -> Event<K> {
        self.open.retain(|other| *other != key);
        if open {
            self.open.push(key.clone());
        }
        Event::Opened(key, open)
    }

    fn light(&mut self, row: Option<&TreeRow<'_, K>>, rows: &[TreeRow<'_, K>]) -> Vec<Event<K>> {
        row.map_or_else(Vec::new, |row| {
            self.list(List::Light(row.item.value.clone()), rows)
        })
    }

    fn list(&mut self, input: List<K>, rows: &[TreeRow<'_, K>]) -> Vec<Event<K>> {
        let rows: Collection<'_, K> = rows
            .iter()
            .map(|row| {
                Item::new(row.item.value.clone())
                    .label(row.item.label.as_str())
                    .enabled(!row.item.disabled)
            })
            .collect();
        let effects = self.list.update(input, &rows).effects;
        effects
            .into_iter()
            .map(|effect| match effect {
                Effect::Reveal(reveal) => Event::Show(reveal),
                Effect::Activate(key) => Event::Activate(key),
            })
            .collect()
    }
}

fn branch<K>(row: &TreeRow<'_, K>) -> bool {
    row.item.children.is_some()
}

/// The ancestors of a key, outermost first.
fn path<'a, K: PartialEq>(items: &'a [TreeItemData<K>], key: &K) -> Option<Vec<&'a K>> {
    items.iter().find_map(|item| {
        if item.value == *key {
            return Some(Vec::new());
        }
        let mut below = path(item.children.as_deref()?, key)?;
        below.insert(0, &item.value);
        Some(below)
    })
}
