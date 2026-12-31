use leno_rune_ui::{
    ButtonKind, Controls, Density, Select, TabVariant, Tabs, palette,
    select::Model,
    theme,
    theme::{Color, Palette, RADIUS, Radii},
};
use rune::{Env, Runtime, col, text};

#[test]
fn projection_preserves_view_settings_and_normalizes_raw_swatches() {
    let mut colors = Palette::new(true);
    colors.accent = Color {
        rgb: 0xab_12_34_56,
        alpha: 1.7,
    };
    colors.focus.alpha = f32::NAN;
    let settings = theme::Theme::new(colors)
        .with_density(Density::Compact)
        .with_radii(Radii { md: 3., ..RADIUS })
        .with_motion_scale(0.5);
    let paint = palette(settings);
    assert_eq!(paint.accent, rune::Color::srgb(0x12_34_56));
    assert_eq!(paint.focus, theme(true).focus.alpha(0.));
    assert_eq!(paint.control(), settings.control());
    assert!((paint.motion_scale() - 0.5).abs() < f32::EPSILON);
    assert_eq!(palette(Palette::default()), theme(false));
}

#[test]
fn controls_inherit_density_and_corners_until_overridden() {
    let mut rt = Runtime::new(
        Model::default(),
        |model, _| {
            let compact = theme(false)
                .with_density(Density::Compact)
                .with_radii(Radii {
                    md: 3.,
                    lg: 7.,
                    ..RADIUS
                });
            let controls = Controls::new(compact);
            let button =
                |ui: Controls, id| ui.button(id, id, ButtonKind::Primary, |_: &mut Model, _| {});
            let select =
                |field: Select<'_>| field.build(compact, model, &[], |_: &mut Model, _, _| {});
            col()
                .items_start()
                .child(button(Controls::new(theme(false)), "default"))
                .child(button(controls, "save"))
                .child(button(controls.compact(false), "cancel"))
                .child(select(Select::new("filter", "Filter")))
                .child(select(
                    Select::new("sort", "Sort").density(Density::Regular),
                ))
        },
        (320., 240.),
        Env::default(),
    );
    rt.frame(0.);
    let elements = rt.elements();
    for (key, height, radius) in [
        ("default", 32., 8.),
        ("save", 28., 3.),
        ("cancel", 32., 7.),
        ("filter", 28., 3.),
        ("sort", 32., 7.),
    ] {
        let el = elements
            .iter()
            .find(|el| el.key.as_deref() == Some(key))
            .unwrap();
        assert_eq!([el.rect[3], el.radius], [height, radius], "{key}");
    }
}

#[test]
fn zero_motion_moves_the_indicator_and_thumb_on_the_first_frame() {
    let mut rt = Runtime::new(
        false,
        |on, _| {
            let paint = theme(false).with_motion_scale(0.);
            col()
                .items_start()
                .child(Controls::new(paint).switch(
                    "toggle",
                    "Preview",
                    *on,
                    |s: &mut bool, value, _| *s = value,
                ))
                .child(
                    Tabs::new("view", "View")
                        .variant(TabVariant::Pill)
                        .tab("write", "Write")
                        .tab("read", "Read")
                        .build(
                            paint,
                            if *on { "read" } else { "write" },
                            |key| text(key),
                            |s: &mut bool, key, _| *s = key == "read",
                        ),
                )
        },
        (280., 160.),
        Env::default(),
    );
    rt.frame(0.);
    let x = |rt: &Runtime<bool>, key: &str| rt.presented(key).unwrap().0[0];
    let start = [x(&rt, "toggle-thumb"), x(&rt, "view-pill-write")];
    let (px, py) = rt.find("read").unwrap();
    rt.pointer_down(px, py);
    rt.pointer_up(px, py);
    rt.frame(0.);
    let changed = [x(&rt, "toggle-thumb"), x(&rt, "view-pill-read")];
    assert!(changed[0] > start[0] && changed[1] > start[1]);
    rt.settle_all();
    rt.frame(0.);
    assert_eq!(changed, [x(&rt, "toggle-thumb"), x(&rt, "view-pill-read")]);
}
