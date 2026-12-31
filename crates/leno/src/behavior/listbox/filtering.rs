// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use std::cmp::Reverse;

use crate::behavior::choice::{Checked, Choice, Input, Mode};
use crate::behavior::collection::Collection;
use crate::behavior::filter::{self, Item, Matching, Row};
use crate::util::fuzzy::fold;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Contains,
    StartsWith,
    Off,
}

impl Filter {
    pub fn apply<'a, K: Clone>(self, rows: &[Row<'a, K>], query: &str) -> Filtered<'a, K> {
        let needle = fold(query.trim());
        if self == Self::Off || needle.is_empty() {
            return Filtered {
                rows: rows.to_vec(),
            };
        }
        let matches = |label: &str| match self {
            Self::Contains => fold(label).contains(&needle),
            Self::StartsWith => fold(label.trim_start()).starts_with(&needle),
            Self::Off => true,
        };
        let mut rows: Vec<_> = rows
            .iter()
            .filter(|row| match row {
                Row::Item(item) => matches(item.label) || item.search.is_some_and(matches),
                Row::Label(_) | Row::Separator => true,
            })
            .cloned()
            .collect();
        let shown = filter::show(Matching::External, "", &rows);
        let mut visible = shown.rows().iter();
        rows.retain(|_| visible.next() == Some(&true));
        Filtered { rows }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtered<'a, K> {
    rows: Vec<Row<'a, K>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectAll {
    pub checked: Checked,
    pub disabled: bool,
}

struct Section<'a, K> {
    label: Option<usize>,
    separated: bool,
    items: Vec<(u32, Item<'a, K>)>,
}

impl<'a, K: Clone> Filtered<'a, K> {
    pub fn ranked(
        rows: &[Row<'a, K>],
        query: &str,
        mut score: impl FnMut(&Item<'a, K>, &str) -> u32,
    ) -> Self {
        if query.trim().is_empty() {
            return Self {
                rows: rows.to_vec(),
            };
        }
        let mut sections: Vec<Section<'a, K>> = Vec::new();
        let mut label = None;
        let mut separated = false;
        for row in rows {
            match row {
                Row::Label(id) => label = Some(*id),
                Row::Separator => separated = true,
                Row::Item(item) => {
                    let rank = score(item, query);
                    if rank == 0 {
                        continue;
                    }
                    if !separated
                        && item.group.is_some()
                        && let Some(section) = sections.last_mut()
                        && section
                            .items
                            .first()
                            .is_some_and(|(_, first)| first.group == item.group)
                    {
                        section.items.push((rank, item.clone()));
                        continue;
                    }
                    sections.push(Section {
                        label: label.take().filter(|id| Some(*id) == item.group),
                        separated,
                        items: vec![(rank, item.clone())],
                    });
                    separated = false;
                }
            }
        }
        for section in &mut sections {
            section.items.sort_by_key(|(rank, _)| Reverse(*rank));
        }
        let best = |section: &Section<'_, K>| Reverse(section.items[0].0);
        let reordered = !sections.is_sorted_by_key(best);
        if reordered {
            sections.sort_by_key(best);
        }
        let mut rows = Vec::new();
        for section in sections {
            if !reordered && section.separated && !rows.is_empty() {
                rows.push(Row::Separator);
            }
            rows.extend(section.label.map(Row::Label));
            rows.extend(section.items.into_iter().map(|(_, item)| Row::Item(item)));
        }
        Self { rows }
    }

    pub fn rows(&self) -> &[Row<'a, K>] {
        &self.rows
    }

    /// Whether nothing matched. Headings do not count.
    pub fn empty(&self) -> bool {
        !self.rows.iter().any(|row| matches!(row, Row::Item(_)))
    }

    pub fn collection(&self) -> Collection<'a, K> {
        filter::collection(&self.rows)
    }

    pub fn selectable(&self, group: Option<usize>) -> Vec<K> {
        self.rows
            .iter()
            .filter_map(|row| {
                let Row::Item(item) = row else { return None };
                (item.enabled && (group.is_none() || item.group == group)).then(|| item.key.clone())
            })
            .collect()
    }
}

impl<K: Clone + PartialEq> Filtered<'_, K> {
    pub fn select_all(&self, group: Option<usize>, choice: &Choice<K>) -> SelectAll {
        let keys = self.selectable(group);
        let checked = choice.checked(&keys);
        let count = if checked.is_on() {
            choice.value().iter().filter(|k| !keys.contains(k)).count()
        } else {
            choice.value().len() + keys.iter().filter(|k| !choice.is_chosen(*k)).count()
        };
        SelectAll {
            checked,
            disabled: keys.is_empty() || choice.mode() != Mode::Multiple || !choice.permits(count),
        }
    }

    pub fn toggle_all(
        &self,
        group: Option<usize>,
        choice: &mut Choice<K>,
        accept: impl FnOnce(&[K]) -> bool,
    ) -> bool {
        choice.on_if(Input::Flip(&self.selectable(group)), |_| true, accept)
    }
}
