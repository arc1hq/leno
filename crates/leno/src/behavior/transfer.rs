// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/transfer.md")]

#[cfg(test)]
mod tests;

use super::reorder::{
    Draft, Key, KeyEvent, Layout, Message, Moves, Outcome, anchor, before, drop_index,
};
use crate::{Point, Rect};

pub type Lists<K, L> = Vec<(L, Vec<K>)>;
pub type Transfer<K, L = K, F = fn(&K, &L) -> bool> = Moves<K, Lists<K, L>, Board<K, L, F>>;
pub type TransferOutcome<K, L> = Outcome<K, Lists<K, L>, Place<K, L>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved<K, L> {
    pub key: K,
    pub from: L,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place<K, L> {
    pub from: L,
    pub to: L,
    pub index: usize,
    pub total: usize,
    pub moved: Vec<Moved<K, L>>,
}

pub fn transfer_message<K, L>(
    message: &Message<K, Place<K, L>>,
    label: &str,
    list_label: &str,
) -> String {
    let at = format!(
        "{list_label}, position {} of {}",
        message.place.index + 1,
        message.place.total
    );
    message.format(label, &at, "in")
}

#[derive(Clone, Debug)]
pub struct Board<K, L, F> {
    pub order: Option<Vec<L>>,
    pub disabled: Vec<K>,
    pub group: Vec<K>,
    pub accepts: F,
    /// Where the held items came from. They may always go back there.
    home: Vec<Moved<K, L>>,
}

fn list_with<K: PartialEq, L>(lists: &[(L, Vec<K>)], key: &K) -> Option<usize> {
    lists.iter().position(|(_, items)| items.contains(key))
}

fn list_at<K, L: PartialEq>(lists: &[(L, Vec<K>)], list: &L) -> Option<usize> {
    lists.iter().position(|(name, _)| name == list)
}

fn transferred<K: Clone + PartialEq, L: Clone>(
    lists: &[(L, Vec<K>)],
    keys: &[K],
    to: usize,
    index: usize,
) -> Lists<K, L> {
    let mut next = lists.to_vec();
    for (_, items) in &mut next {
        items.retain(|key| !keys.contains(key));
    }
    let target = &mut next[to].1;
    let index = index.min(target.len());
    target.splice(index..index, keys.iter().cloned());
    next
}

fn gathered<K: Clone + PartialEq, L: Clone>(
    lists: &[(L, Vec<K>)],
    keys: &[K],
    from: usize,
    key: &K,
) -> Lists<K, L> {
    if keys.len() == 1 {
        return lists.to_vec();
    }
    transferred(lists, keys, from, before(&lists[from].1, key, keys))
}

impl<K: Clone + PartialEq, L: Clone + PartialEq, F: Fn(&K, &L) -> bool> Board<K, L, F> {
    fn takes(&self, list: &(L, Vec<K>), keys: &[K]) -> bool {
        keys.iter()
            .all(|key| list.1.contains(key) || (self.accepts)(key, &list.0))
    }

    /// Like `takes`, for items that are held.
    fn welcomes(&self, list: &(L, Vec<K>), keys: &[K]) -> bool {
        let home = |key: &K| {
            let mut home = self.home.iter();
            home.any(|moved| moved.key == *key && moved.from == list.0)
        };
        keys.iter()
            .all(|key| list.1.contains(key) || home(key) || (self.accepts)(key, &list.0))
    }

    fn send(
        &self,
        lists: &[(L, Vec<K>)],
        keys: &[K],
        list: &L,
        index: usize,
        takes: impl Fn(&Self, &(L, Vec<K>), &[K]) -> bool,
    ) -> Option<Lists<K, L>> {
        if let Some(to) = list_at(lists, list) {
            return takes(self, &lists[to], keys).then(|| transferred(lists, keys, to, index));
        }
        if !keys.iter().all(|key| (self.accepts)(key, list)) {
            return None;
        }
        let mut next = lists.to_vec();
        for (_, items) in &mut next {
            items.retain(|key| !keys.contains(key));
        }
        next.push((list.clone(), keys.to_vec()));
        Some(next)
    }

    fn across(
        &self,
        draft: &Draft<K, Lists<K, L>>,
        list: usize,
        index: usize,
        forward: bool,
    ) -> Option<Lists<K, L>> {
        let lists = &draft.value;
        let names: Vec<_> = self.order.as_ref().map_or_else(
            || lists.iter().map(|(name, _)| name).collect(),
            |order| order.iter().collect(),
        );
        let at = names.iter().position(|name| *name == &lists[list].0)?;
        let step: isize = if forward { 1 } else { -1 };
        let mut next = at;
        while let Some(i) = next.checked_add_signed(step).filter(|i| *i < names.len()) {
            next = i;
            if names[i] != &lists[list].0
                && let Some(value) = self.send(lists, &draft.keys, names[i], index, Self::welcomes)
            {
                return Some(value);
            }
        }
        None
    }
}

impl<K: Clone + PartialEq, L: Clone + PartialEq, F: Fn(&K, &L) -> bool> Layout<K, Lists<K, L>>
    for Board<K, L, F>
{
    type Place = Place<K, L>;
    const FOLLOW_POINTER_FOCUS: bool = true;

    fn pick(&mut self, lists: &Lists<K, L>, key: &K) -> Option<(Vec<K>, Lists<K, L>)> {
        let from = list_with(lists, key)?;
        if self.disabled.contains(key) {
            return None;
        }
        let keys: Vec<_> = lists
            .iter()
            .flat_map(|(_, items)| items)
            .filter(|k| {
                *k == key
                    || (self.group.contains(k)
                        && !self.disabled.contains(k)
                        && self.takes(&lists[from], std::slice::from_ref(*k)))
            })
            .cloned()
            .collect();
        let next = gathered(lists, &keys, from, key);
        self.home = lists
            .iter()
            .flat_map(|(list, items)| {
                let held = items.iter().filter(|key| keys.contains(key));
                held.map(|key| Moved {
                    key: key.clone(),
                    from: list.clone(),
                })
            })
            .collect();
        Some((keys, next))
    }

    fn rebase(
        &self,
        draft: &Draft<K, Lists<K, L>>,
        lists: &Lists<K, L>,
    ) -> Option<(Vec<K>, Lists<K, L>)> {
        let from = list_with(lists, &draft.key)?;
        // An item that was disabled since stays behind. The held one is the host's to end.
        let goes = |key: &K| *key == draft.key || !self.disabled.contains(key);
        let keys: Vec<_> = lists
            .iter()
            .flat_map(|(_, items)| items)
            .filter(|key| draft.keys.contains(key) && goes(key))
            .cloned()
            .collect();
        let next = if draft.moved {
            let (name, items) = &draft.value[list_with(&draft.value, &draft.key)?];
            let to = list_at(lists, name)?;
            if !self.welcomes(&lists[to], &keys) {
                return None;
            }
            let index = anchor(items, &draft.keys, &lists[to].1, &keys);
            transferred(lists, &keys, to, index)
        } else {
            gathered(lists, &keys, from, &draft.key)
        };
        Some((keys, next))
    }

    fn locate(
        &self,
        base: &Lists<K, L>,
        draft: &Draft<K, Lists<K, L>>,
        shown: &Lists<K, L>,
    ) -> Place<K, L> {
        let from = list_with(base, &draft.key).unwrap_or_default();
        let to = list_with(shown, &draft.key).unwrap_or_default();
        let (name, items) = &shown[to];
        let moved = base
            .iter()
            .flat_map(|(list, items)| {
                items
                    .iter()
                    .filter(|k| draft.keys.contains(k))
                    .map(|key| Moved {
                        key: key.clone(),
                        from: list.clone(),
                    })
            })
            .collect();
        Place {
            from: base[from].0.clone(),
            to: name.clone(),
            index: items
                .iter()
                .position(|k| *k == draft.key)
                .unwrap_or_default(),
            total: items.len(),
            moved,
        }
    }

    fn step(&mut self, draft: &Draft<K, Lists<K, L>>, event: KeyEvent) -> Option<Lists<K, L>> {
        let lists = &draft.value;
        let list = list_with(lists, &draft.key)?;
        let index = before(&lists[list].1, &draft.key, &draft.keys);
        let to = match event.logical() {
            Key::Up => index.saturating_sub(1),
            Key::Down => index + 1,
            Key::Home => 0,
            Key::End => lists[list].1.len(),
            key @ (Key::Left | Key::Right) if !event.modified => {
                return Some(
                    self.across(draft, list, index, key == Key::Right)
                        .unwrap_or_else(|| lists.clone()),
                );
            }
            Key::Other
            | Key::Space
            | Key::Enter
            | Key::Left
            | Key::Right
            | Key::Escape
            | Key::Tab => return None,
        };
        Some(transferred(lists, &draft.keys, list, to))
    }
}

impl<K: Clone + PartialEq, L: Clone + PartialEq> Transfer<K, L> {
    pub fn new(lists: Lists<K, L>) -> Self {
        Self::with_accepts(lists, |_, _| true)
    }
}

impl<K: Clone + PartialEq, L: Clone + PartialEq, F: Fn(&K, &L) -> bool> Transfer<K, L, F> {
    pub fn with_accepts(lists: Lists<K, L>, accepts: F) -> Self {
        Self::start(
            lists,
            Board {
                order: None,
                disabled: Vec::new(),
                group: Vec::new(),
                accepts,
                home: Vec::new(),
            },
        )
    }

    /// Whether a list would take what is held. Always `true` while nothing is.
    pub fn takes(&self, list: &L) -> bool {
        let Some(draft) = self.draft() else {
            return true;
        };
        match list_at(&draft.value, list) {
            Some(at) => self.options.welcomes(&draft.value[at], &draft.keys),
            None => draft.keys.iter().all(|k| (self.options.accepts)(k, list)),
        }
    }

    pub fn lists(&self) -> &[(L, Vec<K>)] {
        self.shown()
    }

    pub fn move_to(&mut self, list: &L, index: usize) -> TransferOutcome<K, L> {
        let Some(draft) = self.draft() else {
            return Outcome::default();
        };
        let options = &self.options;
        let value = options.send(&draft.value, &draft.keys, list, index, Board::welcomes);
        let Some(value) = value else {
            return Outcome::default();
        };
        self.update(value)
    }

    pub fn move_item(&self, key: &K, list: &L, index: usize) -> TransferOutcome<K, L> {
        let lists = self.latest();
        if list_with(lists, key).is_none() {
            return Outcome::default();
        }
        let keys = std::slice::from_ref(key);
        let Some(value) = self.options.send(lists, keys, list, index, Board::takes) else {
            return Outcome::default();
        };
        self.imperative(key, value)
    }

    pub fn pointer_move(
        &mut self,
        point: Point,
        list_rect: impl Fn(&L) -> Option<Rect>,
        item_rect: impl Fn(&K) -> Option<Rect>,
    ) -> TransferOutcome<K, L> {
        let Some(draft) = self.pointer() else {
            return Outcome::default();
        };
        let nearest = draft
            .value
            .iter()
            .enumerate()
            .filter_map(|(i, (name, _))| {
                let [x, y, w, h] = list_rect(name)?;
                let dx = (x - point[0]).max(point[0] - x - w).max(0.0);
                let dy = (y - point[1]).max(point[1] - y - h).max(0.0);
                Some((i, dx.hypot(dy)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((to, _)) = nearest else {
            return Outcome::default();
        };
        let list = &draft.value[to];
        if !self.options.welcomes(list, &draft.keys) {
            return Outcome::default();
        }
        let mut next = f32::INFINITY;
        let mut middles = Vec::new();
        let mut first = 0;
        for key in list.1.iter().rev().filter(|k| !draft.keys.contains(k)) {
            if let Some([_, top, _, height]) = item_rect(key) {
                next = top + height / 2.0;
                first = middles.len() + 1;
            }
            middles.push(next);
        }
        if first > 0 {
            middles[first..].fill(f32::NEG_INFINITY);
        }
        let index = drop_index(&middles, point[1], false);
        self.update(transferred(&draft.value, &draft.keys, to, index))
    }
}
