// SPDX-License-Identifier: MIT-0

//! A placeholder with the shape of content that is loading. Assistive
//! technology skips it, so announce the loading elsewhere.

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, ContentMask, Div, ElementId, Pixels, Stateful, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative,
};

use super::{clock::phase, style::Theme};

/// The last of several lines is this wide.
const LAST: f32 = 0.6;

#[derive(Clone, Copy)]
enum Shape {
    Text(usize),
    Block(f32),
    Circle(f32),
}

/// A quiet fill with a sheen that crosses it.
#[derive(Clone, Copy)]
#[must_use]
pub struct Skeleton {
    theme: Theme,
    shape: Shape,
}

impl Skeleton {
    /// Lines of text. The last of several is shorter.
    pub const fn text(theme: Theme, lines: usize) -> Self {
        Self {
            theme,
            shape: Shape::Text(lines),
        }
    }

    /// A box as wide as its parent.
    pub const fn block(theme: Theme, height: f32) -> Self {
        Self {
            theme,
            shape: Shape::Block(height),
        }
    }

    pub const fn circle(theme: Theme, size: f32) -> Self {
        Self {
            theme,
            shape: Shape::Circle(size),
        }
    }

    pub fn build(self, id: impl Into<ElementId>) -> Stateful<Div> {
        let m = self.theme.metrics.skeleton;
        let bone = |height, radius| Bone {
            theme: self.theme,
            height,
            radius,
            share: 1.,
        };
        let root = div().id(id).flex_none();
        match self.shape {
            Shape::Text(lines) => {
                let line = |at: usize| Bone {
                    share: if lines > 1 && at + 1 == lines {
                        LAST
                    } else {
                        1.
                    },
                    ..bone(m.line, self.theme.radii.md)
                };
                root.flex()
                    .flex_col()
                    .w_full()
                    .gap(px(m.gap))
                    .children((0..lines).map(line))
            }
            Shape::Block(height) => root.w_full().child(bone(height, self.theme.radii.md)),
            Shape::Circle(side) => root.size(px(side)).child(bone(side, side / 2.)),
        }
    }
}

#[derive(IntoElement)]
struct Bone {
    theme: Theme,
    height: f32,
    radius: f32,
    /// The part of the shape's width that it covers.
    share: f32,
}

impl RenderOnce for Bone {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let m = self.theme.metrics.skeleton;
        let bone = div()
            .debug_selector(|| "skeleton".into())
            .relative()
            .w(relative(self.share))
            .h(px(self.height))
            .rounded(px(self.radius))
            .bg(self.theme.soft);
        let sweep = m.sweep * self.theme.motion_scale();
        if sweep <= 0. || cx.reduce_motion() {
            let bright = 0.5 + 0.5 * (phase(m.pulse, window, cx) * TAU).cos();
            return bone.opacity(m.dim + (1. - m.dim) * bright);
        }
        let phase = phase(sweep, window, cx);
        let paint = move |bounds, (), window: &mut Window, _: &mut App| {
            self.sheen(bounds, phase, window);
        };
        bone.child(canvas(|_, _, _| (), paint).absolute().inset_0().size_full())
    }
}

impl Bone {
    /// Each half of the band fills the whole bone behind a clip, so that the
    /// band keeps to the bone's corners. The clips meet between two pixels, or
    /// the halves would overlap in a bright line.
    fn sheen(&self, bounds: Bounds<Pixels>, phase: f32, window: &mut Window) {
        let width = bounds.size.width.as_f32();
        if width <= 0. {
            return;
        }
        let band = self.theme.metrics.skeleton.band;
        let start = phase * (width / self.share + band) - band;
        let (sheen, clear) = (self.theme.sheen, self.theme.sheen.alpha(0.));
        let snap = |x: f32| {
            let scale = window.scale_factor();
            px(((bounds.left().as_f32() + x) * scale).round() / scale)
        };
        let (left, middle, right) = (snap(start), snap(start + band / 2.), snap(start + band));
        let halves = [
            (start, (left, middle), [clear, sheen]),
            (start + band / 2., (middle, right), [sheen, clear]),
        ];
        for (from, (left, right), colors) in halves {
            let mask = ContentMask {
                bounds: Bounds::from_corners(
                    point(left, bounds.top()),
                    point(right, bounds.bottom()),
                ),
            };
            let gradient = linear_gradient(
                90.,
                linear_color_stop(colors[0], from / width),
                linear_color_stop(colors[1], (from + band / 2.) / width),
            );
            window.with_content_mask(Some(mask), |window| {
                window.paint_quad(fill(bounds, gradient).corner_radii(px(self.radius)));
            });
        }
    }
}
