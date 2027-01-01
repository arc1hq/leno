// SPDX-License-Identifier: MIT-0

//! A field for a number, with a button on each side to step it.

use std::sync::Arc;

use gpui::{
    App, Div, Entity, Focusable, FontFeatures, MouseButton, SharedString, StyleRefinement, Window,
    div, prelude::*, px,
};
use leno_gpui::input;
pub use leno_gpui::number_input::{Event, Number, NumberInput as Model, Step};

use super::{
    field::{Field, field_options},
    field_box::{Surface, field_button, still_button},
    icons::{self, Icon},
    style::{Theme, restyle, typography},
    theme::{DISABLED, SPACE},
};

/// Keep the model entity in the view, and subscribe to its [`Event`].
#[must_use]
pub struct NumberInput {
    field: Field,
    box_style: StyleRefinement,
    hint: SharedString,
    number: Number,
    read_only: bool,
}

impl NumberInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            number: Number::new(),
            read_only: false,
        }
    }

    field_options!();

    /// The limits, step and format. The default is any number in steps of 1.
    pub fn number(mut self, number: Number) -> Self {
        self.number = number;
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let field = self.field;
        let t = theme.with_density(field.density.unwrap_or(theme.density));
        let font = t.sizes().field;
        let fixed = field.disabled || self.read_only;
        Model::configure(model, self.number, fixed, window, cx);
        let editor = input::Input::new(field.key.clone(), field.name.clone())
            .placeholder(self.hint)
            .description(field.description.clone())
            .error(field.error.clone())
            .required(field.required)
            .colors(t.muted, t.accent.alpha(0.18))
            .disabled(field.disabled)
            .read_only(self.read_only);
        let editor = Model::input(model, editor, window, cx)
            .flex_1()
            .h(px(font.line_height))
            .text_color(t.ink);
        let focus = model.focus_handle(cx);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid: !field.error.is_empty(),
            disabled: field.disabled,
        };
        let button = |step, part: &str, verb: &str, icon| {
            let key = format!("{}-{part}", field.key);
            let name = format!("{verb} {}", field.name);
            let icon = Icon::draw(icon, t.control().icon, t.ink);
            let face = if model.read(cx).can(step, cx) {
                field_button(&t, key, name).child(icon)
            } else {
                still_button(&t, key, name).child(div().opacity(DISABLED).child(icon))
            };
            Model::button(model, step, face, cx)
        };
        let down = button(Step::Down, "decrease", "Decrease", &icons::MINUS);
        let up = button(Step::Up, "increase", "Increase", &icons::PLUS);
        let press = focus.clone();
        let tabular = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let line = surface
            .build(&t, &self.box_style)
            .id(format!("{}-field", field.key))
            .debug_selector(|| format!("{}-field", field.key))
            .w_full()
            .h(px(t.control().height))
            .px(px(SPACE.tight))
            .gap(px(SPACE.tight))
            .font_features(tabular)
            .child(down)
            .child(typography(editor, font))
            .child(up)
            .when(!field.disabled, |el| {
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        press.focus(window, cx);
                    })
            });
        field.focus(focus).frame(&t, restyle(line, &self.box_style))
    }
}
