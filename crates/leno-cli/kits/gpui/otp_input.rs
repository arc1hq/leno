// SPDX-License-Identifier: MIT-0

//! A field for a short code, one slot per character.

use gpui::{
    App, Div, Entity, Focusable, SharedString, StyleRefinement, Window, div, prelude::*, px,
};
pub use leno_gpui::otp_input::{Event, Kind, OtpInput as Model};
use leno_gpui::otp_input::{Rules, Slot};

use super::{
    field::{Field, field_options},
    field_box::Surface,
    style::{Theme, restyle, typography},
    theme::SPACE,
};

const DASH: [f32; 2] = [SPACE.stack, SPACE.tight];

/// Keep the model entity in the view, and subscribe to its [`Event`]. Assistive
/// technology meets one text field that holds the code.
#[must_use]
pub struct OtpInput {
    field: Field,
    box_style: StyleRefinement,
    slot_style: StyleRefinement,
    rules: Rules,
    split: Option<usize>,
}

impl OtpInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            slot_style: StyleRefinement::default(),
            rules: Rules::default(),
            split: None,
        }
    }

    field_options!();

    /// The number of characters. The default is 6.
    pub fn length(mut self, length: usize) -> Self {
        self.rules.length = length.max(1);
        self
    }

    /// The characters to take. The default is digits.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.rules.kind = kind;
        self
    }

    /// Draw a dash after every group of this many slots.
    pub fn split(mut self, slots: usize) -> Self {
        self.split = (slots > 0).then_some(slots);
        self
    }

    /// Draw bullets, and keep the code from the clipboard and assistive technology.
    pub fn masked(mut self, masked: bool) -> Self {
        self.rules.masked = masked;
        self
    }

    /// Restyle every slot.
    pub fn style_slot(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.slot_style = style(self.slot_style);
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
        let m = t.sizes().slot;
        let mut rules = self.rules;
        rules.disabled = field.disabled;
        Model::configure(model, rules, window, cx);
        let mut row = div()
            .id(field.key.clone())
            .debug_selector(|| field.key.to_string())
            .aria_label(field.name.clone())
            .flex()
            .flex_none()
            .items_center()
            .self_start();
        for (at, slot) in model.read(cx).slots(window).into_iter().enumerate() {
            if at > 0 {
                let split = self.split.is_some_and(|every| at.is_multiple_of(every));
                row = row.child(if split {
                    dash(&t)
                } else {
                    div().flex_none().w(px(m.gap))
                });
            }
            let surface = Surface {
                focused: slot.active,
                invalid: !field.error.is_empty(),
                disabled: field.disabled,
            };
            let key = format!("{}-slot-{at}", field.key);
            let face =
                face(surface.build(&t, &self.slot_style), &t, slot).debug_selector(move || key);
            row = row.child(Model::slot(model, at, restyle(face, &self.slot_style), cx));
        }
        let focus = model.focus_handle(cx);
        let row = Model::control(
            model,
            row,
            field.required,
            &field.error,
            &field.description,
            cx,
        );
        field.focus(focus).frame(&t, restyle(row, &self.box_style))
    }
}

fn face(face: Div, t: &Theme, slot: Slot) -> Div {
    let m = t.sizes().slot;
    let caret = div().w(px(1.)).h(px(m.font.size)).bg(t.ink);
    typography(face, m.font)
        .flex_none()
        .justify_center()
        .size(px(m.size))
        .text_color(t.ink)
        .child(slot.text)
        .when(slot.caret, |el| el.child(caret))
}

fn dash(t: &Theme) -> Div {
    let [width, height] = DASH;
    div().flex_none().px(px(t.sizes().slot.break_gap)).child(
        div()
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .bg(t.muted.alpha(0.5)),
    )
}
