// SPDX-License-Identifier: MIT-0

//! A text field that hides what it holds.

use super::field::field_options;
use super::field_box::affix;
use super::icons;
use super::input::Input;
use super::style::{Part, Theme};
use leno_rune::input::{self, Event as InputEvent};
use rune::{El, TextEdit, Tx};

/// An [`Input`] for a secret, with a button that shows it.
///
/// The text never reaches the clipboard, the undo history, assistive technology
/// or debug output, shown or not. Pasting works.
#[must_use]
pub struct PasswordInput<'a> {
    field: Input<'a>,
}

impl<'a> PasswordInput<'a> {
    /// The label and message derive their keys as in [`Field::new`](super::field::Field::new).
    /// The button uses `{key}-reveal`.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Input::new(key, name),
        }
    }

    /// Show a hint while the editor is empty.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.field = self.field.placeholder(hint);
        self
    }

    /// Restyle the box around the editor.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_box(style);
        self
    }

    field_options!();

    /// Keep `shown` in application state. `reveal` receives the proposed value.
    /// A disabled field hides its text.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &TextEdit,
        shown: bool,
        edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
        send: impl Fn(&mut S, InputEvent, &mut Tx) + Clone + 'static,
        reveal: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let theme = self.field.theme(&theme);
        let shown = shown && !self.field.is_disabled();
        let (name, glyph) = if shown {
            ("Hide password", &icons::EYE_SLASH)
        } else {
            ("Show password", &icons::EYE)
        };
        let key = format!("{}-reveal", self.field.key());
        let button = input::reveal(affix(&theme, &key, name, glyph), shown, reveal);
        self.field.render(
            &theme,
            model,
            |editor| input::password(editor, shown, edit, send),
            Some((key, button)),
        )
    }
}
