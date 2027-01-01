// SPDX-License-Identifier: MIT-0

//! A view with thin scroll bars over its content. Store a [`Model`] in the view.

use gpui::{
    App, Bounds, ContentMask, Div, Hsla, Pixels, SharedString, Stateful, StyleRefinement, Window,
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, size,
};
pub use leno_gpui::scroll_area::{Axis, ScrollArea as Model};
use leno_gpui::scroll_area::{Orientation, Rail};

use super::{
    style::{Theme, halo, restyle},
    theme::MOTION,
};

/// Fills its parent, which needs a height.
#[must_use]
pub struct ScrollArea {
    theme: Theme,
    axis: Axis,
    fade: Option<Hsla>,
    radius: Option<f32>,
    label: Option<SharedString>,
    rtl: bool,
    thumb_style: StyleRefinement,
}

impl ScrollArea {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            axis: Axis::default(),
            fade: Some(theme.bg),
            radius: None,
            label: None,
            rtl: false,
            thumb_style: StyleRefinement::default(),
        }
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Fade the edges with more content out of view. The default is `true`.
    pub fn fade(mut self, fade: bool) -> Self {
        self.fade = fade.then_some(self.fade.unwrap_or(self.theme.bg));
        self
    }

    /// The color behind the area, which its edges fade into. The default is
    /// the theme's `bg`.
    pub fn fade_into(mut self, color: impl Into<Hsla>) -> Self {
        self.fade = Some(color.into());
        self
    }

    /// Round the area, its focus ring and the fades. Pass the inner radius of
    /// a rounded box around it. The content still clips to a rectangle.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The accessible name.
    pub fn label(mut self, name: impl Into<SharedString>) -> Self {
        self.label = Some(name.into());
        self
    }

    /// Put the vertical bar on the left.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle both thumbs. Set their width in the theme, which also places them.
    pub fn style_thumb(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.thumb_style = style(self.thumb_style);
        self
    }

    /// Content that fits shows no bar and takes no Tab stop.
    pub fn build(
        self,
        model: &Model,
        content: impl IntoElement,
        window: &mut Window,
        _: &mut App,
    ) -> Stateful<Div> {
        let t = self.theme;
        if self.rtl {
            model.hold_right();
        }
        // Only the view's own child counts as content, so it takes the size
        // of what it holds.
        let content = div().flex_none().child(content);
        let view = div().id("view").size_full();
        let view = match self.axis {
            Axis::Vertical => view.child(content.w_full()),
            Axis::Horizontal => view.flex().child(content.min_w_full().h_full()),
            Axis::Both => view
                .flex()
                .items_start()
                .child(content.min_w_full().min_h_full()),
        };
        let radius = self.radius.unwrap_or_default();
        let fades = self
            .fade
            .map(|color| fades(model, t.metrics.scroll_area.fade, color, radius));
        let bars = bars(&t, model, self.rtl, self.thumb_style);
        let id = model.id();
        let area = div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .when_some(self.label, Stateful::aria_label)
            .relative()
            .size_full()
            .min_h_0()
            .min_w_0()
            .rounded(px(radius))
            .child(model.view(view, self.axis))
            .children(fades)
            .child(bars)
            .when(model.is_focus_visible(window), |el| {
                el.child(halo(&t, self.radius.unwrap_or(t.radii.md)))
            });
        model.control(area)
    }
}

/// The bars of a scrolling view, to place above it.
pub(crate) fn bars(
    theme: &Theme,
    model: &Model,
    rtl: bool,
    style: StyleRefinement,
) -> impl IntoElement {
    let t = *theme;
    let m = t.metrics.scroll_area;
    let rail = Rail {
        width: m.bar,
        inset: m.inset,
        least: m.least,
        fade: MOTION.control.seconds * t.motion_scale(),
        rtl,
    };
    let id = model.id();
    model.bars(rail, move |orientation, hot| {
        let key = match orientation {
            Orientation::Vertical => format!("{id}-thumb-y"),
            Orientation::Horizontal => format!("{id}-thumb-x"),
        };
        let thumb = div()
            .debug_selector(move || key)
            .absolute()
            .rounded_full()
            .bg(if hot {
                t.scroll_thumb_hover
            } else {
                t.scroll_thumb
            });
        let thumb = match orientation {
            Orientation::Vertical => thumb.h_full().w(px(m.thumb)).when_else(
                rtl,
                |el| el.left(px(m.inset)),
                |el| el.right(px(m.inset)),
            ),
            Orientation::Horizontal => thumb.w_full().h(px(m.thumb)).bottom(px(m.inset)),
        };
        div()
            .relative()
            .size_full()
            .child(restyle(thumb, &style))
            .into_any_element()
    })
}

/// GPUI cannot mask content, so the edges are covered with the color behind it.
/// A cover grows with the distance left to scroll. It is the whole view behind a
/// clip, so that it keeps to the corners.
fn fades(model: &Model, length: f32, color: Hsla, radius: f32) -> impl IntoElement {
    let model = model.clone();
    let paint = move |view: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let clear = color.alpha(0.);
        for orientation in [Orientation::Vertical, Orientation::Horizontal] {
            let bar = model.bar(orientation);
            let offset = model.offset(orientation);
            let edges = bar.edges(offset);
            let left = bar.reach() - offset;
            let (angle, extent) = match orientation {
                Orientation::Vertical => (180., view.size.height.as_f32()),
                Orientation::Horizontal => (90., view.size.width.as_f32()),
            };
            for (shown, distance, start) in [(edges.start, offset, true), (edges.end, left, false)]
            {
                if !shown || extent <= 0. {
                    continue;
                }
                let depth = distance.min(length).min(extent);
                let at = if start { 0. } else { extent - depth };
                let clip = match orientation {
                    Orientation::Vertical => Bounds::new(
                        view.origin + point(px(0.), px(at)),
                        size(view.size.width, px(depth)),
                    ),
                    Orientation::Horizontal => Bounds::new(
                        view.origin + point(px(at), px(0.)),
                        size(px(depth), view.size.height),
                    ),
                };
                let (from, to) = if start {
                    (color, clear)
                } else {
                    (clear, color)
                };
                let cover = linear_gradient(
                    angle,
                    linear_color_stop(from, at / extent),
                    linear_color_stop(to, (at + depth) / extent),
                );
                window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                    window.paint_quad(fill(view, cover).corner_radii(px(radius)));
                });
            }
        }
    };
    canvas(|_, _, _| (), paint).absolute().inset_0().size_full()
}
