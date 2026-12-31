// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/tree-collection.md")]

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

pub use super::choice::Checked;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node<K> {
    pub key: K,
    pub parent: Option<K>,
    pub branch: bool,
}

impl<K> Node<K> {
    pub fn new(key: K, parent: Option<K>) -> Self {
        Self {
            key,
            parent,
            branch: false,
        }
    }

    #[must_use]
    pub fn branch(mut self) -> Self {
        self.branch = true;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub index: usize,
    pub size: usize,
}

#[derive(Clone, Debug)]
struct Entry<K> {
    parent: Option<K>,
    children: Vec<K>,
    branch: bool,
    index: usize,
}

#[derive(Clone, Debug)]
struct Visible<K> {
    expanded: Vec<K>,
    rows: Rc<[K]>,
}

#[derive(Clone, Debug)]
pub struct TreeCollection<K> {
    entries: HashMap<K, Entry<K>>,
    roots: Vec<K>,
    keys: Vec<K>,
    visible: RefCell<Option<Visible<K>>>,
}

impl<K: Clone + Eq + Hash> FromIterator<Node<K>> for TreeCollection<K> {
    fn from_iter<T: IntoIterator<Item = Node<K>>>(nodes: T) -> Self {
        Self::new(nodes)
    }
}

impl<K: Clone + Eq + Hash> TreeCollection<K> {
    pub fn new(nodes: impl IntoIterator<Item = impl Into<Node<K>>>) -> Self {
        let mut entries = HashMap::new();
        let mut order = Vec::new();
        for node in nodes {
            let Node {
                key,
                parent,
                branch,
            } = node.into();
            entries.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                Entry {
                    parent,
                    children: Vec::new(),
                    branch,
                    index: 0,
                }
            });
        }
        let mut visited = HashMap::new();
        for (chain, key) in order.iter().enumerate() {
            let mut next = Some(key);
            while let Some(node) = next {
                if let Some(previous) = visited.insert(node.clone(), chain) {
                    if previous == chain {
                        let cycle = node.clone();
                        if let Some(entry) = entries.get_mut(&cycle) {
                            entry.parent = None;
                        }
                    }
                    break;
                }
                next = entries.get(node).and_then(|entry| entry.parent.as_ref());
            }
        }
        let mut roots = Vec::new();
        for key in order {
            let parent = entries[&key]
                .parent
                .clone()
                .filter(|parent| entries.contains_key(parent));
            let siblings = parent
                .as_ref()
                .and_then(|p| entries.get_mut(p))
                .map_or(&mut roots, |entry| &mut entry.children);
            siblings.push(key.clone());
            let index = siblings.len();
            if let Some(entry) = entries.get_mut(&key) {
                entry.parent = parent;
                entry.index = index;
            }
        }
        let mut tree = Self {
            entries,
            roots,
            keys: Vec::new(),
            visible: RefCell::default(),
        };
        tree.keys = tree.walk(None, |_| true);
        tree
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn has(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    pub fn parent(&self, key: &K) -> Option<&K> {
        self.entries.get(key)?.parent.as_ref()
    }

    pub fn children(&self, key: Option<&K>) -> &[K] {
        match key {
            None => &self.roots,
            Some(k) => self.entries.get(k).map_or(&[], |entry| &entry.children),
        }
    }

    pub fn is_branch(&self, key: &K) -> bool {
        self.entries
            .get(key)
            .is_some_and(|entry| entry.branch || !entry.children.is_empty())
    }

    fn parents<'a>(&'a self, key: &K) -> impl Iterator<Item = &'a K> {
        std::iter::successors(self.parent(key), |up| self.parent(up))
    }

    pub fn level(&self, key: &K) -> usize {
        self.parents(key).count() + 1
    }

    pub fn position(&self, key: &K) -> Position {
        self.entries
            .get(key)
            .map_or_else(Position::default, |entry| Position {
                index: entry.index,
                size: self.children(entry.parent.as_ref()).len(),
            })
    }

    pub fn ancestors(&self, key: &K) -> Vec<K> {
        let mut parents: Vec<_> = self.parents(key).cloned().collect();
        parents.reverse();
        parents
    }

    fn walk(&self, key: Option<&K>, enter: impl Fn(&K) -> bool) -> Vec<K> {
        let mut stack: Vec<_> = self.children(key).iter().rev().collect();
        let mut rows = Vec::new();
        while let Some(child) = stack.pop() {
            rows.push(child.clone());
            if enter(child) {
                stack.extend(self.children(Some(child)).iter().rev());
            }
        }
        rows
    }

    pub fn descendants(&self, key: &K) -> Vec<K> {
        self.walk(Some(key), |_| true)
    }

    pub fn keys(&self) -> &[K] {
        &self.keys
    }

    pub fn visible(&self, expanded: &[K]) -> Rc<[K]> {
        if let Some(last) = self.visible.borrow().as_ref()
            && last.expanded == expanded
        {
            return last.rows.clone();
        }
        let open: HashSet<_> = expanded.iter().collect();
        let rows: Rc<[K]> = self.walk(None, |key| open.contains(key)).into();
        self.visible.replace(Some(Visible {
            expanded: expanded.to_vec(),
            rows: rows.clone(),
        }));
        rows
    }

    pub fn checked_states(&self, value: &[K], strategy: CheckStrategy) -> CheckedStates<K> {
        let mut states = CheckedStates(value.iter().cloned().map(|k| (k, Checked::On)).collect());
        if strategy != CheckStrategy::Independent {
            states.0.retain(|key, _| self.has(key));
            for key in self.keys() {
                if self.parent(key).is_some_and(|p| states.get(p).is_on()) {
                    states.0.insert(key.clone(), Checked::On);
                }
            }
            self.aggregate(&mut states);
        }
        states
    }

    fn aggregate(&self, states: &mut CheckedStates<K>) {
        for key in self.keys().iter().rev() {
            let mut children = self.children(Some(key)).iter();
            let Some(first) = children.next() else {
                continue;
            };
            let state = states.get(first);
            let branch = if children.all(|k| states.get(k) == state) {
                state
            } else {
                Checked::Mixed
            };
            states.0.insert(key.clone(), branch);
        }
    }

    pub fn toggle_checked(
        &self,
        value: &[K],
        key: &K,
        strategy: CheckStrategy,
        checkable: impl Fn(&K) -> bool,
    ) -> Vec<K> {
        if !checkable(key) {
            return value.to_vec();
        }
        if strategy == CheckStrategy::Independent {
            let mut next = value.to_vec();
            if value.contains(key) {
                next.retain(|k| k != key);
            } else {
                next.push(key.clone());
            }
            return next;
        }
        let mut states = self.checked_states(value, strategy);
        let mut stack = vec![key];
        let mut leaves = Vec::new();
        while let Some(node) = stack.pop() {
            let children = self.children(Some(node));
            if children.is_empty() {
                leaves.push(node);
            } else {
                stack.extend(children.iter().filter(|k| checkable(k)));
            }
        }
        let check = !leaves.iter().all(|leaf| states.get(leaf).is_on());
        for leaf in leaves {
            states.0.insert(leaf.clone(), check.into());
        }
        self.aggregate(&mut states);
        self.keys()
            .iter()
            .filter(|node| {
                states.get(node).is_on()
                    && match strategy {
                        CheckStrategy::Leaf => self.children(Some(node)).is_empty(),
                        CheckStrategy::Trunk => self
                            .parent(node)
                            .is_none_or(|parent| !states.get(parent).is_on()),
                        CheckStrategy::Branch | CheckStrategy::Independent => true,
                    }
            })
            .cloned()
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckStrategy {
    #[default]
    Leaf,
    Trunk,
    Branch,
    Independent,
}

#[derive(Clone, Debug)]
pub struct CheckedStates<K>(HashMap<K, Checked>);

impl<K: Eq + Hash> CheckedStates<K> {
    pub fn get(&self, key: &K) -> Checked {
        self.0.get(key).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItemData<K = String> {
    pub value: K,
    pub label: String,
    pub children: Option<Vec<Self>>,
    pub disabled: bool,
    pub href: Option<String>,
}

impl<K> TreeItemData<K> {
    pub fn new(value: K, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            children: None,
            disabled: false,
            href: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow<'a, K> {
    pub item: &'a TreeItemData<K>,
    pub parent: Option<&'a K>,
    pub level: usize,
    pub index: usize,
    /// A branch whose children are among the rows.
    pub open: bool,
}

impl<K: Clone> From<TreeRow<'_, K>> for Node<K> {
    fn from(row: TreeRow<'_, K>) -> Self {
        Self {
            key: row.item.value.clone(),
            parent: row.parent.cloned(),
            branch: row.item.children.is_some(),
        }
    }
}

fn rows_of<K>(items: &[TreeItemData<K>], open: impl Fn(&K) -> bool) -> Vec<TreeRow<'_, K>> {
    let mut stack: Vec<_> = items.iter().rev().map(|item| (item, None, 1)).collect();
    let mut rows = Vec::new();
    while let Some((item, parent, level)) = stack.pop() {
        let children = item.children.as_ref().filter(|_| open(&item.value));
        rows.push(TreeRow {
            item,
            parent,
            level,
            index: rows.len(),
            open: children.is_some(),
        });
        if let Some(children) = children {
            stack.extend(
                children
                    .iter()
                    .rev()
                    .map(|child| (child, Some(&item.value), level + 1)),
            );
        }
    }
    rows
}

pub fn tree_data_nodes<K>(items: &[TreeItemData<K>]) -> Vec<TreeRow<'_, K>> {
    rows_of(items, |_| true)
}

pub fn visible_tree_rows<'a, K: Eq + Hash>(
    items: &'a [TreeItemData<K>],
    expanded: &[K],
) -> Vec<TreeRow<'a, K>> {
    let open: HashSet<_> = expanded.iter().collect();
    rows_of(items, |key| open.contains(key))
}

pub fn tree_from_paths(paths: &[impl AsRef<str>]) -> Vec<TreeItemData> {
    fn folders_first(items: &mut [TreeItemData]) {
        items.sort_by_key(|item| item.children.is_none());
        for item in items {
            if let Some(children) = &mut item.children {
                folders_first(children);
            }
        }
    }
    let mut roots = Vec::new();
    let mut positions = HashMap::new();
    for path in paths {
        let path = path.as_ref();
        if path.is_empty() {
            continue;
        }
        let mut into: &mut Vec<TreeItemData> = &mut roots;
        let mut segments = path.split_terminator('/').peekable();
        let mut end = 0;
        while let Some(segment) = segments.next() {
            end += segment.len();
            let prefix = &path[..end];
            end += 1;
            let index = *positions.entry(prefix).or_insert_with(|| {
                into.push(TreeItemData::new(prefix.to_owned(), segment));
                into.len() - 1
            });
            if segments.peek().is_none() && !path.ends_with('/') {
                break;
            }
            into = into[index].children.get_or_insert_default();
        }
    }
    folders_first(&mut roots);
    roots
}
