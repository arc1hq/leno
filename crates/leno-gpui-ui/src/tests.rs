//! Tests of parts that the kit keeps to itself.

use gpui::{Hsla, Rgba, Styled};

use crate::{field_box::Surface, theme, tooltip::SHORTCUT};

fn look(focused: bool, invalid: bool, disabled: bool) -> (Option<Hsla>, Vec<Hsla>) {
    let surface = Surface {
        focused,
        invalid,
        disabled,
    };
    let mut root = surface.build(&theme(false));
    let style = root.style();
    let shadows = style.box_shadow.clone().unwrap_or_default();
    (
        style.border_color,
        shadows.iter().map(|shadow| shadow.color).collect(),
    )
}

#[test]
fn invalid_replaces_the_border_and_halo_and_disabled_drops_the_halo() {
    let t = theme(false);
    let drop = t.field_shadow;
    let cases = [
        ((false, false, false), t.field_edge, vec![drop]),
        (
            (true, false, false),
            t.field_focus,
            vec![drop, t.field_ring],
        ),
        ((true, false, true), t.field_edge, vec![drop]),
        ((false, true, false), t.field_error, vec![drop]),
        (
            (true, true, false),
            t.field_error,
            vec![drop, t.field_error_ring],
        ),
        ((true, true, true), t.field_error, vec![drop]),
    ];
    for ((focused, invalid, disabled), border, shadows) in cases {
        assert_eq!(look(focused, invalid, disabled), (Some(border), shadows));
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
