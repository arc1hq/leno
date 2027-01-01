#![doc = include_str!("../../docs/board.md")]

#[cfg(test)]
mod tests;

use crate::behavior::reorder::{Handling, Key, KeyEvent, Outcome, Phase, Proposal, Source};
use crate::behavior::transfer::{Lists, Transfer};
use crate::{Ms, Point, Rect};

pub use crate::behavior::transfer::{Moved, Place, transfer_message};

pub type Message<K, L> = crate::behavior::reorder::Message<K, Place<K, L>>;

/// A finished move for the host to save. `value` holds every list as it would be.
pub type Change<K, L> = Proposal<K, Lists<K, L>, Place<K, L>>;

type Accepts<K, L> = Box<dyn Fn(&K, &L) -> bool>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K, L> {
    /// Scroll to a card that the keyboard reached.
    Show(K),
    Open(K),
    /// Announce a step or a result. See [`transfer_message`].
    Say(Message<K, L>),
    /// Save a move. Until the lists passed to [`Board::sync`] have it, the cards
    /// stay where they were dropped for a second.
    Move(Change<K, L>),
}

/// Columns of cards with one current card.
pub struct Board<K, L> {
    moves: Transfer<K, L, Accepts<K, L>>,
    current: Option<K>,
    /// The column and row of the current card, for when it goes away.
    near: (usize, usize),
    selected: Vec<K>,
    /// The last move that the host has not answered.
    sent: Option<Message<K, L>>,
}

impl<K: Clone + PartialEq, L: Clone + PartialEq> Default for Board<K, L> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + PartialEq, L: Clone + PartialEq> Board<K, L> {
    pub fn new() -> Self {
        Self {
            moves: Transfer::with_accepts(Vec::new(), Box::new(|_, _| true)),
            current: None,
            near: (0, 0),
            selected: Vec::new(),
            sent: None,
        }
    }

    /// The cards to draw, with a held card where it would land.
    pub fn lists(&self) -> &[(L, Vec<K>)] {
        self.moves.lists()
    }

    /// The card that the next key acts on.
    pub fn current(&self) -> Option<&K> {
        self.current.as_ref()
    }

    pub fn selected(&self) -> &[K] {
        &self.selected
    }

    /// Select cards from the host.
    pub fn select(&mut self, keys: Vec<K>) {
        self.selected = keys;
    }

    /// The cards that move, in order, and the one that was picked up.
    pub fn held(&self) -> Option<(&[K], &K)> {
        let draft = self.moves.draft()?;
        Some((&draft.keys, &draft.key))
    }

    pub fn is_held(&self, key: &K) -> bool {
        self.moves.moving(key)
    }

    /// Whether a pointer holds cards, and not the keyboard.
    pub fn dragging(&self) -> bool {
        self.moves.draft().is_some_and(|d| d.source.pointer())
    }

    /// Whether a column would take the held cards. Always `true` while none is held.
    pub fn takes(&self, list: &L) -> bool {
        self.moves.takes(list)
    }

    /// When to call [`Self::wake`].
    pub fn wake_at(&self) -> Option<Ms> {
        self.moves.wake_at()
    }

    /// Ask which column takes which card. This is checked again on every [`Self::sync`].
    pub fn accept(&mut self, accepts: impl Fn(&K, &L) -> bool + 'static) {
        self.moves.options.accepts = Box::new(accepts);
    }

    /// Take in the host's lists, before every draw. A move that no longer fits ends.
    pub fn sync(&mut self, lists: Lists<K, L>, disabled: Vec<K>, now: Ms) -> Vec<Event<K, L>> {
        self.settle(|moves| {
            moves.options.disabled = disabled;
            moves.sync(lists, now);
        })
    }

    /// Put back every move that the host has not saved yet.
    pub fn refuse(&mut self) -> Vec<Event<K, L>> {
        let due = self.moves.wake_at();
        due.map_or_else(Vec::new, |due| self.wake(due))
    }

    /// Put back a move that the host left unanswered for too long.
    pub fn wake(&mut self, now: Ms) -> Vec<Event<K, L>> {
        self.settle(|moves| moves.wake(now))
    }

    fn settle(
        &mut self,
        change: impl FnOnce(&mut Transfer<K, L, Accepts<K, L>>),
    ) -> Vec<Event<K, L>> {
        let held = self.held().map(|(keys, key)| (key.clone(), keys.len()));
        change(&mut self.moves);
        self.moves.rebase();
        let mut events = Vec::new();
        if let Some((key, count)) = held {
            if !self.enabled(&key) {
                self.moves.cancel();
            }
            if self.moves.draft().is_none() {
                events.extend(self.back(key, count));
            }
        }
        events.extend(self.answered());
        // Forget selected cards that went away or were disabled.
        let (lists, disabled) = (self.moves.lists(), &self.moves.options.disabled);
        self.selected
            .retain(|key| !disabled.contains(key) && find(lists, key).is_some());
        self.recover();
        events
    }

    /// Keyboard focus arrived.
    pub fn focus(&mut self) -> Vec<Event<K, L>> {
        if self.current.is_none() {
            let lists = self.moves.lists();
            let chosen = lists.iter().flat_map(|(_, cards)| cards);
            let chosen = chosen.clone().find(|key| self.selected.contains(key));
            let first = lists.iter().find_map(|(_, cards)| self.near(cards, 0));
            self.current = chosen.cloned().or(first);
            self.recover();
        }
        self.current.iter().cloned().map(Event::Show).collect()
    }

    /// Focus left, which puts back what the keyboard held.
    pub fn blur(&mut self) -> Vec<Event<K, L>> {
        let out = self.moves.focus_left();
        self.report(out)
    }

    /// Space picks the current card up and drops it. Enter opens it. Arrows move
    /// a held card, or go to another one.
    pub fn key(&mut self, event: impl Into<KeyEvent>, now: Ms) -> (Handling, Vec<Event<K, L>>) {
        let event = event.into();
        if self.dragging() {
            let cancel = event.key == Key::Escape;
            let events = if cancel {
                self.release(true, now)
            } else {
                Vec::new()
            };
            return (Handling::Prevent, events);
        }
        if self.moves.draft().is_none() {
            return self.navigate(event, now);
        }
        let Some(current) = self.current.clone() else {
            return (Handling::Pass, Vec::new());
        };
        let out = self.moves.keydown(&current, event, now);
        (out.handling, self.report(out))
    }

    fn navigate(&mut self, event: KeyEvent, now: Ms) -> (Handling, Vec<Event<K, L>>) {
        let pass = (Handling::Pass, Vec::new());
        if event.prevented || event.modified {
            return pass;
        }
        if event.key == Key::Escape {
            if self.selected.is_empty() {
                return pass;
            }
            self.selected.clear();
            return (Handling::PreventAndStop, Vec::new());
        }
        let Some(current) = self.current.clone() else {
            return match event.key {
                Key::Tab | Key::Other | Key::Escape => pass,
                Key::Space
                | Key::Enter
                | Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
                | Key::Home
                | Key::End => match self.focus() {
                    shown if shown.is_empty() => pass,
                    shown => (Handling::Prevent, shown),
                },
            };
        };
        let to = match event.logical() {
            Key::Space => {
                self.gather(&current);
                let out = self.moves.keydown(&current, event, now);
                return (out.handling, self.report(out));
            }
            Key::Enter => return (Handling::Prevent, vec![Event::Open(current)]),
            Key::Up => self.along(|row, at| row < at, true),
            Key::Down => self.along(|row, at| row > at, false),
            Key::Home => self.along(|_, _| true, false),
            Key::End => self.along(|_, _| true, true),
            Key::Left => self.beside(false),
            Key::Right => self.beside(true),
            Key::Tab | Key::Other | Key::Escape => return pass,
        };
        if let Some(to) = to {
            self.current = Some(to);
            self.recover();
        }
        let shown = self.current.iter().cloned().map(Event::Show);
        (Handling::Prevent, shown.collect())
    }

    /// Add the current card to the selection, or take it out.
    pub fn toggle(&mut self) {
        if let Some(key) = self.current.clone().filter(|_| self.held().is_none()) {
            self.flip(key);
        }
    }

    fn flip(&mut self, key: K) {
        if self.selected.contains(&key) {
            self.selected.retain(|k| *k != key);
        } else {
            self.selected.push(key);
        }
    }

    /// A click opens a card. With `select` it changes the selection instead.
    pub fn press(&mut self, key: &K, select: bool) -> Vec<Event<K, L>> {
        if !self.reaches(key) || self.dragging() {
            return Vec::new();
        }
        let mut events = self.blur();
        self.current = Some(key.clone());
        self.recover();
        if select {
            self.flip(key.clone());
        } else {
            self.selected.clear();
            events.push(Event::Open(key.clone()));
        }
        events
    }

    /// A pointer that pressed a card began to drag it. Selected cards move together.
    pub fn grab(&mut self, key: &K) -> Vec<Event<K, L>> {
        if !self.reaches(key) {
            return Vec::new();
        }
        // The card stays current without focus of its own, so nothing scrolls to it.
        let source = Source::Pointer { focused: false };
        let mut events = self.blur();
        self.gather(key);
        let out = self.moves.pick_up(key, source);
        if out.message.is_some() {
            self.current = Some(key.clone());
        }
        events.extend(self.report(out));
        events
    }

    /// Follow the pointer. Measure what is on the screen now, and leave out the rest.
    pub fn drag(
        &mut self,
        point: Point,
        list: impl Fn(&L) -> Option<Rect>,
        card: impl Fn(&K) -> Option<Rect>,
    ) -> Vec<Event<K, L>> {
        let out = self.moves.pointer_move(point, list, card);
        self.report(out)
    }

    /// The pointer let go.
    pub fn release(&mut self, cancelled: bool, now: Ms) -> Vec<Event<K, L>> {
        let out = self.moves.pointer_end(cancelled, now);
        self.report(out)
    }

    fn report(&mut self, out: Outcome<K, Lists<K, L>, Place<K, L>>) -> Vec<Event<K, L>> {
        let mut events = Vec::new();
        self.recover();
        if out.refocus {
            events.extend(self.current.iter().cloned().map(Event::Show));
        }
        if let Some(message) = out.message {
            if out.proposal.is_some() {
                self.sent = Some(message.clone());
            }
            events.push(Event::Say(message));
        }
        // Last, so that the host may refuse at once.
        events.extend(out.proposal.map(Event::Move));
        events
    }

    /// What to say once the host answered the last move, if it refused.
    fn answered(&mut self) -> Option<Event<K, L>> {
        if self.moves.wake_at().is_some() {
            return None;
        }
        let Message {
            key, count, place, ..
        } = self.sent.take()?;
        let lists = self.moves.latest();
        let (list, row) = find(lists, &key)?;
        // Within one column only the row tells whether the move was saved.
        let saved = lists[list].0 == place.to && (place.from != place.to || row == place.index);
        if saved { None } else { self.back(key, count) }
    }

    /// Say where a card is after its move failed.
    fn back(&self, key: K, count: usize) -> Option<Event<K, L>> {
        let lists = self.moves.latest();
        let (list, index) = find(lists, &key)?;
        let (name, cards) = &lists[list];
        Some(Event::Say(Message {
            phase: Phase::Cancel,
            place: Place {
                from: name.clone(),
                to: name.clone(),
                index,
                total: cards.len(),
                moved: Vec::new(),
            },
            key,
            count,
        }))
    }

    fn gather(&mut self, key: &K) {
        self.moves.options.group = if self.selected.contains(key) {
            self.selected.clone()
        } else {
            Vec::new()
        };
    }

    fn enabled(&self, key: &K) -> bool {
        !self.moves.options.disabled.contains(key)
    }

    fn reaches(&self, key: &K) -> bool {
        self.enabled(key) && find(self.moves.lists(), key).is_some()
    }

    /// Remember where the current card is. If it is gone, take the nearest one.
    fn recover(&mut self) {
        let Some(key) = &self.current else { return };
        let lists = self.moves.lists();
        // A card that is being moved stays current whatever happens to it.
        if let Some(at) = find(lists, key).filter(|_| self.enabled(key) || self.is_held(key)) {
            self.near = at;
            return;
        }
        let (list, row) = self.near;
        let list = list.min(lists.len());
        let after = lists.iter().skip(list);
        let before = lists.iter().take(list).rev();
        let mut nearest = after.chain(before);
        self.current = nearest.find_map(|(_, cards)| self.near(cards, row));
        if let Some(at) = self.current.as_ref().and_then(|key| find(lists, key)) {
            self.near = at;
        }
    }

    /// The enabled card nearest to a row, the lower one of two.
    fn near(&self, cards: &[K], row: usize) -> Option<K> {
        let rows = cards.iter().enumerate();
        let rows = rows.filter(|(_, key)| self.enabled(key));
        rows.min_by_key(|(at, _)| (at.abs_diff(row), *at < row))
            .map(|(_, key)| key.clone())
    }

    /// The first enabled card of this column that `wanted` picks by its row.
    fn along(&self, wanted: impl Fn(usize, usize) -> bool, end: bool) -> Option<K> {
        let (list, row) = self.near;
        let (_, cards) = self.moves.lists().get(list)?;
        let mut rows = cards
            .iter()
            .enumerate()
            .filter(|(at, key)| wanted(*at, row) && self.enabled(key))
            .map(|(_, key)| key);
        if end { rows.next_back() } else { rows.next() }.cloned()
    }

    /// The card at about this row in the next column that has one.
    fn beside(&self, forward: bool) -> Option<K> {
        let (list, row) = self.near;
        let lists = self.moves.lists();
        let near = |(_, cards): &(L, Vec<K>)| self.near(cards, row);
        if forward {
            lists.iter().skip(list + 1).find_map(near)
        } else {
            lists.iter().take(list).rev().find_map(near)
        }
    }
}

/// The column and row of a card.
fn find<K: PartialEq, L>(lists: &[(L, Vec<K>)], key: &K) -> Option<(usize, usize)> {
    lists.iter().enumerate().find_map(|(list, (_, cards))| {
        let row = cards.iter().position(|card| card == key)?;
        Some((list, row))
    })
}
