//! Tests of parts that the kit keeps to itself.

use gpui::{Rgba, StyleRefinement, Styled};

use crate::{field_box::Surface, theme, tooltip::SHORTCUT};

fn surface(focused: bool, invalid: bool, disabled: bool) -> Surface {
    Surface {
        focused,
        invalid,
        disabled,
    }
}

#[test]
fn invalid_replaces_the_border_and_halo_and_disabled_drops_the_halo() {
    let t = theme(false);
    let cases = [
        (surface(false, false, false), t.field_edge, None),
        (
            surface(true, false, false),
            t.field_focus,
            Some(t.field_ring),
        ),
        (surface(true, false, true), t.field_edge, None),
        (surface(false, true, false), t.field_error, None),
        (
            surface(true, true, false),
            t.field_error,
            Some(t.field_error_ring),
        ),
        (surface(true, true, true), t.field_error, None),
    ];
    for (surface, border, halo) in cases {
        let mut root = surface.build(&t, &StyleRefinement::default());
        assert_eq!(root.style().border_color, Some(border));
        assert_eq!(surface.halo(&t), halo);
    }
}

/// GPUI paints a shadow behind the whole box.
#[test]
fn nothing_shows_through_a_clear_or_faded_field() {
    for (dark, disabled, shadows) in [(false, false, 1), (false, true, 0), (true, false, 0)] {
        let surface = surface(!disabled, false, disabled);
        let mut root = surface.build(&theme(dark), &StyleRefinement::default());
        let drawn = root.style().box_shadow.as_ref().map_or(0, Vec::len);
        assert_eq!(drawn, shadows, "dark={dark} disabled={disabled}");
    }
}

/// WCAG contrast of `front` composited over the opaque `back`.
fn contrast(front: Rgba, back: Rgba) -> f32 {
    let mix = |f: f32, b: f32| f * front.a + b * (1. - front.a);
    let light = |r: f32, g: f32, b: f32| {
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    };
    let a = light(
        mix(front.r, back.r),
        mix(front.g, back.g),
        mix(front.b, back.b),
    );
    let b = light(back.r, back.g, back.b);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn text_and_shortcut_stay_readable_in_both_schemes() {
    for dark in [false, true] {
        let t = theme(dark);
        for text in [t.on_tooltip, t.on_tooltip.opacity(SHORTCUT)] {
            let ratio = contrast(text.into(), t.tooltip.into());
            assert!(ratio >= 4.5, "dark={dark}: {ratio}");
        }
    }
}
