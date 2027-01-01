// SPDX-License-Identifier: MIT-0

//! Single-line text editor.

use super::field::Field;
use super::field_box::{Look, affix, field_box, field_line};
use super::icons;
use super::style::{Part, Theme, restyle, text_style};
use super::theme::{Density, SPACE};
use leno_rune::{input, label::Label};
use rune::{El, TextEdit, Tx, text_input};

pub use leno_rune::input::Event as InputEvent;

/// Single-line editor with a clickable label and an optional clear button.
#[must_use]
pub struct Input<'a> {
    pub(crate) field: Field<'a>,
    pub(crate) box_style: Option<Part<'a>>,
    placeholder: String,
    clear: Option<(String, String)>,
    bind: Option<Part<'a>>,
}

impl<'a> Input<'a> {
    /// Use a stable editor key. The label and message derive their keys as in [`Field::new`].
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
            placeholder: String::new(),
            clear: None,
            bind: None,
        }
    }

    /// Show a hint while the editor is empty.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = hint.into();
        self
    }

    /// Display a short, politely announced message beside the label.
    pub fn status(mut self, message: impl Into<String>) -> Self {
        self.field = self.field.status(message);
        self
    }

    /// Show help below the editor. An error takes its place.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.field = self.field.description(text);
        self
    }

    /// Mark the editor invalid and show the reason. An empty string clears it.
    pub fn error(mut self, text: impl Into<String>) -> Self {
        self.field = self.field.error(text);
        self
    }

    /// Mark the label with an asterisk and expose the required state.
    pub fn required(mut self, required: bool) -> Self {
        self.field = self.field.required(required);
        self
    }

    /// Give the clear button its own stable key and accessible name.
    /// Clearing a nonempty value emits a change and returns focus to the editor.
    pub fn clear(mut self, key: impl Into<String>, name: impl Into<String>) -> Self {
        self.clear = Some((key.into(), name.into()));
        self
    }

    /// Bind more to the editor, such as a trigger menu.
    pub fn bind(mut self, bind: Part<'a>) -> Self {
        self.bind = Some(bind);
        self
    }

    /// Use the compact control height and insets.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.field = self.field.density(density);
        self
    }

    /// Block pointer and keyboard input across the entire field.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field = self.field.disabled(disabled);
        self
    }

    /// Restyle the label.
    pub fn style_label(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_label(style);
        self
    }

    /// Restyle the box around the editor.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Restyle the description or error below the control.
    pub fn style_message(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_message(style);
        self
    }

    /// Fill the available width. `edit` must return the same editor as `model`.
    /// The handler receives changes after Rune updates it, focus changes and Return.
    pub fn build<S: 'static>(
        mut self,
        theme: Theme,
        model: &TextEdit,
        edit: impl Fn(&mut S) -> &mut TextEdit + Clone + 'static,
        send: impl Fn(&mut S, InputEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = self.theme(&theme);
        let clear = self
            .clear
            .take()
            .filter(|_| !self.field.disabled && !model.text.is_empty());
        let clear = clear.map(|(key, name)| {
            let face = affix(&theme, &key, &name, &icons::X);
            let target = self.field.key.clone();
            (key, input::clear(face, target, edit.clone(), send.clone()))
        });
        let more = self.bind;
        self.render(
            &theme,
            model,
            |editor| restyle(input::control(editor, edit, send), more),
            clear,
        )
    }

    pub(crate) fn theme(&self, theme: &Theme) -> Theme {
        self.field.resolve(theme)
    }

    pub(crate) fn key(&self) -> &str {
        &self.field.key
    }

    pub(crate) fn is_disabled(&self) -> bool {
        self.field.disabled
    }

    /// Draw the field around an editor that `bind` completes, with an optional
    /// keyed button after it.
    pub(crate) fn render(
        self,
        theme: &Theme,
        model: &TextEdit,
        bind: impl FnOnce(El) -> El,
        trailing: Option<(String, El)>,
    ) -> El {
        let control = theme.control();
        let disabled = self.field.disabled;
        let font = theme.sizes().field;
        let editor = text_input(model, text_style(font))
            .color(theme.ink)
            .placeholder(self.placeholder, theme.muted)
            .grow(1.0)
            .shrink()
            .h_full()
            .py((control.height - font.line_height) / 2.0)
            .disabled(disabled);
        let (key, target) = self.field.label();
        let editor = Label { key: &key, target }.control(self.field.describe(editor));
        let look = Look {
            focused: model.focused,
            invalid: self.field.invalid(),
            disabled,
        };
        let mut line = field_box(theme, field_line(theme), target, look)
            .pr(SPACE.tight)
            .child(bind(editor));
        if let Some((key, button)) = trailing {
            line = line.focus_within_ring_except(key).child(button);
        }
        self.field.stack(theme, restyle(line, self.box_style))
    }
}
