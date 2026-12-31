// SPDX-License-Identifier: MIT-0

//! A turning arc for work of unknown length.

use std::{f32::consts::TAU, time::Duration};

use gpui::{
    Animation, AnimationExt, Div, ElementId, Hsla, LineCap, PathBuilder, PathStyle, Role,
    SharedString, Stateful, StrokeOptions, canvas, div, point, prelude::*, px,
};

use super::{style::Theme, theme::SPINNER_PERIOD};

pub(crate) fn spinner(side: f32, ink: Hsla, motion: f32) -> impl IntoElement {
    let draw = move |phase: f32| {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let diameter = side * 0.875;
                let width = side / 8.;
                let radius = px((diameter - width) / 2.);
                let radii = point(radius, radius);
                let center = bounds.center();
                let angle = phase * TAU;
                let start = point(radius * angle.sin(), -radius * angle.cos());
                let end = point(start.y, -start.x);
                for (from, to, large, color) in [
                    (end, start, false, ink.opacity(0.2)),
                    (start, end, true, ink),
                ] {
                    let mut path =
                        PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                            line_width: width,
                            line_cap: LineCap::Round,
                            ..StrokeOptions::default()
                        }));
                    path.move_to(center + from);
                    path.arc_to(radii, px(0.), large, true, center + to);
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
            },
        )
        .size(px(side))
    };
    let period = Duration::try_from_secs_f32(SPINNER_PERIOD * motion).unwrap_or_default();
    let layer = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center();
    if period.is_zero() {
        return layer.child(draw(0.)).into_any_element();
    }
    layer
        .with_animation(
            "loading",
            Animation::new(period).repeat_synced(),
            move |el, phase| el.child(draw(phase)),
        )
        .into_any_element()
}

/// It holds still when motion is off or reduced.
#[must_use]
pub struct Spinner {
    theme: Theme,
    size: f32,
    color: Hsla,
    label: Option<SharedString>,
}

impl Spinner {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            size: theme.metrics.spinner,
            color: theme.muted,
            label: None,
        }
    }

    /// The side of its square, in pixels.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = color.into();
        self
    }

    /// Announce the spinner under this name. Leave it out beside text that
    /// says the same, and assistive technology skips the spinner.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build(self, id: impl Into<ElementId>) -> Stateful<Div> {
        div()
            .id(id)
            .when_some(self.label, |el, label| {
                el.role(Role::Status).aria_label(label)
            })
            .relative()
            .flex_none()
            .size(px(self.size))
            .child(spinner(self.size, self.color, self.theme.motion_scale()))
    }
}
