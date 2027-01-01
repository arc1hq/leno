//! Suggestions that open at the caret after `@`, `/` or another trigger, and
//! narrow as someone types on.
//!
//! Keyboard focus stays in the text. Report the text and caret with
//! [`Input::Text`], draw the rows of [`TriggerMenu::shown`] at the start of the
//! [match](TriggerMenu::active) while there is one, and write what
//! [`Event::Choose`] reports. The best match is always highlighted. While
//! nothing is, the arrow keys, Return and Tab belong to the text.
//!
//! ```
//! use leno::behavior::{filter::{Item, Row}, trigger::Rule};
//! use leno::pattern::trigger_menu::{Event, Input, TriggerMenu};
//!
//! let people = [
//!     Row::Item(Item::new("ada", "Ada Lovelace")),
//!     Row::Item(Item::new("alan", "Alan Turing")),
//! ];
//! let mut menu = TriggerMenu::new([Rule::new("@")]);
//! let mut text = "Ask @al".to_owned();
//! menu.on(Input::Text { text: text.clone(), caret: Some(7), by_user: true }, &people);
//! assert_eq!(menu.highlight(&people), Some("alan"));
//!
//! let events = menu.on(Input::Return, &people);
//! let [Event::Choose { key, found }] = events.as_slice() else { unreachable!() };
//! let edit = menu.write(found, &format!("@{key}")).unwrap();
//! edit.apply(&mut text);
//! assert_eq!(text, "Ask @alan ");
//! assert!(menu.active().is_none());
//! ```

#[cfg(test)]
mod tests;

use crate::behavior::filter::{Matching, Row, differs, rank};
use crate::behavior::listbox::{
    Effect, Event as Moved, Filtered, Focus, Input as List, Listbox, Reveal,
};
use crate::behavior::roving::Nav;
use crate::behavior::trigger::{Edit, Match, Rule, Trigger};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<K> {
    /// The text or the caret changed. Leave this out while an input method
    /// composes, and send it once the composition ends.
    Text {
        text: String,
        /// `None` while a range is selected.
        caret: Option<usize>,
        /// Undo and edits by the app do not open the list.
        by_user: bool,
    },
    /// Open the list at the caret, also after Escape.
    Open,
    Nav(Nav),
    Point(K),
    Press(K),
    /// Return or Tab.
    Return,
    Escape,
    /// The text lost focus.
    Blur,
    RowsChanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    /// The list closed. Pass what the choice writes to [`TriggerMenu::write`].
    Choose {
        key: K,
        /// The trigger and query that the choice replaces.
        found: Match,
    },
    Show(Reveal<K>),
}

#[derive(Clone, Debug)]
pub struct TriggerMenu<K> {
    text: String,
    caret: Option<usize>,
    trigger: Trigger,
    matching: Matching,
    list: Listbox<K>,
}

impl<K: Clone + PartialEq> TriggerMenu<K> {
    pub fn new(rules: impl Into<Vec<Rule>>) -> Self {
        Self {
            text: String::new(),
            caret: None,
            trigger: Trigger::new(rules),
            matching: Matching::default(),
            list: Listbox::looping()
                .keeps_one_lit()
                .with_focus(Focus::Virtual),
        }
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered,
    /// and send [`Input::RowsChanged`] when they arrive.
    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.matching = matching;
        self
    }

    pub fn rules(&self) -> &[Rule] {
        self.trigger.rules()
    }

    /// What the list is open for. Its `rule` tells which rows to pass.
    pub fn active(&self) -> Option<&Match> {
        self.trigger.active()
    }

    /// The trigger and query as they stand in the text, to measure them.
    pub fn typed(&self) -> Option<&str> {
        self.text.get(self.active()?.range.clone())
    }

    /// Whether the last [`Input::Text`] said the same.
    pub fn is_at(&self, text: &str, caret: Option<usize>) -> bool {
        self.text == text && self.caret == caret
    }

    /// The rows that match the query, best first. None while the list is closed.
    pub fn shown<'a>(&self, rows: &[Row<'a, K>]) -> Filtered<'a, K> {
        match self.active() {
            Some(found) => rank(self.matching, &found.query, rows),
            None => rank(self.matching, "", &[]),
        }
    }

    pub fn highlight(&self, rows: &[Row<'_, K>]) -> Option<K> {
        self.highlight_in(&self.shown(rows))
    }

    /// The highlight among rows from [`TriggerMenu::shown`], without matching again.
    pub fn highlight_in(&self, shown: &Filtered<'_, K>) -> Option<K> {
        self.list.lit(&shown.collection()).cloned()
    }

    /// The edit that puts `with` and one space in place of the trigger and query.
    /// Apply it to the field. `None` if the text has changed too much since.
    pub fn write(&mut self, found: &Match, with: &str) -> Option<Edit> {
        let edit = found.insert(&self.text, with);
        if !edit.apply(&mut self.text) {
            return None;
        }
        self.caret = Some(edit.end());
        self.trigger.edited(&edit, &self.text, self.caret, false);
        Some(edit)
    }

    pub fn on(&mut self, input: Input<K>, rows: &[Row<'_, K>]) -> Vec<Event<K>> {
        match input {
            Input::Text {
                text,
                caret,
                by_user,
            } => self.follow(text, caret, by_user),
            Input::Open => {
                let opens = self
                    .caret
                    .is_some_and(|caret| self.trigger.open(&self.text, caret));
                if opens { self.top() } else { Vec::new() }
            }
            Input::Escape => {
                self.trigger.dismiss();
                Vec::new()
            }
            Input::Blur => {
                self.trigger.take();
                Vec::new()
            }
            Input::RowsChanged => {
                let lit = self.list.held().cloned();
                let mut events = self.list(Moved::RowsChanged, rows);
                if lit.is_some() && self.list.held().is_none() {
                    events.push(Event::Show(Reveal::Start));
                }
                events
            }
            Input::Nav(nav) => self.list(List::Nav(nav), rows),
            Input::Point(key) => self.list(List::Point(key), rows),
            Input::Press(key) => self.list(List::Press(key), rows),
            Input::Return => self.list(List::Activate, rows),
        }
    }

    fn follow(&mut self, text: String, caret: Option<usize>, by_user: bool) -> Vec<Event<K>> {
        let place = |found: &Match| (found.rule, found.range.start, found.query.clone());
        let was = self.active().map(place);
        if text == self.text {
            self.trigger.moved(&text, caret);
        } else {
            let edit = match caret {
                Some(caret) => Edit::ending_at(&self.text, &text, caret),
                None => Edit::between(&self.text, &text),
            };
            self.trigger.edited(&edit, &text, caret, by_user);
        }
        (self.text, self.caret) = (text, caret);
        let now = self.active().map(place);
        let same = match (&was, &now) {
            (Some(was), Some(now)) => {
                was.0 == now.0 && was.1 == now.1 && !differs(self.matching, &was.2, &now.2)
            }
            (_, None) => true,
            (None, Some(_)) => false,
        };
        if same { Vec::new() } else { self.top() }
    }

    fn top(&mut self) -> Vec<Event<K>> {
        self.list.hold(None);
        vec![Event::Show(Reveal::Start)]
    }

    fn list(&mut self, event: impl Into<Moved<K>>, rows: &[Row<'_, K>]) -> Vec<Event<K>> {
        if self.active().is_none() {
            return Vec::new();
        }
        let rows = self.shown(rows).collection();
        let update = self.list.update(event, &rows);
        let events = update
            .effects
            .into_iter()
            .filter_map(|effect| match effect {
                Effect::Reveal(reveal) => Some(Event::Show(reveal)),
                Effect::Activate(key) => {
                    let found = self.trigger.pick()?;
                    Some(Event::Choose { key, found })
                }
            });
        events.collect()
    }
}
