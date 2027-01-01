// SPDX-License-Identifier: MIT-0

//! The box around an editor or a select.

use gpui::{
    BorderStyle, BoxShadow, Corners, Div, Entity, Hsla, MouseButton, PathBuilder, SharedString,
    Stateful, StyleRefinement, canvas, div, point, prelude::*, px, quad, transparent_black,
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
    /// The color around the box while it has focus.
    pub fn halo(self, theme: &Theme) -> Option<Hsla> {
        let color = if self.invalid {
            theme.field_error_ring
        } else {
            theme.field_ring
        };
        (self.focused && !self.disabled).then_some(color)
    }

    /// Pass the style that the box gets later, as the halo follows its corners.
    pub fn build(self, theme: &Theme, style: &StyleRefinement) -> Div {
        let focused = self.focused && !self.disabled;
        let border = if self.invalid {
            theme.field_error
        } else if focused {
            theme.field_focus
        } else {
            theme.field_edge
        };
        let drop = BoxShadow::new(px(0.), px(SHADOW.field.y), theme.field_shadow)
            .blur_radius(px(SHADOW.field.blur))
            .spread_radius(px(SHADOW.field.spread));
        // GPUI paints shadows behind the box too, where they tint a clear fill.
        let drop = (theme.field.a >= 1. && !self.disabled).then_some(drop);
        let idle = !focused && !self.invalid && !self.disabled;
        div()
            .flex()
            .items_center()
            .min_w(px(0.))
            .rounded(px(theme.control().radius))
            .bg(theme.field)
            .border_1()
            .border_color(border)
            .shadow(drop.into_iter().collect())
            .children(self.halo(theme).map(|color| outline(theme, style, color)))
            .when(idle, |el| {
                el.hover(|style| style.border_color(theme.field_hover))
            })
            .when(self.disabled, |el| el.opacity(DISABLED))
    }
}

/// A ring around the box, which has a border.
fn outline(theme: &Theme, style: &StyleRefinement, color: Hsla) -> impl IntoElement + use<> {
    let (radius, width) = (px(theme.control().radius), px(FOCUS.field_width));
    let corners = &style.corner_radii;
    let corners = [
        corners.top_left,
        corners.top_right,
        corners.bottom_right,
        corners.bottom_left,
    ];
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let rem = window.rem_size();
            let [top_left, top_right, bottom_right, bottom_left] =
                corners.map(|corner| corner.map_or(radius, |corner| corner.to_pixels(rem)) + width);
            let corners = Corners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            };
            let bounds = bounds.dilate(width);
            let corners = corners.clamp_radii_for_quad_size(bounds.size);
            let clear = transparent_black();
            window.paint_quad(quad(
                bounds,
                corners,
                clear,
                width,
                color,
                BorderStyle::Solid,
            ));
        },
    )
    .absolute()
    .inset(px(-1.))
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
