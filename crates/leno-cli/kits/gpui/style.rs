// SPDX-License-Identifier: MIT-0

//! The theme's type, and small helpers that every component uses.

use std::f32::consts::TAU;

use gpui::{
    BoxShadow, Div, FontWeight, Hsla, Refineable, SpringAnimation, SpringConfig, SpringPlayback,
    StyleRefinement, Styled, div, px, rgb,
};

use super::theme::{self, FOCUS, Spring, Text};

/// A theme in GPUI's colors.
pub type Theme = theme::Theme<Hsla>;

/// Convert a palette or a shared theme to GPUI's colors.
pub fn palette(colors: impl Into<theme::Theme>) -> Theme {
    colors.into().map(|value| {
        let value = value.normalized();
        let mut color = rgb(value.rgb);
        color.a = value.alpha;
        color.into()
    })
}

/// Apply logical pixel metrics and a numeric font weight without changing the font family.
pub fn typography<E: Styled>(element: E, style: Text) -> E {
    element
        .text_size(px(style.size))
        .line_height(px(style.line_height))
        .font_weight(FontWeight(style.weight))
}

/// Apply a caller's changes to one part, after its default style.
pub(crate) fn restyle<E: Styled>(mut part: E, style: &StyleRefinement) -> E {
    part.style().refine(style);
    part
}

/// A solid outer ring that leaves the layout and hit region unchanged.
pub fn ring(color: Hsla, width: f32) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color).spread_radius(px(width))
}

/// A focus ring over an element that has no fill of its own to cover a shadow.
pub(crate) fn halo(theme: &Theme, radius: f32) -> Div {
    let reach = FOCUS.width + FOCUS.offset;
    div()
        .absolute()
        .inset(px(-reach))
        .rounded(px(radius + reach))
        .border(px(FOCUS.width))
        .border_color(theme.focus)
}

/// A spring toward `to` that jumps there when the theme's motion is off.
pub(crate) fn spring(theme: &Theme, motion: Spring, to: f32) -> SpringAnimation<f32> {
    let seconds = motion.seconds * theme.motion_scale();
    let frequency = TAU / seconds.clamp(0.001, 10.);
    let config = SpringConfig::new(frequency * frequency, 2. * frequency, 1.);
    let animation = SpringAnimation::new(config).to(to);
    if seconds > 0. {
        animation
    } else {
        animation.playback(SpringPlayback::Completed)
    }
}
