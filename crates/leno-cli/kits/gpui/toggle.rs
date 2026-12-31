// SPDX-License-Identifier: MIT-0

//! Buttons that stay pressed. For a single one, use
//! [`Controls::toggle`].

use gpui::{AnyElement, App, Div, ElementId, SharedString, Stateful, Window, div, prelude::*, px};
pub use leno_gpui::choices::{Input, Mode};
use leno_gpui::{choices, tabs::Group};

use super::{
    button::{ButtonKind, is_muted, raised, ringed, sized},
    controls::{ButtonSize, Controls},
    style::Theme,
    theme::{DISABLED, SPACE},
};

impl Controls {
    /// A quiet button face that is filled while pressed.
    fn toggle_face(
        &self,
        base: Stateful<Div>,
        label: SharedString,
        icon: Option<AnyElement>,
        pressed: bool,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let d = self.button_size.metrics(t);
        let face = sized(base, d)
            .flex_none()
            .min_w(px(d.height))
            .aria_label(label.clone())
            .children(icon)
            .child(label);
        if !pressed {
            return raised(face, t, ButtonKind::Ghost, self.status);
        }
        ringed(face, t)
            .text_color(t.ink)
            .bg(t.pressed)
            .when(is_muted(self.status), |s| s.opacity(DISABLED))
    }

    /// A button that stays pressed. The handler receives the proposed value.
    pub fn toggle(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        pressed: bool,
        send: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let face = self.toggle_face(div().id(id), name.into(), None, pressed);
        choices::toggle(face, pressed, self.status, send)
    }

    /// Place a decorative icon before the name.
    pub fn toggle_with_icon(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        pressed: bool,
        icon: impl IntoElement,
        send: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let icon = Some(icon.into_any_element());
        let face = self.toggle_face(div().id(id), name.into(), icon, pressed);
        choices::toggle(face, pressed, self.status, send)
    }
}

/// The pressed keys of a group. Start from `Model::single` or
/// `Model::multiple`, and apply `Input::Press` with the key the group sends.
pub type Model = choices::Choice<String>;

/// A row of toggles with one Tab stop. Arrow keys move focus without pressing.
#[must_use]
pub struct ToggleGroup {
    controls: Controls,
    id: ElementId,
    group: Group,
    rtl: bool,
    disabled: bool,
}

impl ToggleGroup {
    pub fn new(theme: Theme, id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            controls: Controls::new(theme),
            id: id.into(),
            group: Group::toggles("items", name),
            rtl: false,
            disabled: false,
        }
    }

    pub fn item(self, key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.item_enabled(key, label, true)
    }

    pub fn item_enabled(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        enabled: bool,
    ) -> Self {
        self.group = self.group.item(key, label, enabled);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.controls = self.controls.button_size(size);
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn build(
        self,
        model: &Model,
        send: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let row = div()
            .flex()
            .items_center()
            .gap(px(SPACE.tight))
            .when(self.rtl, Styled::flex_row_reverse);
        let items = self
            .group
            .rtl(self.rtl)
            .disabled(self.disabled)
            .bind_toggles(
                row,
                |key| model.is_chosen(key),
                |el, item, pressed| {
                    self.controls
                        .disabled(self.disabled || !item.enabled)
                        .toggle_face(el, item.label.clone(), None, pressed)
                },
                move |key, window, cx| send(key, window, cx),
            );
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .self_start()
            .child(items)
    }
}
