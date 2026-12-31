// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/filter.md")]

#[cfg(test)]
mod tests;

use crate::behavior::collection::{self, Collection};
use crate::behavior::listbox::Filtered;
use crate::util::fuzzy::{Query, Target, fold};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Matching {
    #[default]
    Fuzzy,
    External,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutoHighlight {
    #[default]
    Off,
    On,
    Always,
}

#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a, K> {
    pub key: K,
    pub label: &'a str,
    /// More text to find the item by.
    pub search: Option<&'a str>,
    pub enabled: bool,
    pub group: Option<usize>,
}

impl<'a, K> Item<'a, K> {
    pub fn new(key: K, label: &'a str) -> Self {
        Self {
            key,
            label,
            search: None,
            enabled: true,
            group: None,
        }
    }

    pub fn search(mut self, text: &'a str) -> Self {
        self.search = Some(text);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn group(mut self, group: usize) -> Self {
        self.group = Some(group);
        self
    }

    fn score(&self, query: &Query) -> u32 {
        query.score(Target::label(self.label).keywords(self.search.as_slice()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row<'a, K> {
    Item(Item<'a, K>),
    Label(usize),
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    visible: Vec<bool>,
    items: usize,
}

impl Shown {
    pub fn visible(&self, row: usize) -> bool {
        self.visible.get(row).copied().unwrap_or(false)
    }

    pub fn rows(&self) -> &[bool] {
        &self.visible
    }

    pub fn empty(&self) -> bool {
        self.items == 0
    }
}

pub fn show<K>(matching: Matching, query: &str, rows: &[Row<'_, K>]) -> Shown {
    let sought = match matching {
        Matching::Fuzzy => Some(Query::of(query)),
        Matching::External => None,
    };
    let mut visible = vec![false; rows.len()];
    let mut groups = Vec::new();
    let mut items = 0;
    for (at, row) in rows.iter().enumerate() {
        let Row::Item(item) = row else { continue };
        let hit = sought
            .as_ref()
            .is_none_or(|sought| sought.is_empty() || item.score(sought) > 0);
        if !hit {
            continue;
        }
        visible[at] = true;
        items += 1;
        if let Some(group) = item.group {
            groups.push(group);
        }
    }
    for (at, row) in rows.iter().enumerate() {
        if let Row::Label(group) = row {
            visible[at] = groups.contains(group);
        }
    }
    let mut content_before = false;
    let mut pending = None;
    for (at, row) in rows.iter().enumerate() {
        match row {
            Row::Separator => {
                if content_before && pending.is_none() {
                    pending = Some(at);
                }
            }
            Row::Item(_) | Row::Label(_) => {
                if !visible[at] {
                    continue;
                }
                if let Some(separator) = pending.take() {
                    visible[separator] = true;
                }
                content_before = true;
            }
        }
    }
    Shown { visible, items }
}

/// The rows to draw for a query, best match first. Groups stay together.
/// External rows are kept as they are.
pub fn rank<'a, K: Clone>(matching: Matching, query: &str, rows: &[Row<'a, K>]) -> Filtered<'a, K> {
    let query = match matching {
        Matching::Fuzzy => query,
        Matching::External => "",
    };
    let sought = Query::of(query);
    let query = if sought.is_empty() { "" } else { query };
    Filtered::ranked(rows, query, |item, _| item.score(&sought))
}

pub(crate) fn differs(matching: Matching, from: &str, to: &str) -> bool {
    match matching {
        Matching::Fuzzy => Query::of(from) != Query::of(to),
        Matching::External => from != to,
    }
}

pub(crate) fn collection<'a, K: Clone>(rows: &[Row<'a, K>]) -> Collection<'a, K> {
    let mut groups: Vec<(Option<usize>, Vec<collection::Item<'a, K>>)> = Vec::new();
    for row in rows {
        let Row::Item(item) = row else { continue };
        let made = collection::Item::new(item.key.clone())
            .label(item.label)
            .enabled(item.enabled);
        match groups.last_mut() {
            Some((group, items)) if *group == item.group => items.push(made),
            Some(_) | None => groups.push((item.group, vec![made])),
        }
    }
    groups
        .into_iter()
        .fold(Collection::new(), |rows, (_, items)| rows.group(items))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    query: String,
    matching: Matching,
    auto: AutoHighlight,
    typed: bool,
}

impl Filter {
    pub fn new(matching: Matching, auto: AutoHighlight) -> Self {
        Self {
            matching,
            auto,
            ..Self::default()
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn typing(&self) -> bool {
        self.typed
    }

    pub fn set_typing(&mut self, typing: bool) {
        self.typed = typing;
    }

    pub fn shows_clear(&self) -> bool {
        !self.query.is_empty()
    }

    /// The rows to draw. The arrow keys follow the same order.
    pub fn shown<'a, K: Clone>(&self, rows: &[Row<'a, K>]) -> Filtered<'a, K> {
        rank(self.matching, &self.query, rows)
    }

    pub fn open<K: Clone + PartialEq>(&mut self, rows: &[Row<'_, K>]) -> Option<K> {
        self.query.clear();
        self.typed = false;
        self.first_if_auto(rows)
    }

    pub fn first<K: Clone + PartialEq>(&self, rows: &[Row<'_, K>]) -> Option<K> {
        let rows = self.rows(rows);
        rows.first().and_then(|at| rows.key(at)).cloned()
    }

    pub fn rows<'a, K: Clone>(&self, rows: &[Row<'a, K>]) -> Collection<'a, K> {
        self.shown(rows).collection()
    }

    pub fn close(&mut self) -> String {
        self.typed = false;
        std::mem::take(&mut self.query)
    }

    pub fn edit<K: Clone + PartialEq>(
        &mut self,
        text: &str,
        highlight: Option<K>,
        rows: &[Row<'_, K>],
    ) -> Option<K> {
        self.typed = true;
        self.set_query(text, highlight, rows)
    }

    /// Replace the query alone. Returns true when that can change the matches.
    pub fn retype(&mut self, text: &str) -> bool {
        let changed = differs(self.matching, &self.query, text);
        text.clone_into(&mut self.query);
        changed
    }

    pub fn clear<K: Clone + PartialEq>(
        &mut self,
        highlight: Option<K>,
        rows: &[Row<'_, K>],
    ) -> Option<K> {
        self.set_query("", highlight, rows)
    }

    pub fn rows_changed<K: Clone + PartialEq>(
        &self,
        highlight: Option<K>,
        rows: &[Row<'_, K>],
    ) -> Option<K> {
        let reachable = self.rows(rows);
        match highlight.filter(|key| reachable.reaches(key).is_some()) {
            Some(key) => Some(key),
            None => self.first_if_auto(rows),
        }
    }

    fn set_query<K: Clone + PartialEq>(
        &mut self,
        text: &str,
        highlight: Option<K>,
        rows: &[Row<'_, K>],
    ) -> Option<K> {
        let changed = self.retype(text);
        if changed {
            self.first_if_auto(rows)
        } else {
            self.rows_changed(highlight, rows)
        }
    }

    pub(crate) fn blank(&self) -> bool {
        self.query.trim().is_empty()
    }

    pub(crate) fn first_if_auto<K: Clone + PartialEq>(&self, rows: &[Row<'_, K>]) -> Option<K> {
        if self.auto == AutoHighlight::Off || (self.auto == AutoHighlight::On && self.blank()) {
            return None;
        }
        let visible = self.rows(rows);
        exact(&visible, &self.query)
            .or_else(|| visible.key(visible.first()?))
            .cloned()
    }
}

pub(crate) fn exact<'a, K>(rows: &'a Collection<'_, K>, text: &str) -> Option<&'a K> {
    let query = fold(text.trim());
    if query.is_empty() {
        return None;
    }
    rows.items()
        .iter()
        .find(|row| {
            row.enabled
                && row
                    .label
                    .as_deref()
                    .is_some_and(|label| fold(label) == query)
        })
        .map(|row| &row.key)
}
