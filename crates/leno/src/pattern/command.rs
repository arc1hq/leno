// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! A list of commands that a search field ranks as someone types.
//!
//! Keyboard focus stays in the field. The best match is always highlighted, so
//! Return runs it. Draw the rows of [`Command::shown`] and send every event with
//! the full set of rows.
//!
//! ```
//! use leno::behavior::filter::{Item, Row};
//! use leno::pattern::command::{Command, Event, Input};
//!
//! let rows = [
//!     Row::Item(Item::new("new", "New file")),
//!     Row::Item(Item::new("theme", "Change theme").search("dark light")),
//! ];
//! let mut command = Command::new();
//! command.on(Input::Edit("dark".into()), &rows);
//! assert_eq!(command.highlight(&rows), Some("theme"));
//! assert_eq!(command.on(Input::Return, &rows), [Event::Run("theme")]);
//! ```

#[cfg(test)]
mod tests;

use crate::behavior::filter::{Matching, Row, differs, rank};
use crate::behavior::listbox::{
    Effect, Event as Moved, Filtered, Focus, Input as List, Listbox, Reveal,
};
use crate::behavior::roving::Nav;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<K> {
    Edit(String),
    Nav(Nav),
    Point(K),
    Press(K),
    Return,
    Escape,
    /// Backspace. In an empty field it asks for the page before.
    Back,
    RowsChanged,
    /// Empty the field and return to the top, as when a palette opens.
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    Run(K),
    Show(Reveal<K>),
    /// Replace the text in the field.
    Text(String),
    /// Leave a nested page.
    Back,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command<K> {
    text: String,
    matching: Matching,
    list: Listbox<K>,
}

impl<K: Clone + PartialEq> Default for Command<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + PartialEq> Command<K> {
    pub fn new() -> Self {
        Self {
            text: String::new(),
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

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The matching rows, best first. Groups stay together. An item's `search`
    /// text adds keywords to its label.
    pub fn shown<'a>(&self, rows: &[Row<'a, K>]) -> Filtered<'a, K> {
        rank(self.matching, &self.text, rows)
    }

    pub fn highlight(&self, rows: &[Row<'_, K>]) -> Option<K> {
        self.highlight_in(&self.shown(rows))
    }

    /// The highlight among rows from [`Command::shown`], without matching again.
    pub fn highlight_in(&self, shown: &Filtered<'_, K>) -> Option<K> {
        self.list.lit(&shown.collection()).cloned()
    }

    pub fn on(&mut self, input: Input<K>, rows: &[Row<'_, K>]) -> Vec<Event<K>> {
        match input {
            Input::Edit(text) => {
                let changed = differs(self.matching, &self.text, &text);
                self.text = text;
                if changed { self.top() } else { Vec::new() }
            }
            Input::Back if self.text.is_empty() => vec![Event::Back],
            Input::Back => Vec::new(),
            Input::Reset => {
                let mut events = self.top();
                if !self.text.is_empty() {
                    self.text.clear();
                    events.push(Event::Text(String::new()));
                }
                events
            }
            Input::Escape => vec![Event::Close],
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

    fn top(&mut self) -> Vec<Event<K>> {
        self.list.hold(None);
        vec![Event::Show(Reveal::Start)]
    }

    fn list(&mut self, event: impl Into<Moved<K>>, rows: &[Row<'_, K>]) -> Vec<Event<K>> {
        let rows = self.shown(rows).collection();
        let update = self.list.update(event, &rows);
        update
            .effects
            .into_iter()
            .map(|effect| match effect {
                Effect::Reveal(reveal) => Event::Show(reveal),
                Effect::Activate(key) => Event::Run(key),
            })
            .collect()
    }
}
