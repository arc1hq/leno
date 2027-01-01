// SPDX-License-Identifier: MIT-0

//! The box around an editor or a select.

use gpui::{
    BoxShadow, Div, Entity, Hsla, MouseButton, PathBuilder, SharedString, Stateful, canvas, div,
    point, prelude::*, px,
};
use leno_gpui::{
    choices::{self, Status},
    input::Editor,
};

use super::{
    style::{Theme, ring},
    theme::{DISABLED, FOCUS, SHADOW, SPACE, inner_radius},
};

/// The box behind a text editor or select trigger. An invalid border outranks focus and hover.
#[derive(Clone, Copy)]
pub(crate) struct Surface {
    pub focused: bool,
    pub invalid: bool,
    pub disabled: bool,
}

impl Surface {
    pub fn build(self, theme: &Theme) -> Div {
        let focused = self.focused && !self.disabled;
        let border = if self.invalid {
            theme.field_error
        } else if focused {
            theme.field_focus
        } else {
            theme.field_edge
        };
        let halo = if self.invalid {
            theme.field_error_ring
        } else {
            theme.field_ring
        };
        let drop = BoxShadow::new(px(0.), px(SHADOW.field.y), theme.field_shadow)
            .blur_radius(px(SHADOW.field.blur))
            .spread_radius(px(SHADOW.field.spread));
        let mut shadows = vec![drop];
        if focused {
            shadows.push(ring(halo, FOCUS.field_width));
        }
        let idle = !focused && !self.invalid && !self.disabled;
        div()
            .flex()
            .items_center()
            .min_w(px(0.))
            .rounded(px(theme.control().radius))
            .bg(theme.field)
            .border_1()
            .border_color(border)
            .shadow(shadows)
            .when(idle, |el| {
                el.hover(|style| style.border_color(theme.field_hover))
            })
            .when(self.disabled, |el| el.opacity(DISABLED))
    }
}

pub(crate) fn clear_button(
    theme: &Theme,
    editor: Entity<Editor>,
    key: SharedString,
    label: SharedString,
) -> Stateful<Div> {
    let element = field_button(theme, key, label).child(cross(theme.ink, theme.control().icon));
    choices::button(element, Status::Enabled, move |_, window, cx| {
        editor.update(cx, |editor, cx| editor.clear(window, cx));
    })
}

/// The face of a small button inside a field. A press leaves focus in the text.
pub(crate) fn field_button(
    theme: &Theme,
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    still_button(theme, key, label)
        .hover(|s| s.bg(theme.hover))
        .active(|s| s.bg(theme.hover.opacity(1.8)))
}

/// A field button that shows no reaction to the pointer.
pub(crate) fn still_button(
    theme: &Theme,
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let control = theme.control();
    let (key, label) = (key.into(), label.into());
    div()
        .debug_selector(|| key.to_string())
        .id(key)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(control.height - 2. * SPACE.tight))
        .rounded(px(inner_radius(control.radius, SPACE.tight)))
        .cursor_default()
        .focus_visible(|s| s.shadow(vec![ring(theme.focus, FOCUS.width).inset()]))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
}

pub(crate) fn cross(color: Hsla, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let offset = px(side * 0.28);
            let center = bounds.center();
            let mut x = PathBuilder::stroke(px(1.4));
            for dx in [offset, -offset] {
                x.move_to(center - point(dx, offset));
                x.line_to(center + point(dx, offset));
            }
            if let Ok(path) = x.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(side))
}
