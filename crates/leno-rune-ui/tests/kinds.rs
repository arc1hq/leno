use leno_rune_ui::{BadgeKind, ButtonKind, ButtonSize, Density, theme};
use rune::Color;

fn srgb(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b].map(|value| {
        if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        }
    })
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn over(overlay: Color, base: [f32; 3]) -> [f32; 3] {
    mix(base, srgb(overlay), overlay.a)
}

fn luminance(rgb: [f32; 3]) -> f32 {
    let [r, g, b] = rgb.map(|value| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn assert_legible(text: Color, background: [f32; 3]) {
    let a = luminance(over(text, background));
    let b = luminance(background);
    let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
    assert!(contrast >= 4.5, "{text:?} on {background:?}: {contrast}");
}

#[test]
fn button_labels_keep_contrast_across_the_line_box_in_srgb() {
    for theme in [theme(false), theme(true)] {
        for kind in [
            ButtonKind::Primary,
            ButtonKind::Danger,
            ButtonKind::Outline,
            ButtonKind::Trigger,
        ] {
            let colors = kind.colors(&theme);
            let start = over(colors.top, srgb(colors.fill));
            let end = over(colors.bottom, srgb(colors.fill));
            for density in [Density::Regular, Density::Compact] {
                let control = theme.with_density(density).control();
                let inset = (control.height - control.font.line_height) / (2.0 * control.height);
                for y in [inset, 1.0 - inset] {
                    let rest = mix(start, end, y);
                    let hover = over(colors.hover, rest);
                    for state in [rest, hover, over(colors.hover, hover)] {
                        assert_legible(colors.ink, state);
                    }
                }
            }
        }
    }
}

#[test]
fn flat_buttons_keep_contrast_over_panels_and_page_surfaces() {
    for theme in [theme(false), theme(true)] {
        for kind in [ButtonKind::Secondary, ButtonKind::Ghost, ButtonKind::Link] {
            assert!(kind.is_flat());
            let colors = kind.colors(&theme);
            for surface in [theme.bg, theme.surface] {
                let fill = over(colors.fill, srgb(surface));
                let hover = over(colors.hover, fill);
                for state in [fill, hover, over(colors.hover, hover)] {
                    assert_legible(colors.ink, state);
                }
            }
        }
    }
}

#[test]
fn badge_text_keeps_contrast_on_its_own_tint() {
    for theme in [theme(false), theme(true)] {
        for kind in [
            BadgeKind::Primary,
            BadgeKind::Secondary,
            BadgeKind::Outline,
            BadgeKind::Info,
            BadgeKind::Success,
            BadgeKind::Warning,
            BadgeKind::Danger,
        ] {
            let colors = kind.colors(&theme);
            for surface in [theme.bg, theme.surface] {
                assert_legible(colors.ink, over(colors.fill, srgb(surface)));
            }
        }
    }
}

#[test]
fn explicit_button_sizes_follow_custom_corners_and_override_density() {
    let mut theme = theme(false);
    theme.radii.md = 3.;
    theme.metrics.button.sm.padding = 14.;
    let compact = theme.with_density(Density::Compact);
    assert_eq!(ButtonSize::Default.metrics(&compact), compact.control());
    for size in [ButtonSize::Xs, ButtonSize::Sm, ButtonSize::Lg] {
        assert_eq!(size.metrics(&compact), size.metrics(&theme));
    }
    assert_eq!(ButtonSize::Xs.metrics(&compact).radius, 3.);
    assert_eq!(ButtonSize::Sm.metrics(&theme).padding, 14.);
    assert!(ButtonSize::Lg.metrics(&compact).height > theme.control().height);
}
