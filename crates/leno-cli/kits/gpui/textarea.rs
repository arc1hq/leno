// SPDX-License-Identifier: MIT-0

//! A labelled text field with several lines. Keep an [`Editor`] entity in the view.

use gpui::{
    App, Div, Entity, Focusable, MouseButton, SharedString, StyleRefinement, Window, prelude::*,
    px, relative,
};
use leno_gpui::input;
pub use leno_gpui::input::{Editor, Event as InputEvent};

use super::{
    field::{Field, field_options},
    field_box::Surface,
    input::TokenLook,
    style::{Theme, restyle, typography},
};

/// A labelled multiline field. Create its editor with [`Editor::multiline`] and keep it in the view.
#[must_use]
pub struct Textarea {
    pub(crate) field: Field,
    pub(crate) box_style: StyleRefinement,
    hint: SharedString,
    rows: u16,
    read_only: bool,
    pub(crate) tokens: Option<TokenLook>,
}

impl Textarea {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            rows: 3,
            read_only: false,
            tokens: None,
        }
    }

    field_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Visible lines. Longer text scrolls.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Enter adds a line. Ctrl+Enter, or Cmd+Enter on macOS, emits [`InputEvent::Submit`].
    pub fn build(
        self,
        theme: Theme,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let field = self.field;
        let t = theme.with_density(field.density.unwrap_or(theme.density));
        let font = t.sizes().field;
        let control = t.control();
        let focus = editor.focus_handle(cx);
        // The border takes one pixel of each inset.
        let inset = (control.height - font.line_height) / 2. - 1.;
        let input = text(&t, &field, self.hint, self.tokens)
            .read_only(self.read_only)
            .build(editor, window, cx)
            .w_full()
            .h(relative(1.))
            .px(px(control.padding))
            .py(px(inset))
            .text_color(t.ink);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid: !field.error.is_empty(),
            disabled: field.disabled,
        };
        let area = surface
            .build(&t, &self.box_style)
            .w_full()
            .h(px(t.textarea_height(self.rows)))
            .id(format!("{}-field", field.key))
            .debug_selector(|| format!("{}-field", field.key))
            .child(typography(input, font))
            .when(!field.disabled, |el| {
                let focus = focus.clone();
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        focus.focus(window, cx);
                    })
            });
        field.focus(focus).frame(&t, restyle(area, &self.box_style))
    }
}

/// The text of a field, without the box around it.
pub(crate) fn text(
    t: &Theme,
    field: &Field,
    hint: SharedString,
    tokens: Option<TokenLook>,
) -> input::Input {
    let input = input::Input::new(field.key.clone(), field.name.clone())
        .placeholder(hint)
        .description(field.description.clone())
        .error(field.error.clone())
        .required(field.required)
        .colors(t.muted, t.accent.alpha(0.18))
        .disabled(field.disabled);
    match tokens {
        Some(look) => input.tokens(look),
        None => input,
    }
}
