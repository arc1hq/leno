// SPDX-License-Identifier: MIT-0

//! Multi-line text editor.

use super::field::Field;
use super::field_box::field_surface;
use super::style::{Part, Theme, restyle, text_style};
use super::theme::Density;
use leno_rune::{
    input::{self, Event as InputEvent},
    label::Label,
};
use rune::{El, ScrollSpec, TextEdit, Tx, col, text_input};

/// Text that wraps, before it is bound.
pub(crate) fn text(t: &Theme, model: &TextEdit, hint: String) -> El {
    text_input(model, text_style(t.sizes().field))
        .color(t.ink)
        .placeholder(hint, t.muted)
        .w_full()
        .wrap_anywhere()
        .reveal_caret_on_focus(true)
}

/// Multi-line editor with a clickable label and a fixed height.
#[must_use]
pub struct Textarea<'a> {
    pub(crate) field: Field<'a>,
    pub(crate) box_style: Option<Part<'a>>,
    placeholder: String,
    rows: u16,
    return_submits: bool,
    bind: Option<Part<'a>>,
}

impl<'a> Textarea<'a> {
    /// Use a stable editor key. The label and message derive their keys as in [`Field::new`].
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
            placeholder: String::new(),
            rows: 3,
            return_submits: false,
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

    /// Set the number of visible lines, three by default. Longer text scrolls.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    /// Let Return submit. Shift-Return still breaks the line.
    pub fn return_submits(mut self, submits: bool) -> Self {
        self.return_submits = submits;
        self
    }

    /// Bind more to the editor, such as a trigger menu.
    pub fn bind(mut self, bind: Part<'a>) -> Self {
        self.bind = Some(bind);
        self
    }

    /// Use the compact type and insets.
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
    /// Return inserts a line. Cmd+Return, or Ctrl+Return off macOS, sends a submit event.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &TextEdit,
        edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
        send: impl Fn(&mut S, InputEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = theme.with_density(self.field.density.unwrap_or(theme.density));
        let control = theme.control();
        let font = theme.sizes().field;
        let height = theme.textarea_height(self.rows);
        let inset = (control.height - font.line_height) / 2.0;
        let editor = text(&theme, model, self.placeholder)
            .min_h(height)
            .px(control.padding)
            .py(inset)
            .disabled(self.field.disabled);
        let (key, target) = self.field.label();
        let editor = Label { key: &key, target }.control(self.field.describe(editor));
        let editor = input::textarea(editor, edit, send);
        let editor = if self.return_submits {
            editor.return_inserts_newline(false)
        } else {
            editor
        };
        let viewport = col()
            .w_full()
            .h(height)
            .scroll(ScrollSpec::default())
            .scroll_margin(inset);
        let surface = field_surface(
            &theme,
            viewport,
            model.focused,
            self.field.invalid(),
            self.field.disabled,
        )
        .child(restyle(editor, self.bind));
        self.field.stack(&theme, restyle(surface, self.box_style))
    }
}
