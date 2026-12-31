use leno_rune_ui::{
    ButtonSize, Controls, SegmentedControl, Status, Theme, ToggleGroup, icons, theme,
    toggle::{Input, Model},
};
use rune::{Cx, Direction, El, Env, Key, Runtime, col, rune_a11y::Toggled};

struct App {
    style: Theme,
    dir: Direction,
    disabled: bool,
    muted: bool,
    formats: Model,
    range: String,
    sent: usize,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style).disabled(s.disabled);
    let mute = ui.toggle("mute", "Mute", s.muted, |s: &mut App, on, _| s.muted = on);
    let pin = ui.status(Status::Busy).toggle_with_icon(
        "pin",
        "Pin",
        false,
        &icons::PLUS,
        |s: &mut App, _, _| s.sent += 100,
    );
    let formats = ToggleGroup::new(s.style, "formats", "Text format")
        .item("bold", "Bold")
        .item_enabled("italic", "Italic", false)
        .item("underline", "Underline")
        .item("strike", "Strike")
        .size(ButtonSize::Sm)
        .disabled(s.disabled)
        .build(&s.formats, |s: &mut App, key, _| {
            s.sent += 1;
            s.formats.on(Input::Press(key.to_owned()));
        });
    let range = SegmentedControl::new(s.style, "range", "Range")
        .option("day", "Day")
        .option("week", "Week")
        .option_enabled("quarter", "Quarter", false)
        .option("month", "A much longer month")
        .disabled(s.disabled)
        .build(&s.range, |s: &mut App, key, _| {
            s.sent += 1;
            key.clone_into(&mut s.range);
        });
    col()
        .dir(s.dir)
        .w(360.0)
        .items_start()
        .children([mute, pin, formats, range])
}

fn runtime(dir: Direction, motion: f32) -> Runtime<App> {
    let app = App {
        style: theme(false).with_motion_scale(motion),
        dir,
        disabled: false,
        muted: false,
        formats: Model::multiple(vec!["underline".into()]),
        range: "week".into(),
        sent: 0,
    };
    let mut rt = Runtime::new(app, view, (360.0, 200.0), Env::default());
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let [x, y, w, h] = rect(rt, key);
    let at = (x + w / 2.0, y + h / 2.0);
    rt.pointer_move(at.0, at.1);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<App>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn fill(rt: &Runtime<App>, key: &str) -> Option<rune::Color> {
    let elements = rt.elements();
    let found = elements.iter().find(|e| e.key.as_deref() == Some(key));
    found.and_then(|e| e.effective_fill)
}

fn focused(rt: &Runtime<App>) -> &str {
    rt.presented_focus_key().unwrap_or_default()
}

/// Role, name and whether it is on.
fn state(rt: &Runtime<App>, key: &str) -> (String, Option<Toggled>, bool) {
    let tree = rt.accessibility_tree();
    let found = tree
        .nodes
        .into_iter()
        .find(|(_, node)| node.author_id() == Some(key));
    assert!(found.is_some(), "{key} has no node");
    let node = found.map_or_else(Default::default, |(_, node)| node);
    (
        format!("{:?}", node.role()),
        node.toggled(),
        node.is_disabled(),
    )
}

#[test]
fn a_toggle_stays_pressed_and_keeps_its_fill_under_the_pointer() {
    let mut rt = runtime(Direction::Ltr, 0.0);
    let off = Some(Toggled::False);
    assert_eq!(state(&rt, "mute"), ("Button".into(), off, false));
    click(&mut rt, "mute");
    rt.frame(0.5);
    assert!(rt.state.muted);
    assert_eq!(state(&rt, "mute").1, Some(Toggled::True));
    let pressed = rt.state.style.pressed;
    assert_eq!(fill(&rt, "mute"), Some(pressed));
    rt.pointer_move(359.0, 199.0);
    rt.frame(0.5);
    assert_eq!(fill(&rt, "mute"), Some(pressed));
    press(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.muted);
    click(&mut rt, "pin");
    assert_eq!(rt.state.sent, 0, "a busy toggle waits");
}

#[test]
fn a_group_is_one_tab_stop_whose_arrows_do_not_press() {
    let mut rt = runtime(Direction::Ltr, 0.0);
    rt.update(|_, tx| tx.focus("pin", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "underline", "a pressed toggle takes the stop");
    press(&mut rt, Key::Right);
    assert_eq!(focused(&rt), "strike");
    press(&mut rt, Key::Home);
    assert_eq!(focused(&rt), "bold");
    press(&mut rt, Key::Right);
    assert_eq!(focused(&rt), "underline", "a disabled toggle is skipped");
    press(&mut rt, Key::End);
    assert_eq!(focused(&rt), "strike");
    assert_eq!(rt.state.sent, 0);
    press(&mut rt, Key::Enter);
    assert!(rt.state.formats.is_chosen("strike"));
    assert!(rt.state.formats.is_chosen("underline"));
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "week");
    assert!(rt.find_by_role("group", "Text format").is_ok());

    let mut rt = runtime(Direction::Rtl, 0.0);
    rt.update(|_, tx| tx.focus("underline", true));
    rt.frame(0.0);
    press(&mut rt, Key::Left);
    assert_eq!(focused(&rt), "strike");
}

#[test]
fn a_single_group_swaps_the_pressed_toggle() {
    let mut rt = runtime(Direction::Ltr, 0.0);
    rt.update(|s, _| s.formats = Model::single(Some("bold".into())));
    rt.frame(0.0);
    click(&mut rt, "strike");
    let on = |rt: &Runtime<App>, key: &str| state(rt, key).1 == Some(Toggled::True);
    assert!(on(&rt, "strike") && !on(&rt, "bold"));
    click(&mut rt, "italic");
    assert!(on(&rt, "strike"));
}

#[test]
fn segments_share_the_width_and_the_pill_glides() {
    let mut rt = runtime(Direction::Ltr, 1.0);
    let keys = ["day", "week", "quarter", "month"];
    let widths = keys.map(|key| rect(&rt, key)[2]);
    for width in widths {
        assert!((width - widths[0]).abs() < 0.6, "{widths:?}");
    }
    let pill = |rt: &Runtime<App>, key: &str| rect(rt, &format!("range-pill-{key}"));
    let start = pill(&rt, "week");
    assert!((start[0] - rect(&rt, "week")[0]).abs() < 0.6);
    click(&mut rt, "month");
    assert_eq!(rt.state.range, "month");
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let moving = pill(&rt, "month")[0];
    let end = rect(&rt, "month")[0];
    assert!(start[0] < moving && moving < end, "{moving} of {end}");
    rt.settle_all();
    rt.frame(0.0);
    assert!((pill(&rt, "month")[0] - end).abs() < 0.6);

    let mut rt = runtime(Direction::Ltr, 0.0);
    click(&mut rt, "day");
    rt.frame(0.001);
    assert!((pill(&rt, "day")[0] - rect(&rt, "day")[0]).abs() < 0.6);
    for _ in 0..12 {
        rt.frame(1.0 / 60.0);
    }
    rt.frame(0.1);
    assert!(!rt.animating(), "only the label's color fades");
}

#[test]
fn arrows_choose_the_next_segment_and_skip_a_disabled_one() {
    for (dir, forward, back) in [
        (Direction::Ltr, Key::Right, Key::Left),
        (Direction::Rtl, Key::Left, Key::Right),
    ] {
        let mut rt = runtime(dir, 0.0);
        assert!(rt.find_by_role("radiogroup", "Range").is_ok());
        rt.update(|_, tx| tx.focus("week", true));
        rt.frame(0.0);
        press(&mut rt, forward);
        assert_eq!((focused(&rt), rt.state.range.as_str()), ("month", "month"));
        press(&mut rt, back);
        assert_eq!((focused(&rt), rt.state.range.as_str()), ("week", "week"));
        for (key, expected) in [
            (Key::End, "month"),
            (Key::Down, "day"),
            (Key::Up, "month"),
            (Key::Home, "day"),
            (Key::Down, "week"),
        ] {
            press(&mut rt, key);
            assert_eq!(
                (focused(&rt), rt.state.range.as_str()),
                (expected, expected)
            );
        }
        let on = Some(Toggled::True);
        assert_eq!(state(&rt, "week"), ("RadioButton".into(), on, false));
        assert_eq!(state(&rt, "day").1, Some(Toggled::False));
        assert!(state(&rt, "quarter").2);
        click(&mut rt, "quarter");
        assert_eq!(rt.state.range, "week");
    }
}

#[test]
fn disabled_toggles_and_segments_take_no_input() {
    let mut rt = runtime(Direction::Ltr, 0.0);
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    for key in ["mute", "bold", "day"] {
        click(&mut rt, key);
        assert!(state(&rt, key).2, "{key}");
    }
    assert_eq!((rt.state.sent, rt.state.muted), (0, false));
}
