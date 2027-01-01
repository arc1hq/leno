// SPDX-License-Identifier: MIT-0

//! Text that becomes a field in place. Keep one [`Model`] in the view for any
//! number of texts, subscribe to [`Save`], and keep the values yourself.

use gpui::{
    App, Div, Entity, FocusHandle, Focusable, MouseButton, Role, SharedString, Stateful,
    StyleRefinement, Window, div, prelude::*, px,
};
pub use leno_gpui::inline_edit::{InlineEdit as Model, Save, Start};
use leno_gpui::input::{self, describe};

use super::{
    field_box::Surface,
    spinner::Spinner,
    style::{Theme, restyle, ring, typography},
    theme::{DISABLED, Density, FOCUS, SPACE, TYPE, Text},
};

/// One text. It fills its container, and the text stays in place when the field
/// opens.
#[must_use]
pub struct Editable {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    placeholder: SharedString,
    error: SharedString,
    font: Option<Text>,
    disabled: bool,
    pending: bool,
    box_style: StyleRefinement,
}

impl Editable {
    /// `name` says what the text is, such as "Project name".
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            placeholder: SharedString::default(),
            error: SharedString::default(),
            font: None,
            disabled: false,
            pending: false,
            box_style: StyleRefinement::default(),
        }
    }

    /// Shown while the text is empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Shown below. The model's own check replaces it while the field is open.
    pub fn error(mut self, text: impl Into<SharedString>) -> Self {
        self.error = text.into();
        self
    }

    /// Draw the text in another style, such as `TYPE.heading` for a title.
    pub fn font(mut self, font: Text) -> Self {
        self.font = Some(font);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show that the last text is being saved. It keeps focus and cannot be
    /// edited until then.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Restyle the box, which the text and the field share.
    pub fn style_box(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.box_style = style(self.box_style);
        self
    }

    /// Draw the text of `item`, which is `value` now. Use `()` when the model
    /// has one text.
    pub fn build<K: Clone + PartialEq + 'static>(
        self,
        model: &Entity<Model<K>>,
        item: K,
        value: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let value = value.into();
        // Ask for it while the field is open too, or GPUI drops it.
        let key = SharedString::from(format!("{}-focus", self.key));
        let focus = window.use_keyed_state(key, cx, |_, cx| cx.focus_handle().tab_stop(true));
        let focus = focus.read(cx).clone();
        let mut editing = model.read(cx).is_editing(&item);
        if editing && (self.disabled || self.pending) {
            model.update(cx, |model, cx| model.cancel(window, cx));
            editing = false;
        }
        let mut error = self.error.clone();
        if editing && let Some(refused) = model.read(cx).error() {
            error = refused.clone();
        }
        let line = if editing {
            self.field(model, &error, window, cx)
        } else {
            self.text(model, item, &value, &error, &focus)
        };
        let t = &self.theme;
        let key = format!("{}-error", self.key);
        let message = div()
            .debug_selector(|| key.clone())
            .id(key)
            .role(Role::Alert)
            .aria_label(error.clone())
            .px(px(t.control().padding))
            .text_color(t.error)
            .child(error.clone());
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.))
            .gap(px(SPACE.inline))
            .child(restyle(line, &self.box_style))
            .when(!error.is_empty(), |el| {
                el.child(typography(message, TYPE.small))
            })
    }

    /// The measures that keep the text in place.
    fn frame(&self, line: Div, font: Text) -> Stateful<Div> {
        let control = self.theme.control();
        let key = format!("{}-box", self.key);
        line.h(px(control.height.max(font.line_height + 2. * SPACE.inline)))
            .w_full()
            .px(px(control.padding))
            .debug_selector(|| key.clone())
            .id(key)
    }

    fn face(&self) -> Text {
        self.font.unwrap_or(self.theme.sizes().field)
    }

    fn field<K: Clone + PartialEq + 'static>(
        &self,
        model: &Entity<Model<K>>,
        error: &SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let (t, font) = (&self.theme, self.face());
        let focus = model.focus_handle(cx);
        let input = input::Input::new(self.key.clone(), self.name.clone())
            .placeholder(self.placeholder.clone())
            .error(error.clone())
            .colors(t.muted, t.accent.alpha(0.18));
        let input = Model::field(model, input, window, cx)
            .flex_1()
            .h(px(font.line_height))
            .text_color(t.ink);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid: !error.is_empty(),
            disabled: false,
        };
        self.frame(surface.build(t, &self.box_style), font)
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                focus.focus(window, cx);
            })
            .child(typography(input, font))
    }

    fn text<K: Clone + PartialEq + 'static>(
        &self,
        model: &Entity<Model<K>>,
        item: K,
        value: &SharedString,
        error: &SharedString,
        focus: &FocusHandle,
    ) -> Stateful<Div> {
        let (t, font) = (&self.theme, self.face());
        let empty = value.is_empty();
        let text = div()
            .flex_1()
            .min_w(px(0.))
            .truncate()
            .text_color(if empty { t.muted } else { t.ink })
            .child(if empty {
                self.placeholder.clone()
            } else {
                value.clone()
            });
        let state = if self.disabled {
            "Disabled"
        } else if self.pending {
            "Saving"
        } else {
            "Press Enter to edit"
        };
        let line = div()
            .flex()
            .items_center()
            .gap(px(SPACE.inline))
            .rounded(px(t.control().radius))
            .border_1()
            .border_color(t.bg.alpha(0.));
        let line = self
            .frame(line, font)
            .role(Role::TextInput)
            .aria_label(self.name.clone())
            .aria_value(value.clone())
            .aria_placeholder(self.placeholder.clone())
            .aria_description(describe(state, false, error, ""))
            .focus_visible(|s| s.shadow(vec![ring(t.focus, FOCUS.width).inset()]))
            .child(typography(text, font));
        if self.disabled {
            return line.opacity(DISABLED);
        }
        if self.pending {
            let spinner = Spinner::new(*t).label("Saving");
            return line
                .track_focus(focus)
                .child(spinner.build(format!("{}-spinner", self.key)));
        }
        let line = line.cursor_text().hover(|s| s.bg(t.hover));
        Model::display(model, line, item, value.clone(), focus)
    }
}
