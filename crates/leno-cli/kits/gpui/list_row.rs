// SPDX-License-Identifier: MIT-0

//! One option in a list or menu.

use gpui::{Div, Hsla, PathBuilder, SharedString, canvas, div, point, prelude::*, px};

use super::{
    style::{Theme, ring, typography},
    theme::{DISABLED, SPACE, TYPE},
};

pub(crate) enum Mark {
    Down,
    Next { rtl: bool },
    Check,
}

pub(crate) fn mark(kind: Mark, color: Hsla, size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let p = |x, y| bounds.origin + point(bounds.size.width * x, bounds.size.height * y);
            let mut path = PathBuilder::stroke(px(1.6));
            let points = match kind {
                Mark::Down => [(0.2, 0.36), (0.5, 0.66), (0.8, 0.36)],
                Mark::Next { rtl: true } => [(0.64, 0.2), (0.34, 0.5), (0.64, 0.8)],
                Mark::Next { rtl: false } => [(0.36, 0.2), (0.66, 0.5), (0.36, 0.8)],
                Mark::Check => [(0.14, 0.48), (0.4, 0.74), (0.86, 0.26)],
            };
            path.move_to(p(points[0].0, points[0].1));
            for &(x, y) in &points[1..] {
                path.line_to(p(x, y));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size))
    .flex_none()
}

pub(crate) fn option_row(t: &Theme, height: f32, padding: f32) -> Div {
    div()
        .w_full()
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(SPACE.inline))
        .px(px(padding))
        .rounded(px(t.radii.md))
}

pub(crate) fn text(label: SharedString) -> Div {
    div().flex_1().min_w_0().truncate().child(label)
}

pub(crate) fn option(
    line: Div,
    t: &Theme,
    label: SharedString,
    active: bool,
    enabled: bool,
) -> Div {
    let row = typography(line.text_color(t.ink).child(text(label)), TYPE.body);
    if !enabled {
        return row.opacity(DISABLED);
    }
    if active {
        row.bg(t.item_highlight)
            .shadow(vec![ring(t.item_ring, 1.).inset()])
    } else {
        row
    }
}
