// SPDX-License-Identifier: MIT-0

//! A text field that hides what it holds. Keep an [`Editor`] entity in the view.

use gpui::{App, Div, Entity, SharedString, StyleRefinement, Window, prelude::*};
use leno_gpui::choices::{self, Status};
pub use leno_gpui::input::Editor;

use super::{
    field::{Field, field_options},
    field_box::field_button,
    icons,
    input::Input,
    style::Theme,
};

/// A field with a button that shows and hides the password. Hidden text draws as
/// bullets, and it can’t be copied or read by assistive technology.
#[must_use]
pub struct PasswordInput {
    field: Field,
    box_style: StyleRefinement,
    hint: SharedString,
    read_only: bool,
}

impl PasswordInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            read_only: false,
        }
    }

    field_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// `on_shown` receives the opposite of `shown`. A disabled field stays hidden.
    pub fn build(
        self,
        theme: Theme,
        editor: &Entity<Editor>,
        shown: bool,
        on_shown: impl Fn(&bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        let shown = shown && !self.field.disabled;
        let (name, icon) = if shown {
            ("Hide password", &icons::EYE_SLASH)
        } else {
            ("Show password", &icons::EYE)
        };
        let key = format!("{}-reveal", self.field.key);
        let face = field_button(&t, key, name).child(icon.draw(t.control().icon, t.ink));
        let button = choices::button(face, Status::Enabled, move |_, window, cx| {
            on_shown(&!shown, window, cx);
        });
        let mut input = Input::new(self.field.key.clone(), self.field.name.clone());
        input.trailing = (!self.field.disabled).then(|| button.into_any_element());
        input.masked = !shown;
        input.field = self.field;
        input.box_style = self.box_style;
        input.hint = self.hint;
        input.read_only = self.read_only;
        input.build(theme, editor, window, cx)
    }
}
