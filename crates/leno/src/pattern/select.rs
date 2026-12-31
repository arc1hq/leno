// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

use crate::Ms;
use crate::behavior::choice::Mode;
use crate::behavior::collection::{self, Collection};
use crate::behavior::listbox::{self, Effect, Listbox, Reveal};
use crate::behavior::popup::{Popup, Reason};
use crate::behavior::roving::Nav;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a> {
    pub label: &'a str,
    pub enabled: bool,
    pub chosen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct List<'a> {
    pub items: &'a [Item<'a>],
    pub mode: Mode,
    pub read_only: bool,
}

impl<'a> List<'a> {
    fn enabled(&self, at: usize) -> bool {
        self.items.get(at).is_some_and(|item| item.enabled)
    }

    fn chosen(&self) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.chosen && item.enabled)
    }

    fn rows(&self) -> Collection<'a, usize> {
        let items = self.items.iter().enumerate();
        items
            .map(|(at, item)| {
                collection::Item::new(at)
                    .label(item.label)
                    .enabled(item.enabled)
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    First,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Space,
    Type(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Key(Key),
    Press,
    List(listbox::Input<usize>),
    Rest(usize),
    Dismiss(Reason),
}

impl Input {
    /// Translate a listbox keystroke for a select trigger. Closed triggers
    /// pass unhandled navigation to their host and use typeahead directly.
    pub fn from_key(input: listbox::Input<usize>, open: bool) -> Option<Self> {
        use listbox::Input as ListInput;
        match input {
            ListInput::Point(_)
            | ListInput::Leave
            | ListInput::Press(_)
            | ListInput::Light(_)
            | ListInput::Reset
            | ListInput::Show => None,
            key if open => Some(Self::List(key)),
            ListInput::Nav(Nav::First | Nav::Last) => Some(Self::List(input)),
            ListInput::Nav(Nav::Next) => Some(Self::Key(Key::Down)),
            ListInput::Nav(Nav::Previous) => Some(Self::Key(Key::Up)),
            ListInput::Type { c, .. } => Some(Self::Key(Key::Type(c))),
            ListInput::Space { .. } => Some(Self::Key(Key::Space)),
            ListInput::Activate => Some(Self::Press),
            ListInput::Nav(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Pass,
    Stay,
    Show(Reveal<usize>),
    Open,
    Close(Reason),
    Choose { at: usize, close: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Select {
    popup: Popup<()>,
    list: Listbox<usize>,
    rested: Option<usize>,
}

impl Default for Select {
    fn default() -> Self {
        Select {
            popup: Popup::default(),
            list: Select::listbox(),
            rested: None,
        }
    }
}

impl Select {
    pub fn opened(list: List<'_>, how: Opened) -> Select {
        let mut select = Select::default();
        select.open(list, how, Reason::Imperative);
        select
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn reason(&self) -> Reason {
        self.popup.reason()
    }

    pub fn highlight(&self) -> Option<usize> {
        self.list.held().copied().filter(|_| self.is_open())
    }

    pub fn lit(&self) -> Option<usize> {
        self.highlight().filter(|_| !self.list.pointed())
    }

    pub fn active(&self) -> Option<usize> {
        if self.list.pointed() {
            self.rested.filter(|&at| self.highlight() == Some(at))
        } else {
            self.highlight()
        }
    }

    /// Preserve the open highlight across a reorder, insertion, or filter.
    ///
    /// Pass the keys at the last render and the keys in the new list's order.
    /// A missing, ambiguous, or disabled destination clears the highlight so
    /// Enter cannot choose a replacement row. This never commits a selection.
    pub fn reconcile<K: PartialEq>(
        &mut self,
        old_keys: &[K],
        new_keys: &[K],
        list: List<'_>,
    ) -> Option<usize> {
        let old = self.highlight()?;
        let next = old_keys.get(old).and_then(|key| {
            if new_keys.len() != list.items.len() || unique_index(old_keys, key) != Some(old) {
                return None;
            }
            unique_index(new_keys, key).filter(|&at| list.enabled(at))
        });
        if next != Some(old) {
            self.clear_highlight();
            self.list.hold(next);
        }
        next
    }

    fn clear_highlight(&mut self) {
        self.rested = None;
        self.list = Self::listbox();
    }

    pub fn close(&mut self, reason: Reason) -> Act {
        if !self.is_open() {
            return Act::Stay;
        }
        self.popup.close(reason);
        self.clear_highlight();
        Act::Close(reason)
    }

    pub fn on(&mut self, input: Input, list: List<'_>, now: Ms) -> Act {
        if self.highlight().is_some_and(|at| !list.enabled(at)) {
            self.clear_highlight();
        }
        match (input, self.is_open()) {
            (Input::Key(key), false) => self.closed_key(key, list, now),
            (Input::Key(key), true) => self.open_key(key, list, now),
            (Input::Press, false) => {
                self.open(list, Opened::First, Reason::TriggerPress);
                Act::Open
            }
            (Input::Press, true) => self.close(Reason::TriggerPress),
            (Input::List(input), true) => self.listed(input, list),
            (Input::List(input @ listbox::Input::Nav(Nav::First | Nav::Last)), false) => {
                self.open(list, Opened::First, Reason::TriggerPress);
                self.listed(input, list);
                Act::Open
            }
            (Input::Rest(at), true) => {
                if self.list.pointed() && self.highlight() == Some(at) {
                    self.rested = Some(at);
                }
                Act::Stay
            }
            (Input::Dismiss(reason), true) => self.close(reason),
            (Input::List(_) | Input::Rest(_) | Input::Dismiss(_), false) => Act::Stay,
        }
    }

    fn listbox() -> Listbox<usize> {
        Listbox::stopping()
    }

    fn open(&mut self, list: List<'_>, how: Opened, reason: Reason) {
        self.popup.open((), reason);
        self.clear_highlight();
        let rows = list.rows();
        let start = list.chosen().or_else(|| match how {
            Opened::First => rows.first(),
            Opened::Last => rows.last(),
        });
        self.list.hold(start);
    }

    fn closed_key(&mut self, key: Key, list: List<'_>, now: Ms) -> Act {
        let key = match key {
            Key::Space if self.list.typing(now) => Key::Type(' '),
            Key::Up | Key::Down | Key::Space | Key::Type(_) => key,
        };
        match key {
            Key::Down | Key::Space => {
                self.open(list, Opened::First, Reason::TriggerPress);
                Act::Open
            }
            Key::Up => {
                self.open(list, Opened::Last, Reason::TriggerPress);
                Act::Open
            }
            Key::Type(c) if list.mode == Mode::Single && !list.read_only => {
                let from = list.items.iter().position(|item| item.chosen);
                self.list.hold(from);
                let effects = self.list.on(listbox::Input::Type { c, now }, &list.rows());
                if c == ' ' && effects.is_empty() {
                    self.open(list, Opened::First, Reason::TriggerPress);
                    return Act::Open;
                }
                let found = self.list.held().copied();
                self.list.hold(None);
                match found {
                    Some(at) if Some(at) != from => Act::Choose { at, close: false },
                    Some(_) | None => Act::Stay,
                }
            }
            Key::Type(_) => Act::Pass,
        }
    }

    fn open_key(&mut self, key: Key, list: List<'_>, now: Ms) -> Act {
        let input = match key {
            Key::Up => listbox::Input::Nav(Nav::Previous),
            Key::Down => listbox::Input::Nav(Nav::Next),
            Key::Space => listbox::Input::Space { now },
            Key::Type(c) => listbox::Input::Type { c, now },
        };
        self.listed(input, list)
    }

    fn listed(&mut self, input: listbox::Input<usize>, list: List<'_>) -> Act {
        let before = self.list.held().copied();
        let effects = self.list.on(input, &list.rows());
        if self.list.held().copied() != before || !self.list.pointed() {
            self.rested = None;
        }
        let mut act = Act::Stay;
        for effect in effects {
            act = match effect {
                Effect::Reveal(reveal) => Act::Show(reveal),
                Effect::Activate(at) => self.choose(at, list),
            };
        }
        act
    }

    fn choose(&mut self, at: usize, list: List<'_>) -> Act {
        if !list.enabled(at) || list.read_only {
            return Act::Stay;
        }
        match list.mode {
            Mode::Single => {
                self.close(Reason::ItemPress);
                Act::Choose { at, close: true }
            }
            Mode::Multiple => Act::Choose { at, close: false },
        }
    }
}

fn unique_index<K: PartialEq>(keys: &[K], key: &K) -> Option<usize> {
    let index = keys.iter().position(|candidate| candidate == key)?;
    (!keys[index + 1..].contains(key)).then_some(index)
}
