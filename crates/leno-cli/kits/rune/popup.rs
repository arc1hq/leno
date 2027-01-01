// SPDX-License-Identifier: MIT-0

//! The raised surface of menus, panels and tooltips, and how it opens.

use super::style::{Theme, label, text_style, transition};
use super::theme::{self, FOCUS, MOTION, SHADOW, TYPE};
use rune::{Align, El, Shadow, Side, Transition, Vec2, col};

/// The room that a focus ring needs inside a view that scrolls, which clips it.
pub(crate) const RING: f32 = FOCUS.width + FOCUS.offset;

pub(crate) fn modal_transition(effect: Transition, theme: &Theme) -> Transition {
    transition(effect, MOTION.modal, MOTION.exit, theme.motion_scale())
}

/// Animate from the resolved anchor edge, including after a placement flip.
pub fn anchored(panel: El, key: &str, alignment: Align) -> El {
    anchored_on(panel, key, Side::Bottom, alignment, 1.0)
}

pub(crate) fn anchored_on(panel: El, key: &str, side: Side, alignment: Align, scale: f32) -> El {
    let (side, align) = rune::memo::anchor_placement(key).unwrap_or((side, alignment));
    let along = match align {
        Align::Start => 0.0,
        Align::Center => 0.5,
        Align::End => 1.0,
    };
    let origin = match side {
        Side::Top => Vec2::new(along, 1.0),
        Side::Bottom => Vec2::new(along, 0.0),
        Side::Left => Vec2::new(1.0, along),
        Side::Right => Vec2::new(0.0, along),
    };
    panel.instant_changes().transition(transition(
        Transition {
            removal: Transition::opacity().removal,
            ..Transition::scale_anchor(MOTION.enter_scale, origin)
        },
        MOTION.overlay,
        MOTION.exit,
        scale,
    ))
}

/// A raised panel column, before sizing, positioning and event bindings.
pub fn surface(t: Theme) -> El {
    elevated(&t, SHADOW.popup_near, SHADOW.popup_far)
}

pub(crate) fn elevated(t: &Theme, near: theme::Shadow, far: theme::Shadow) -> El {
    let face = col()
        .focus_ring(FOCUS.width, FOCUS.offset, t.focus)
        .fill(t.surface)
        .radius(t.radii.xl);
    raise(face, t, near, far)
}

/// Cast the shadows of something that floats.
pub(crate) fn raise(base: El, t: &Theme, near: theme::Shadow, far: theme::Shadow) -> El {
    let layer = |shadow: theme::Shadow, color| Shadow {
        y: shadow.y,
        blur: shadow.blur,
        spread: shadow.spread,
        color,
        ..Shadow::default()
    };
    base.box_shadow(layer(far, t.popup_far))
        .box_shadow(layer(near, t.popup_near))
        .box_shadow(Shadow {
            spread: 1.0,
            color: t.popup_edge,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            spread: 1.0,
            color: t.popup_highlight,
            inset: true,
            ..Shadow::default()
        })
}

pub(crate) fn description(value: &str, theme: &Theme, room: f32) -> El {
    let style = text_style(TYPE.body);
    let height = |width| rune::text::measure(value, &[], style, Some(width)).1;
    let original = height(room);
    let mut width = room;
    if original > TYPE.body.line_height * 1.5 && original <= TYPE.body.line_height * 4.5 {
        let mut low = 0.0;
        for _ in 0..8 {
            let mid = f32::midpoint(low, width);
            if height(mid) > original {
                low = mid;
            } else {
                width = mid;
            }
        }
    }
    label(value, TYPE.body, theme.muted)
        .w_full()
        .max_w(width.ceil())
        .wrap()
}
