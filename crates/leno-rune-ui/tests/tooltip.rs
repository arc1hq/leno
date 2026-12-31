use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, Controls, Panel, Theme, Tooltip, dialog, panel::Popup, theme, theme::TOOLTIP,
    tooltip::Model,
};
use rune::{Color, Cx, El, Env, Key, Runtime, Side, col, row};

const LONG: &str = "Collapse every open section in the outline, including the ones \
    that are scrolled out of view, and remember them for the next visit.";

struct App {
    tip: Model,
    dialog: Popup,
    style: Theme,
    side: Side,
    top: f32,
    text: &'static str,
    disabled: bool,
    presses: usize,
}

fn tip(s: &mut App) -> &mut Model {
    &mut s.tip
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let button = |key: &'static str| {
        ui.disabled(s.disabled)
            .button(key, key, ButtonKind::Outline, |s: &mut App, _| {
                s.presses += 1;
            })
    };
    let bold =
        Tooltip::new(s.style, "bold", s.text)
            .side(s.side)
            .build(button("bold"), &s.tip, tip);
    let italic = Tooltip::new(s.style, "italic", "Slant")
        .shortcut("⌘I")
        .build(button("italic"), &s.tip, tip);
    let save = Tooltip::new(s.style, "save", "Write to disk").build(button("save"), &s.tip, tip);
    let dialog = Panel::new(s.style, "Edit", "Details", "Change the name.", "Close")
        .content(save)
        .dialog(&s.dialog, |s: &mut App| &mut s.dialog);
    overlay::root(
        col()
            .w_full()
            .h_full()
            .padding(8.0)
            .pt(s.top)
            .items_start()
            .child(row().gap(8.0).child(bold).child(italic))
            .child(dialog),
    )
}

fn sized(size: (f32, f32), motion: f32) -> Runtime<App> {
    let app = App {
        tip: Model::new("tip"),
        dialog: dialog("edit"),
        style: theme(false).with_motion_scale(motion),
        side: Side::Top,
        top: 120.0,
        text: "Thicken",
        disabled: false,
        presses: 0,
    };
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.poll = Some(|s, _, tx| s.tip.poll(tx));
    rt.frame(0.0);
    rt
}

fn runtime() -> Runtime<App> {
    sized((480.0, 320.0), 0.0)
}

fn hover(rt: &mut Runtime<App>, key: &str) {
    let at = rt.find(key);
    assert!(at.is_some(), "{key} is missing");
    let (x, y) = at.unwrap_or_default();
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn rest(rt: &mut Runtime<App>, key: &str) {
    hover(rt, key);
    rt.frame(0.6);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
    rt.frame(0.0);
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn opacity(rt: &Runtime<App>) -> f32 {
    rt.presented("tip").map_or(0.0, |(_, opacity)| opacity)
}

/// WCAG contrast of `front` composited over the opaque `back`.
fn contrast(front: Color, back: Color) -> f32 {
    let mix = |f: f32, b: f32| f * front.a + b * (1.0 - front.a);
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
fn the_bubble_sits_centered_above_the_control_and_keeps_to_the_window() {
    let mut rt = runtime();
    rest(&mut rt, "italic");
    let (tip, control) = (rect(&rt, "tip"), rect(&rt, "italic"));
    assert!(
        (tip[1] + tip[3] + TOOLTIP.gap - control[1]).abs() < 0.6,
        "{tip:?} {control:?}"
    );
    let centers = (tip[0] + tip[2] / 2.0, control[0] + control[2] / 2.0);
    assert!((centers.0 - centers.1).abs() < 0.6, "{centers:?}");

    // No room above: it flips below.
    let mut rt = runtime();
    rt.update(|s, _| s.top = 8.0);
    rt.frame(0.0);
    rest(&mut rt, "italic");
    let (tip, control) = (rect(&rt, "tip"), rect(&rt, "italic"));
    assert!(
        (control[1] + control[3] + TOOLTIP.gap - tip[1]).abs() < 0.6,
        "{tip:?} {control:?}"
    );

    // A wide bubble by the left edge shifts instead of leaving the window.
    let mut rt = runtime();
    rt.update(|s, _| s.text = LONG);
    rt.frame(0.0);
    rest(&mut rt, "bold");
    let [x, _, width, _] = rect(&rt, "tip");
    assert!(x >= 0.0 && x + width <= 480.0, "{x} {width}");
}

#[test]
fn an_explicit_side_is_used_when_it_fits() {
    let mut rt = runtime();
    rt.update(|s, _| s.side = Side::Right);
    rt.frame(0.0);
    rest(&mut rt, "bold");
    let (tip, control) = (rect(&rt, "tip"), rect(&rt, "bold"));
    assert!(
        (control[0] + control[2] + TOOLTIP.gap - tip[0]).abs() < 0.6,
        "{tip:?} {control:?}"
    );
}

#[test]
fn long_text_wraps_at_the_maximum_width_and_in_a_narrow_window() {
    let mut rt = runtime();
    rest(&mut rt, "bold");
    let single = rect(&rt, "tip")[3];
    for window in [480.0, 200.0] {
        let mut rt = sized((window, 320.0), 0.0);
        rt.update(|s, _| s.text = LONG);
        rt.frame(0.0);
        rest(&mut rt, "bold");
        let [x, y, width, height] = rect(&rt, "tip");
        assert!(width <= TOOLTIP.max_width + 0.5, "{width}");
        assert!(
            x >= 0.0 && x + width <= window && y >= 0.0,
            "{x} {y} {width}"
        );
        assert!(height > single * 2.0, "{height} {single}");
    }
}

#[test]
fn text_and_shortcut_stay_readable_in_both_schemes() {
    for dark in [false, true] {
        let mut rt = runtime();
        rt.update(|s, _| s.style = theme(dark).with_motion_scale(0.0));
        rt.frame(0.0);
        rest(&mut rt, "italic");
        let elements = rt.elements();
        let back = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("tip"))
            .unwrap()
            .fill;
        assert!(back.a > 0.99);
        for text in ["Slant", "⌘I"] {
            let front = elements
                .iter()
                .find(|element| element.text.as_deref() == Some(text))
                .unwrap()
                .text_color
                .unwrap();
            let ratio = contrast(front, back);
            assert!(ratio >= 4.5, "{text} dark={dark}: {ratio}");
        }
    }
}

#[test]
fn the_text_describes_the_control_and_the_bubble_is_a_tooltip() {
    let mut rt = runtime();
    let described = |rt: &Runtime<App>, key: &str| {
        let tree = rt.accessibility_tree();
        let node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some(key))
            .unwrap();
        node.1.description().map(str::to_owned)
    };
    assert_eq!(described(&rt, "bold").as_deref(), Some("Thicken"));
    assert_eq!(described(&rt, "italic").as_deref(), Some("Slant ⌘I"));
    rest(&mut rt, "italic");
    let tree = rt.accessibility_tree();
    let (_, tip) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("tip"))
        .unwrap();
    assert_eq!(format!("{:?}", tip.role()), "Tooltip");
    assert_eq!(tip.label(), Some("Slant ⌘I"));
}

#[test]
fn a_dialogs_hint_draws_over_it_and_takes_escape_first() {
    let mut rt = runtime();
    for _ in 0..3 {
        press(&mut rt, Key::Tab);
    }
    assert_eq!(rt.presented_focus_key(), Some("edit-trigger"));
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Tab);
    while rt.presented_focus_key() != Some("save") {
        press(&mut rt, Key::Tab);
    }
    assert_eq!(rt.state.tip.active(), Some("save"));
    let order = |key: &str| {
        rt.elements()
            .iter()
            .position(|element| element.key.as_deref() == Some(key))
            .unwrap()
    };
    assert!(order("tip") > order("edit"));
    press(&mut rt, Key::Escape);
    assert!(!rt.state.tip.is_open() && rt.state.dialog.is_open());
    assert_eq!(rt.presented_focus_key(), Some("save"));
    press(&mut rt, Key::Escape);
    assert!(!rt.state.dialog.is_open());
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn a_hovered_hint_fades_while_focus_reduced_motion_and_zero_scale_do_not() {
    let mut rt = sized((480.0, 320.0), 1.0);
    hover(&mut rt, "bold");
    rt.frame(0.59);
    rt.frame(0.016);
    assert!((0.01..0.5).contains(&opacity(&rt)), "{}", opacity(&rt));
    rt.settle_all();
    rt.frame(0.0);
    assert!(opacity(&rt) > 0.99);
    hover(&mut rt, "italic");
    let bubbles = rt.elements();
    let bubbles: Vec<_> = bubbles
        .iter()
        .filter(|element| element.key.as_deref() == Some("tip"))
        .map(|bubble| bubble.opacity)
        .collect();
    assert_eq!(bubbles, [1.0], "one hint replaces the other");

    rt.key(Key::Escape.into());
    rt.frame(0.016);
    assert!(opacity(&rt) < 0.01, "{}", opacity(&rt));

    let mut rt = sized((480.0, 320.0), 1.0);
    press(&mut rt, Key::Tab);
    assert_eq!(rt.state.tip.active(), Some("bold"));
    assert!(opacity(&rt) > 0.99);

    let mut rt = sized((480.0, 320.0), 0.0);
    hover(&mut rt, "bold");
    rt.frame(0.59);
    rt.frame(0.016);
    assert!(opacity(&rt) > 0.99);

    // Reduced motion keeps the fade and drops the movement.
    let mut rt = sized((480.0, 320.0), 1.0);
    rt.set_system_reduced_motion(true);
    hover(&mut rt, "bold");
    rt.frame(0.59);
    rt.frame(0.016);
    let scale = rt
        .elements()
        .iter()
        .find(|element| element.key.as_deref() == Some("tip"))
        .unwrap()
        .scale;
    assert_eq!(scale, 1.0);
}

#[test]
fn wrapped_buttons_keep_their_place_and_still_press() {
    let plain = Runtime::new(
        (),
        |(), _| {
            let ui = Controls::new(theme(false).with_motion_scale(0.0));
            let button = |key| ui.button(key, key, ButtonKind::Outline, |(): &mut (), _| {});
            overlay::root(
                col()
                    .w_full()
                    .h_full()
                    .padding(8.0)
                    .pt(120.0)
                    .items_start()
                    .child(row().gap(8.0).child(button("bold")).child(button("italic"))),
            )
        },
        (480.0, 320.0),
        Env::default(),
    );
    let mut plain = plain;
    plain.frame(0.0);
    let mut rt = runtime();
    for key in ["bold", "italic"] {
        assert_eq!(rect(&rt, key), plain.presented(key).unwrap().0);
        rest(&mut rt, key);
        assert_eq!(rect(&rt, key), plain.presented(key).unwrap().0);
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.tip.is_open());
    }
    assert_eq!(rt.state.presses, 2);
}

#[test]
fn a_disabled_button_explains_itself_on_hover() {
    let mut rt = runtime();
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    rest(&mut rt, "bold");
    assert_eq!(rt.state.tip.active(), Some("bold"));
    assert!(rt.find("tip").is_some());
}
