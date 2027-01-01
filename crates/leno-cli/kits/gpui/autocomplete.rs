// SPDX-License-Identifier: MIT-0

//! A text field that suggests ways to finish what someone types.

use gpui::{App, Div, Entity, SharedString, StyleRefinement, Window};
pub use leno_gpui::combobox::{Combobox as Model, Event, Item, Matching, Row};

use super::{combobox::Combobox, style::Theme, theme::Density};

/// Free text with suggestions. Create the [`Model`] with [`Model::free_text`],
/// and read the value from [`Model::text`]. Nothing is highlighted until an arrow
/// key, so Return keeps the text as typed.
#[must_use]
pub struct Autocomplete(Combobox);

macro_rules! forward {
    ($($(#[$doc:meta])* $name:ident($($arg:ident: $type:ty),*);)*) => {
        $($(#[$doc])*
        pub fn $name(self, $($arg: $type),*) -> Self {
            Self(self.0.$name($($arg),*))
        })*
    };
}

impl Autocomplete {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self(Combobox::new(key, name).suggestions())
    }

    forward! {
        placeholder(text: impl Into<SharedString>);
        /// A short message beside the label.
        status(text: impl Into<SharedString>);
        /// Help shown under the field.
        description(text: impl Into<SharedString>);
        /// Mark the field invalid and show this in place of the description.
        error(text: impl Into<SharedString>);
        required(required: bool);
        density(density: Density);
        compact(compact: bool);
        disabled(disabled: bool);
        /// Name the groups that `Row::Label` refers to by index.
        groups(names: &[&str]);
        /// Shown when no suggestion matches. Without it the list closes.
        empty(text: impl Into<SharedString>);
        /// Shown and announced while suggestions take a while to load.
        loading(text: impl Into<SharedString>);
        /// Shown once suggestions could not load, and the words to load them again.
        failed(text: impl Into<SharedString>, retry: impl Into<SharedString>);
        /// Announces how many suggestions there are.
        results(text: impl Fn(usize) -> SharedString + 'static);
        /// Show a button with this accessible name that empties the field.
        clear(name: impl Into<SharedString>);
        /// Restyle the label.
        style_label(style: impl FnOnce(StyleRefinement) -> StyleRefinement);
        /// Restyle the description or error below the field.
        style_message(style: impl FnOnce(StyleRefinement) -> StyleRefinement);
        /// Restyle the box around the text.
        style_box(style: impl FnOnce(StyleRefinement) -> StyleRefinement);
        /// Restyle the panel around the suggestions.
        style_list(style: impl FnOnce(StyleRefinement) -> StyleRefinement);
        /// Restyle every suggestion.
        style_option(style: impl FnOnce(StyleRefinement) -> StyleRefinement);
    }

    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        rows: &[Row<'_, String>],
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        self.0.build(theme, model, rows, window, cx)
    }
}
