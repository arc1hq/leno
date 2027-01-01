// SPDX-License-Identifier: MIT-0

//! A labelled text field on one line. Keep an [`Editor`] entity in the view.

use gpui::{
    AnyElement, App, Div, Entity, Focusable, MouseButton, SharedString, StyleRefinement, Window,
    prelude::*, px,
};
use leno_gpui::input;
pub use leno_gpui::input::{Editor, Event as InputEvent};

use super::{
    field::{Field, field_options},
    field_box::{Surface, clear_button},
    style::{Theme, restyle, typography},
    theme::SPACE,
};

/// Keep the editor entity in the view. Build the field again on every render.
#[must_use]
pub struct Input {
    pub(crate) field: Field,
    pub(crate) box_style: StyleRefinement,
    pub(crate) hint: SharedString,
    clear: Option<(SharedString, SharedString)>,
    pub(crate) read_only: bool,
    pub(crate) masked: bool,
    pub(crate) trailing: Option<AnyElement>,
    pub(crate) tokens: Option<TokenLook>,
}

pub(crate) type TokenLook = Box<dyn Fn(&input::Token) -> input::TokenFace>;

impl Input {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, label),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            clear: None,
            read_only: false,
            masked: false,
            trailing: None,
            tokens: None,
        }
    }

    field_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Provide a stable key and accessible name for the clear button.
    pub fn clear(mut self, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        self.clear = Some((key.into(), name.into()));
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Subscribe to [`InputEvent`] on the editor for focus, change and submit events.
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
        let input = input::Input::new(field.key.clone(), field.name.clone())
            .placeholder(self.hint)
            .description(field.description.clone())
            .error(field.error.clone())
            .required(field.required)
            .colors(t.muted, t.accent.alpha(0.18))
            .disabled(field.disabled)
            .read_only(self.read_only)
            .masked(self.masked);
        let input = match self.tokens {
            Some(look) => input.tokens(look),
            None => input,
        };
        let input = input
            .build(editor, window, cx)
            .flex_1()
            .h(px(font.line_height))
            .text_color(t.ink);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid: !field.error.is_empty(),
            disabled: field.disabled,
        };
        let mut line = surface
            .build(&t, &self.box_style)
            .h(px(control.height))
            .pl(px(control.padding))
            .w_full()
            .pr(px(SPACE.tight))
            .id(format!("{}-field", field.key))
            .debug_selector(|| format!("{}-field", field.key))
            .child(typography(input, font));
        if !field.disabled {
            let focus = focus.clone();
            line = line
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                });
        }
        if let Some((key, label)) = self.clear
            && !self.read_only
            && !field.disabled
            && !editor.read(cx).text().is_empty()
        {
            line = line.child(clear_button(&t, editor.clone(), key, label));
        }
        let line = line.children(self.trailing);
        field.focus(focus).frame(&t, restyle(line, &self.box_style))
    }
}
