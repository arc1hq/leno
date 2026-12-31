// SPDX-License-Identifier: MIT-0

//! Content that scrolls under thin bars. Keep one [`Model`] in app state for
//! each area. Scrolling does not rebuild the view.

use super::style::{Part, Theme, restyle, spring};
use super::theme::{FOCUS, MOTION};
use leno_rune::scroll_area::{Side, Sizes};
use rune::{Anim, El, ScrollFade, col, el};

pub use leno_rune::scroll_area::{Axis, ScrollArea as Model};

/// A viewport that fills its parent, which needs a bounded size.
#[must_use]
pub struct ScrollArea<'a> {
    theme: Theme,
    axis: Axis,
    fade: bool,
    label: Option<&'a str>,
    thumb_style: Option<Part<'a>>,
}

impl<'a> ScrollArea<'a> {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            axis: Axis::Vertical,
            fade: true,
            label: None,
            thumb_style: None,
        }
    }

    /// Choose where the content scrolls. The default is `Vertical`.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Fade the edges that hide more content. On by default.
    pub fn fade(mut self, fade: bool) -> Self {
        self.fade = fade;
        self
    }

    /// Name the area for assistive technology.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Restyle every thumb. Its `group_fill` shows under the pointer. Set its size in the theme.
    pub fn style_thumb(mut self, style: Part<'a>) -> Self {
        self.thumb_style = Some(style);
        self
    }

    /// Scroll `content`. The key must be unique in the window. Pass it to
    /// `Tx::scroll_to` to move the area from a handler.
    pub fn build(self, key: &str, model: &Model, content: El) -> El {
        let m = self.theme.metrics.scroll_area;
        let mut viewport = col().w_full().grow(1.0).min_h(0.0).no_focus_ring();
        if self.fade {
            viewport = viewport
                .scroll_fade(ScrollFade::feather(m.fade))
                .scroll_margin(m.fade);
        }
        if let Some(label) = self.label {
            viewport = viewport.role("region").label(label);
        }
        let area = col()
            .key(format!("{key}-area"))
            .w_full()
            .h_full()
            .min_h(0.0)
            .focus_ring_for(key, FOCUS.width, FOCUS.offset, self.theme.focus)
            .child(model.viewport(viewport, key, self.axis, content))
            .children(bars(&self.theme, model, key, self.thumb_style, 0.0));
        model.area(area)
    }
}

/// The bars of the viewport `key`, to place after it. `out` moves them past the
/// edge of the element around both.
pub(crate) fn bars(
    t: &Theme,
    model: &Model,
    key: &str,
    style: Option<Part<'_>>,
    out: f32,
) -> impl Iterator<Item = El> {
    let m = t.metrics.scroll_area;
    model.resize(Sizes {
        bar: m.bar,
        thumb: m.thumb,
        inset: m.inset,
        least: m.least,
    });
    [Side::Vertical, Side::Horizontal]
        .into_iter()
        .filter(|side| model.overflows(*side))
        .map(move |side| {
            let corner = Some(model.corner());
            let strip = match side {
                Side::Vertical => el().pin(None, Some(0.0), Some(-out), corner).w(m.bar),
                Side::Horizontal => el().pin(Some(0.0), None, corner, Some(-out)).h(m.bar),
            };
            let rest = if model.held(side) {
                t.scroll_thumb_hover
            } else {
                t.scroll_thumb
            };
            let thumb = el()
                .key("thumb")
                .radius(m.thumb / 2.0)
                .fill(rest)
                .group_fill(t.scroll_thumb_hover);
            let fade: Anim = spring(MOTION.control, t.motion_scale()).into();
            model
                .bar(strip.hover_group_pointer(), key, side, fade)
                .child(model.thumb(restyle(thumb, style), side))
        })
}
