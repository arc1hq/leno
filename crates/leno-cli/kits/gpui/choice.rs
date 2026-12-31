// SPDX-License-Identifier: MIT-0

//! The row that a checkbox, radio and switch share.

use gpui::{
    AnimationExt, Div, Hsla, PathBuilder, SharedString, SpringAnimation, Stateful, canvas, div,
    point, prelude::*, px,
};
use leno_gpui::choices::Status;

use super::{
    controls::Controls,
    style::{Theme, ring, spring, typography},
    theme::{DISABLED, FOCUS, MOTION, SPACE},
};

impl Controls {
    pub(crate) fn choice(
        &self,
        element: Stateful<Div>,
        label: SharedString,
        mark: impl IntoElement,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let row = element
            .aria_label(label.clone())
            .flex()
            .items_center()
            .self_start()
            .gap(px(SPACE.inline))
            .rounded(px(t.radii.sm))
            .text_color(t.ink)
            .focus_visible(|s| {
                s.shadow(vec![
                    ring(t.focus, FOCUS.width + SPACE.tight),
                    ring(t.bg, SPACE.tight),
                ])
            })
            .child(mark)
            .child(label);
        let row = if self.status == Status::Enabled {
            row.group("leno-choice")
        } else {
            row.opacity(DISABLED)
        };
        typography(row, t.sizes().choice.font)
    }
}

pub(crate) fn mark(t: &Theme, active: bool) -> Div {
    let el = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(t.sizes().choice.mark));
    if active {
        el.bg(t.accent)
    } else {
        el.bg(t.surface)
            .border_1()
            .border_color(t.choice_edge)
            .group_hover("leno-choice", |s| s.border_color(t.choice_hover))
    }
}

pub(crate) fn tick(ink: Hsla, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let point_at =
                |x, y| bounds.origin + point(bounds.size.width * x, bounds.size.height * y);
            let mut tick = PathBuilder::stroke(px(1.7));
            tick.move_to(point_at(0.13, 0.50));
            tick.line_to(point_at(0.39, 0.75));
            tick.line_to(point_at(0.87, 0.25));
            if let Ok(path) = tick.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(px(side))
}

pub(crate) fn control_motion(theme: &Theme, selected: bool) -> SpringAnimation<f32> {
    spring(theme, MOTION.control, f32::from(selected))
}

pub(crate) fn indicator<E: IntoElement>(
    t: &Theme,
    selected: bool,
    glyph: impl FnOnce(f32) -> E + 'static,
) -> impl IntoElement {
    div().flex().items_center().justify_center().with_spring(
        "indicator",
        control_motion(t, selected),
        move |item, amount| {
            let scale = MOTION.mark_scale + amount * (1. - MOTION.mark_scale);
            item.opacity(amount).child(glyph(scale))
        },
    )
}
