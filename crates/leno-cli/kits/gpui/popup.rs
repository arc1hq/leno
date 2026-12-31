// SPDX-License-Identifier: MIT-0

//! The raised surface of menus, panels and tooltips, and how it opens.

use std::time::Duration;

use gpui::{BoxShadow, Styled, px};

use super::{
    style::{Theme, ring},
    theme::{FOCUS, MOTION, SHADOW, Shadow},
};

pub(crate) fn entrance(t: &Theme) -> Duration {
    Duration::try_from_secs_f32(t.motion_scale() * MOTION.overlay.seconds).unwrap_or_default()
}

/// The space between a trigger and its menu.
pub(crate) const GAP: f32 = 4.;

/// The room that a focus ring needs inside a view that scrolls, which clips it.
pub(crate) const RING: f32 = FOCUS.width + FOCUS.offset;

/// Style a menu or other floating surface before sizing and padding it.
pub fn surface<E: Styled>(panel: E, theme: &Theme) -> E {
    elevated(panel, theme, SHADOW.popup_near, SHADOW.popup_far)
}

pub(crate) fn elevated<E: Styled>(panel: E, t: &Theme, near: Shadow, far: Shadow) -> E {
    panel
        .bg(t.surface)
        .text_color(t.ink)
        .rounded(px(t.radii.xl))
        .shadow(elevation(t, near, far))
}

pub(crate) fn elevation(t: &Theme, near: Shadow, far: Shadow) -> Vec<BoxShadow> {
    let layer = |shadow: Shadow, color| {
        BoxShadow::new(px(0.), px(shadow.y), color)
            .blur_radius(px(shadow.blur))
            .spread_radius(px(shadow.spread))
    };
    vec![
        layer(far, t.popup_far),
        layer(near, t.popup_near),
        ring(t.popup_edge, 1.),
        ring(t.popup_highlight, 1.).inset(),
    ]
}
