// SPDX-License-Identifier: MIT-0

//! A label and message around a control.

use gpui::{
    Div, FocusHandle, MouseButton, Role, SharedString, StyleRefinement, div, prelude::*, px,
};
use leno_gpui::input::describe;

use super::{
    style::{Theme, restyle, typography},
    theme::{DISABLED, Density, SPACE, TYPE},
};

/// A name, status and message around one control. Empty strings leave their part out.
#[must_use]
pub struct Field {
    pub(crate) key: SharedString,
    pub(crate) name: SharedString,
    status: SharedString,
    pub(crate) description: SharedString,
    pub(crate) error: SharedString,
    pub(crate) required: bool,
    pub(crate) density: Option<Density>,
    pub(crate) disabled: bool,
    focus: Option<FocusHandle>,
    label_style: StyleRefinement,
    message_style: StyleRefinement,
}

impl Field {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            status: SharedString::default(),
            description: SharedString::default(),
            error: SharedString::default(),
            required: false,
            density: None,
            disabled: false,
            focus: None,
            label_style: StyleRefinement::default(),
            message_style: StyleRefinement::default(),
        }
    }

    /// A short message beside the label.
    pub fn status(mut self, text: impl Into<SharedString>) -> Self {
        self.status = text.into();
        self
    }

    /// Help shown under the control.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }

    /// Shown in place of the description. A wrapped control draws its own invalid state.
    pub fn error(mut self, text: impl Into<SharedString>) -> Self {
        self.error = text.into();
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Text fields size their control with this. The label and message keep one size.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Dim the text and ignore label clicks. Disable the wrapped control separately.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Focus this handle when the label is clicked.
    pub fn focus(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }

    /// Restyle the label.
    pub fn style_label(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.label_style = style(self.label_style);
        self
    }

    /// Restyle the description or error below the control.
    pub fn style_message(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.message_style = style(self.message_style);
        self
    }

    pub fn build(self, theme: Theme, control: impl IntoElement) -> Div {
        let state = if self.disabled { "Disabled" } else { "" };
        let description = describe(state, self.required, &self.error, &self.description);
        let key = self.key.clone();
        let group = div()
            .debug_selector(|| key.to_string())
            .id(key)
            .role(Role::Group)
            .aria_label(self.name.clone())
            .when(!description.is_empty(), |el| {
                el.aria_description(description)
            })
            .w_full()
            .child(self.frame(&theme, control));
        div().w_full().min_w(px(0.)).child(group)
    }

    /// The layout without a group, for controls that carry their own name and description.
    pub(crate) fn frame(self, theme: &Theme, control: impl IntoElement) -> Div {
        let message = self.message(theme);
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.))
            .gap(px(SPACE.inline))
            .child(self.header(theme))
            .child(control)
            .children(message)
    }

    fn header(self, theme: &Theme) -> Div {
        let label = div()
            .id(format!("{}-label", self.key))
            .debug_selector(|| format!("{}-label", self.key))
            .flex_1()
            .text_color(theme.ink);
        let label = restyle(label, &self.label_style);
        let label = if self.required {
            label
                .min_w(px(0.))
                .flex()
                .gap(px(SPACE.tight))
                .child(div().truncate().child(self.name))
                .child(div().flex_none().text_color(theme.error).child("*"))
        } else {
            label.truncate().child(self.name)
        };
        let focus = self.focus.filter(|_| !self.disabled);
        let row = div()
            .flex()
            .items_center()
            .gap(px(SPACE.inline))
            .w_full()
            .when(self.disabled, |el| el.opacity(DISABLED))
            .child(label.when_some(focus, |el, focus| {
                el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                    // A focusable element around the field would take the focus.
                    window.prevent_default();
                })
            }))
            .when(!self.status.is_empty(), |el| {
                el.child(
                    div()
                        .id(format!("{}-status", self.key))
                        .role(Role::Status)
                        .aria_label(self.status.clone())
                        .truncate()
                        .text_color(theme.accent)
                        .child(self.status),
                )
            });
        typography(row, TYPE.body_strong)
    }

    pub(crate) fn message(&self, theme: &Theme) -> Option<impl IntoElement + use<>> {
        let line = |part: &str, text: &SharedString, color| {
            let id = format!("{}-{part}", self.key);
            let line = div()
                .debug_selector(|| id.clone())
                .id(id)
                .w_full()
                .text_color(color)
                .when(self.disabled, |el| el.opacity(DISABLED))
                .child(text.clone());
            restyle(typography(line, TYPE.small), &self.message_style)
        };
        if !self.error.is_empty() {
            let error = line("error", &self.error, theme.error);
            Some(error.role(Role::Alert).aria_label(self.error.clone()))
        } else if !self.description.is_empty() {
            Some(line("description", &self.description, theme.muted))
        } else {
            None
        }
    }
}

/// Builder options that a text field passes to its [`Field`].
macro_rules! field_options {
    () => {
        /// A short message beside the label.
        pub fn status(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.field = self.field.status(text);
            self
        }

        /// Help shown under the field.
        pub fn description(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.field = self.field.description(text);
            self
        }

        /// Mark the field invalid and show this in place of the description.
        pub fn error(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.field = self.field.error(text);
            self
        }

        pub fn required(mut self, required: bool) -> Self {
            self.field = self.field.required(required);
            self
        }

        pub fn density(mut self, density: super::theme::Density) -> Self {
            self.field = self.field.density(density);
            self
        }

        pub fn compact(self, compact: bool) -> Self {
            self.density(super::theme::Density::new(compact))
        }

        pub fn disabled(mut self, disabled: bool) -> Self {
            self.field = self.field.disabled(disabled);
            self
        }

        /// Restyle the label.
        pub fn style_label(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.field = self.field.style_label(style);
            self
        }

        /// Restyle the description or error below the control.
        pub fn style_message(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.field = self.field.style_message(style);
            self
        }

        /// Restyle the box around the editor.
        pub fn style_box(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.box_style = style(self.box_style);
            self
        }
    };
}
pub(crate) use field_options;
