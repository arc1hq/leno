use leno_theme::{Color, Density, Palette, Theme, inner_radius};

fn srgb(color: Color) -> [f32; 3] {
    let [_, r, g, b] = color.rgb.to_be_bytes();
    [r, g, b].map(|byte| f32::from(byte) / 255.0)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn over(overlay: Color, base: [f32; 3]) -> [f32; 3] {
    mix(base, srgb(overlay), overlay.alpha)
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
fn default_text_pairs_keep_contrast_across_both_schemes() {
    for p in [Palette::default(), Palette::new(true)] {
        for (text, background) in [
            (p.ink, p.bg),
            (p.ink, p.surface),
            (p.muted, p.bg),
            (p.muted, p.surface),
            (p.on_accent, p.accent),
            (p.on_accent, p.primary_top),
            (p.on_accent, p.accent_hover),
            (p.on_danger, p.danger),
            (p.error, p.bg),
            (p.error, p.surface),
            (p.success, p.bg),
            (p.success, p.surface),
            (p.muted, p.soft),
            (p.ink, p.pressed),
            (p.on_tooltip, p.tooltip),
        ] {
            assert_legible(text, srgb(background));
        }
    }
}

#[test]
fn srgb_layers_preserve_text_contrast_in_interactive_states() {
    for p in [Palette::default(), Palette::new(true)] {
        for background in [p.bg, p.surface] {
            let field = over(p.field, srgb(background));
            assert_legible(p.muted, field);
            assert_legible(p.ink, field);
            assert_legible(p.muted, over(p.tab_track, srgb(background)));
        }
        assert_legible(p.ink, over(p.item_highlight, srgb(p.surface)));
    }
}

#[test]
fn projection_keeps_custom_roles_separate_and_preserves_opacity() {
    let custom = Palette {
        surface: Color::srgb(0xff_12_34_56),
        focus: Color::srgb(0x01_02_03).alpha(0.3),
        ..Palette::new(true)
    };
    let converted = custom.map(|color| (color.rgb, color.alpha));
    assert_eq!(converted.surface, (0x12_34_56, 1.0));
    assert_eq!(converted.focus, (0x01_02_03, 0.3));
    assert_eq!(converted.map(|(rgb, a)| Color::srgb(rgb).alpha(a)), custom);
}

#[test]
fn opacity_replacement_stays_within_the_renderable_range() {
    let ink = Color::srgb(0x01_02_03);
    assert_eq!(ink.alpha(0.2).alpha(1.5), ink);
    assert_eq!(ink.alpha(-0.3), ink.alpha(0.0));
    assert_eq!(ink.alpha(f32::NAN), ink.alpha(0.0));
}

#[test]
fn concentric_corners_saturate_at_the_outer_radius_and_zero() {
    assert_eq!(
        [1.0, 4.0, 19.0, -3.0].map(|inset| inner_radius(8.0, inset)),
        [7.0, 4.0, 0.0, 8.0]
    );
}

#[test]
fn brand_and_focus_overrides_commute_with_color_projection() {
    let fill = Color::srgb(0x18_4e_49);
    let hover = Color::srgb(0x12_3c_38);
    let ink = Color::srgb(0xff_ff_ff);
    let halo = fill.alpha(0.18);
    let project = |color: Color| Box::new(color);
    let original = Palette::default();
    let custom = original
        .with_accent(fill, hover, ink)
        .with_focus(fill, halo);
    let projected = original
        .map(project)
        .with_accent(project(fill), project(hover), project(ink))
        .with_focus(project(fill), project(halo));
    assert_eq!(projected, custom.map(project));
    assert_eq!(custom.primary_top, hover);
    assert_eq!(custom.field_focus, fill);
    assert_eq!(custom.field_ring, halo);
    assert_eq!(custom.primary_hover, original.primary_hover);
    assert_eq!(custom.danger, original.danger);
}

#[test]
fn directly_constructed_swatches_normalize_before_projection() {
    let rgb = 0xff_12_34_56;
    for (alpha, expected) in [
        (f32::NAN, 0.0),
        (f32::NEG_INFINITY, 0.0),
        (f32::INFINITY, 1.0),
        (0.38, 0.38),
    ] {
        assert_eq!(
            Color { rgb, alpha }.normalized(),
            Color::srgb(0x12_34_56).alpha(expected)
        );
    }
}

#[test]
fn indicator_timing_honors_reduced_motion_without_stretching_navigation() {
    let theme = Theme::new(Palette::default());
    let full = theme.indicator_duration();
    for (scale, expected) in [(0.0, 0.0), (0.5, full * 0.5), (2.0, full), (f32::NAN, full)] {
        assert!(
            (theme.with_motion_scale(scale).indicator_duration() - expected).abs() < f32::EPSILON
        );
    }
}

#[test]
fn text_areas_grow_by_whole_lines_from_the_input_height() {
    for density in [Density::Regular, Density::Compact] {
        let theme = Theme::new(Palette::default()).with_density(density);
        let line = theme.sizes().field.line_height;
        let input = theme.control().height;
        for (rows, extra) in [(0, 0.0), (1, 0.0), (4, 3.0)] {
            let expected = input + extra * line;
            assert!((theme.textarea_height(rows) - expected).abs() < f32::EPSILON);
        }
    }
}

#[test]
fn component_sizes_can_change_per_theme_and_survive_projection() {
    let mut theme = Theme::new(Palette::default());
    theme.metrics.slider.thumb = 20.0;
    theme.metrics.compact.control.height = 30.0;
    theme.metrics.button.sm.padding = 14.0;
    theme.radii.md = -2.0;
    let paint = theme.map(|color| color.rgb);
    assert_eq!(paint.metrics, theme.metrics);
    assert_eq!(paint.metrics.slider.inset(), 10.0);
    assert_eq!(paint.metrics.slider.hit(), 36.0);
    assert_eq!(paint.control().height, 32.0);
    let compact = paint.with_density(Density::Compact);
    assert_eq!(compact.control().height, 30.0);
    assert_eq!(compact.control().radius, 0.0);
    assert_eq!(paint.metrics.button.sm.padding, 14.0);
}
