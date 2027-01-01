// SPDX-License-Identifier: MIT-0

//! A text field that suggests ways to finish what is typed.

use super::combobox::Combobox;
use super::field::field_options;
use super::style::{Part, Theme};
use leno_rune::{async_options::AsyncOptions, combobox};
use rune::{El, TextEdit, Tx};

pub use leno_rune::combobox::{Input, Item, Matching, Row};

/// Any text, with an open list while suggestions match it.
#[derive(Clone, Debug)]
pub struct Model(combobox::Model);

impl Default for Model {
    fn default() -> Self {
        Self::new("")
    }
}

impl Model {
    pub fn new(text: impl Into<String>) -> Self {
        Self(combobox::Model::free(text))
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered,
    /// and send [`Input::RowsChanged`] when they arrive.
    #[must_use]
    pub fn matching(self, matching: Matching) -> Self {
        Self(self.0.matching(matching))
    }

    pub fn value(&self) -> &str {
        self.0.text()
    }

    /// Replace the text and close the list.
    pub fn set(&mut self, text: &str) {
        self.0.set_text(text);
    }

    pub fn edit(&self) -> &TextEdit {
        self.0.edit()
    }

    pub fn is_open(&self) -> bool {
        self.0.is_open()
    }

    /// The suggestion that an arrow key or the pointer reached.
    pub fn highlight(&self) -> Option<&String> {
        self.0.highlight()
    }

    pub fn close(&mut self, rows: &[Row<'_, String>], tx: &mut Tx) {
        self.0.close(rows, tx);
    }

    /// Load the suggestions from `source`, which then follows the text and loads
    /// more as the end comes near. Call this from the app's poll hook. When it
    /// returns true, send [`Input::RowsChanged`] with rows built from the source.
    pub fn poll<T: Send + 'static, E: Send + 'static>(
        &mut self,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        self.0.poll(source, tx)
    }

    /// Apply an input to the field with this `id`. Returns true when the text changed.
    pub fn on(
        &mut self,
        id: &str,
        input: Input<String>,
        rows: &[Row<'_, String>],
        tx: &mut Tx,
    ) -> bool {
        self.0.on(id, input, rows, tx)
    }
}

/// A field whose suggestions appear while typing. Nothing is lit until an arrow
/// key moves into the list, so Return keeps the text as typed.
#[must_use]
pub struct Autocomplete<'a> {
    field: Combobox<'a>,
}

impl<'a> Autocomplete<'a> {
    /// The parts derive their keys as in [`Combobox::new`].
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Combobox::new(key, name).suggestions(),
        }
    }

    /// Name the groups that [`Row::Label`] and [`Item::group`] refer to by index.
    pub fn groups(mut self, names: &'a [&'a str]) -> Self {
        self.field = self.field.groups(names);
        self
    }

    /// Show a hint while the field is empty.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.field = self.field.placeholder(hint);
        self
    }

    /// Show this text when nothing matches. By default the list hides instead.
    pub fn empty(mut self, text: &'a str) -> Self {
        self.field = self.field.empty(text);
        self
    }

    /// Shown and announced while suggestions take a while to load.
    pub fn loading(mut self, text: &'a str) -> Self {
        self.field = self.field.loading(text);
        self
    }

    /// Shown once suggestions could not load, and the words to load them again.
    pub fn failed(mut self, text: &'a str, retry: &'a str) -> Self {
        self.field = self.field.failed(text, retry);
        self
    }

    /// Announces how many suggestions there are.
    pub fn results(mut self, text: &'a dyn Fn(usize) -> String) -> Self {
        self.field = self.field.results(text);
        self
    }

    /// Add a button with this accessible name that removes the text.
    pub fn clear(mut self, name: impl Into<String>) -> Self {
        self.field = self.field.clear(name);
        self
    }

    /// Restyle the box around the text.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_box(style);
        self
    }

    /// Restyle the popup list.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_list(style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_option(style);
        self
    }

    field_options!();

    /// Mount inside an overlay root. `get` must return the same model as
    /// `model`. Pass every input to [`Model::on`] with the same key and rows.
    /// Close the model when disabling the field.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        self.field
            .build(theme, &model.0, rows, move |s: &mut S| &mut get(s).0, send)
    }
}
