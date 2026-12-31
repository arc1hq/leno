use leno_rune_ui::{
    Avatar, AvatarGroup, AvatarSize, Badge, BadgeKind, Kbd, Meter, Separator, Skeleton, Spinner,
    Theme, icons, theme, theme::METRICS,
};
use rune::{
    Color, Direction, El, Env, Runtime, col, el, row,
    rune_a11y::{Node, Orientation},
};

type Scene = (Theme, Direction, fn(Theme) -> El);

fn scene(draw: fn(Theme) -> El, motion: f32, dir: Direction) -> Runtime<Scene> {
    let style = theme(false).with_motion_scale(motion);
    let mut rt = Runtime::new(
        (style, dir, draw),
        |(style, dir, draw), _| {
            col()
                .dir(*dir)
                .w_full()
                .h_full()
                .items_start()
                .child(draw(*style))
        },
        (300.0, 300.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt
}

fn still(draw: fn(Theme) -> El) -> Runtime<Scene> {
    scene(draw, 1.0, Direction::Ltr)
}

fn rect(rt: &Runtime<Scene>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.6, "{a} {b}");
}

/// Everything assistive technology reads, as role and name.
fn spoken(rt: &Runtime<Scene>) -> Vec<(String, String)> {
    let tree = rt.accessibility_tree();
    let name = |node: &Node| node.label().or(node.value()).unwrap_or_default().to_owned();
    tree.nodes
        .iter()
        .map(|(_, node)| (format!("{:?}", node.role()), name(node)))
        .filter(|(role, name)| role != "Window" && !name.is_empty())
        .collect()
}

fn pair(role: &str, name: &str) -> (String, String) {
    (role.into(), name.into())
}

fn node(rt: &Runtime<Scene>, key: &str) -> Node {
    let tree = rt.accessibility_tree();
    let found = tree
        .nodes
        .into_iter()
        .find(|(_, node)| node.author_id() == Some(key));
    assert!(found.is_some(), "{key} has no node");
    found.map_or_else(Default::default, |(_, node)| node)
}

#[test]
fn separators_fill_the_width_or_take_the_height_of_their_row() {
    let rt = still(|t| {
        col()
            .w(200.0)
            .child(Separator::horizontal(t).build().key("across"))
            .child(
                row()
                    .child(el().size(30.0, 40.0))
                    .child(Separator::vertical(t).build().key("down"))
                    .child(el().size(30.0, 10.0)),
            )
    });
    assert_eq!(rect(&rt, "across")[2..], [200.0, METRICS.separator]);
    assert_eq!(rect(&rt, "down")[2..], [METRICS.separator, 40.0]);
    let across = node(&rt, "across").orientation();
    assert_eq!(across, Some(Orientation::Horizontal));
    let down = node(&rt, "down").orientation();
    assert_eq!(down, Some(Orientation::Vertical));
}

#[test]
fn a_badge_hugs_its_text_and_keeps_its_icon_silent() {
    let rt = still(|t| {
        col()
            .items_start()
            .child(Badge::new(t, "Paid").build().key("plain"))
            .child(
                Badge::new(t, "Paid")
                    .kind(BadgeKind::Success)
                    .icon(&icons::CHECK)
                    .build()
                    .key("marked"),
            )
    });
    let m = METRICS.badge;
    let [plain, marked] = ["plain", "marked"].map(|key| rect(&rt, key));
    assert_eq!([plain[3], marked[3]], [m.height; 2]);
    let icon = m.icon + m.gap + m.icon_padding - m.padding;
    near(marked[2] - plain[2], icon);
    assert!(plain[2] < 60.0, "{plain:?}");
    let paid = spoken(&rt).into_iter().filter(|(_, name)| name == "Paid");
    assert_eq!(paid.count(), 2);
    assert_eq!(spoken(&rt).len(), 2);
}

#[test]
fn a_shortcut_reads_as_one_name_and_its_caps_are_at_least_square() {
    let rt = still(|t| {
        let cap = |cap: El| cap.key("cap");
        col()
            .items_start()
            .child(Kbd::new(t, &["I"]).style_key(&cap).build().key("narrow"))
            .child(Kbd::new(t, &["Ctrl", "K"]).build().key("wide"))
            .child(Kbd::new(t, &["⌘", "K"]).label("Command K").build())
    });
    let side = METRICS.kbd.height;
    assert_eq!(rect(&rt, "cap")[2..], [side, side]);
    assert_eq!(rect(&rt, "wide")[3], side);
    assert!(rect(&rt, "wide")[2] > 2.0 * side + METRICS.kbd.gap);
    let names: Vec<_> = spoken(&rt).into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["I", "Ctrl K", "Command K"]);
}

#[test]
fn only_a_labelled_spinner_is_announced() {
    let rt = still(|t| {
        col()
            .child(Spinner::new(t).label("Loading").build("said"))
            .child(Spinner::new(t).size(24.0).build("silent"))
    });
    assert_eq!(spoken(&rt), [pair("Status", "Loading")]);
    assert_eq!(rect(&rt, "said")[2..], [METRICS.spinner; 2]);
    assert_eq!(rect(&rt, "silent")[2..], [24.0; 2]);
}

#[test]
fn a_spinner_turns_even_where_motion_is_off() {
    let turned = |motion: f32, reduced: bool| {
        let mut rt = scene(|t| Spinner::new(t).build("busy"), motion, Direction::Ltr);
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        let angle = |rt: &Runtime<Scene>| rt.elements().iter().find_map(|e| e.loop_phase);
        let start = angle(&rt);
        rt.frame(0.2);
        assert!(start.is_some());
        start != angle(&rt)
    };
    assert!(turned(1.0, false));
    assert!(turned(1.0, true));
    assert!(turned(0.0, false));
}

#[test]
fn skeleton_text_ends_short_and_bands_line_up() {
    let mut rt = still(|t| {
        col()
            .w(250.0)
            .child(Skeleton::text(t, 3).build("lines"))
            .child(Skeleton::text(t, 1).build("line"))
            .child(Skeleton::block(t, 60.0).build("block"))
            .child(Skeleton::circle(t, 40.0).build("circle"))
    });
    let m = METRICS.skeleton;
    assert_eq!(rect(&rt, "lines")[2..], [250.0, 3.0 * m.line + 2.0 * m.gap]);
    assert_eq!(rect(&rt, "line")[2..], [250.0, m.line]);
    assert_eq!(rect(&rt, "block")[2..], [250.0, 60.0]);
    assert_eq!(rect(&rt, "circle")[2..], [40.0, 40.0]);
    assert_eq!(spoken(&rt), Vec::new());
    let wide = |rt: &Runtime<Scene>, width: f32| -> Vec<f32> {
        rt.elements()
            .into_iter()
            .filter(|e| (e.rect[2] - width).abs() < 0.1)
            .map(|e| e.rect[0])
            .collect()
    };
    assert!(!wide(&rt, 150.0).is_empty(), "the last line is shorter");
    let mut before = f32::NEG_INFINITY;
    for wait in [0.0, 0.3, 0.4] {
        rt.frame(wait);
        let bands = wide(&rt, m.band);
        assert_eq!(bands.len(), 6);
        for band in &bands[1..5] {
            near(*band, bands[0]);
        }
        assert!(bands[0] > before);
        before = bands[0];
    }
}

#[test]
fn a_skeleton_pulses_in_place_where_motion_is_off() {
    let draw = |t| Skeleton::block(t, 60.0).build("block");
    let mut rt = scene(draw, 0.0, Direction::Ltr);
    let seen = |rt: &Runtime<Scene>| -> Vec<([f32; 4], f32)> {
        rt.elements()
            .into_iter()
            .map(|e| (e.rect, e.opacity))
            .collect()
    };
    let start = seen(&rt);
    rt.frame(0.6);
    let later = seen(&rt);
    let rects = |seen: &[([f32; 4], f32)]| seen.iter().map(|(rect, _)| *rect).collect::<Vec<_>>();
    assert_eq!(rects(&start), rects(&later));
    assert_ne!(start, later);

    let mut rt = scene(draw, 1.0, Direction::Ltr);
    rt.set_system_reduced_motion(true);
    rt.frame(0.1);
    rt.frame(0.1);
    let shown = |key: &str| rt.presented(key).map(|(_, opacity)| opacity > 0.0);
    assert_eq!((shown("sweep"), shown("pulse")), (Some(false), Some(true)));
}

#[test]
fn an_avatar_reads_as_one_picture_with_its_status() {
    let rt = still(|t| {
        let photo = el().fill(Color::srgb(0x33_66_99)).key("photo");
        col()
            .child(Avatar::new(t, "Ada Lovelace").build().key("initials"))
            .child(
                Avatar::new(t, "Alan Turing")
                    .size(AvatarSize::Lg)
                    .image(photo)
                    .badge(t.success, "Online")
                    .build()
                    .key("picture"),
            )
            .child(Avatar::new(t, "Grace Hopper").image(None).build())
    });
    assert_eq!(
        spoken(&rt),
        [
            pair("Image", "Ada Lovelace"),
            pair("Image", "Alan Turing, Online"),
            pair("Image", "Grace Hopper"),
        ]
    );
    let texts: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert_eq!(texts, ["AL", "GH"]);
    assert_eq!(rect(&rt, "photo"), rect(&rt, "picture"));
}

#[test]
fn an_avatar_group_overlaps_toward_the_end_and_counts_the_rest() {
    let draw = |t: Theme| {
        let people = [
            "Ada Lovelace",
            "Alan Turing",
            "Grace Hopper",
            "Barbara Liskov",
        ];
        AvatarGroup::new(t, "Team")
            .size(AvatarSize::Sm)
            .max(2)
            .build(people.map(|name| {
                Avatar::new(t, name)
                    .size(AvatarSize::Lg)
                    .badge(t.success, "Online")
            }))
            .key("team")
    };
    for dir in [Direction::Ltr, Direction::Rtl] {
        let rt = scene(draw, 1.0, dir);
        assert_eq!(
            spoken(&rt),
            [
                pair("Group", "Team"),
                pair("Image", "Ada Lovelace, Online"),
                pair("Image", "Alan Turing, Online"),
                pair("Image", "2 more"),
            ]
        );
        let size = METRICS.avatar.sm.size;
        let step = size - METRICS.avatar.overlap;
        let team = rect(&rt, "team");
        near(team[2], size + 2.0 * step);
        let members: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| e.label.is_some() && e.label.as_deref() != Some("Team"))
            .map(|e| e.rect)
            .collect();
        for (at, member) in (0_u8..).zip(&members) {
            assert_eq!(member[2..], [size, size]);
            let along = f32::from(at) * step;
            if dir == Direction::Ltr {
                near(member[0], team[0] + along);
            } else {
                near(member[0] + size, team[0] + team[2] - along);
            }
        }
        let badge = rect(&rt, "badge");
        let badge = badge[0] + badge[2] / 2.0 > members[0][0] + size / 2.0;
        assert_eq!(badge, dir == Direction::Ltr);
    }
}

#[test]
fn a_meter_reports_a_measurement_and_draws_its_share() {
    let mut rt = still(|t| {
        let bar = |bar: El| bar.fill(t.warning);
        let track = |track: El| track.h(9.0);
        let text = |value: f64| format!("{value} of 512 GB");
        col()
            .w(200.0)
            .child(
                Meter::new(t, "Storage", 128.0)
                    .range(0.0, 512.0)
                    .label(true)
                    .format(&text)
                    .style_bar(&bar)
                    .style_track(&track)
                    .build()
                    .key("storage"),
            )
            .child(Meter::new(t, "Unknown", f64::NAN).build().key("unknown"))
    });
    let bar = node(&rt, "storage");
    assert_eq!(format!("{:?}", bar.role()), "Meter");
    assert_eq!(bar.label(), Some("Storage"));
    assert_eq!(bar.numeric_value(), Some(128.0));
    assert_eq!(bar.max_numeric_value(), Some(512.0));
    assert_eq!(bar.value(), Some("128 of 512 GB"));
    let texts: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert_eq!(texts, ["Storage", "128 of 512 GB"]);
    near(rect(&rt, "fill")[2], 50.0);
    near(rect(&rt, "track")[3], 9.0);
    let warning = rt.state.0.warning;
    assert!(rt.elements().iter().any(|e| e.fill == warning));
    assert_eq!(node(&rt, "unknown").numeric_value(), Some(0.0));
    rt.frame(0.1);
    assert!(!rt.animating(), "a meter never sweeps");
}
