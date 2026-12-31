use leno_rune_ui::{
    Accordion, Collapsible, Theme,
    accordion::{Input, Model},
    theme,
    theme::METRICS,
};
use rune::{Cx, El, Env, Key, Runtime, col, el, rune_a11y::Node};

const BODY: f32 = 60.0;

struct App {
    style: Theme,
    open: bool,
    disabled: bool,
    faq: Model,
    pressed: Vec<String>,
}

fn body(key: &str) -> El {
    el().key(format!("{key}-body"))
        .w_full()
        .h(BODY)
        .focusable(true)
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let details = Collapsible::new(s.style, "Details", s.open)
        .disabled(s.disabled)
        .build("details", body("details"), |s: &mut App, open, _| {
            s.open = open;
        });
    let faq = Accordion::new(s.style)
        .item("trial", "Trial", body("trial"))
        .item_enabled("seats", "Seats", body("seats"), !s.disabled)
        .item("export", "Export", body("export"))
        .level(2)
        .build("faq", &s.faq, |s: &mut App, key, _| {
            s.pressed.push(key.to_owned());
            s.faq.on(&key.to_owned(), Input::Toggle);
        });
    col().w(240.0).child(details.key("collapsible")).child(faq)
}

fn runtime(motion: f32) -> Runtime<App> {
    let app = App {
        style: theme(false).with_motion_scale(motion),
        open: false,
        disabled: false,
        faq: Model::single(),
        pressed: Vec::new(),
    };
    let mut rt = Runtime::new(app, view, (240.0, 480.0), Env::default());
    rt.frame(0.0);
    rt
}

fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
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

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
}

fn node(rt: &Runtime<App>, key: &str) -> Option<Node> {
    let tree = rt.accessibility_tree();
    tree.nodes
        .into_iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .map(|(_, node)| node)
}

fn height(rt: &Runtime<App>, key: &str) -> f32 {
    rect(rt, key)[3]
}

/// The height of one panel.
fn full() -> f32 {
    BODY + METRICS.disclosure.padding
}

#[test]
fn the_panel_grows_and_shrinks_and_leaves_when_covered() {
    let mut rt = runtime(1.0);
    let title = METRICS.disclosure.title.line_height + 2.0 * METRICS.disclosure.padding;
    let closed = height(&rt, "collapsible");
    assert!((closed - title).abs() < 0.6, "{closed}");
    assert!(rt.presented("details-body").is_none());

    click(&mut rt, "details");
    assert!(rt.state.open);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let part = height(&rt, "details-region");
    assert!(0.0 < part && part < full(), "{part}");
    let root = height(&rt, "collapsible");
    assert!((root - title - part).abs() < 1.0, "{root} {part}");
    assert!((height(&rt, "details-body") - BODY).abs() < 0.6);
    let shown = rt.presented("details-body").map(|(_, opacity)| opacity);
    assert_eq!(shown, Some(1.0), "uncovered, not faded in");
    settle(&mut rt);
    assert!((height(&rt, "details-region") - full()).abs() < 0.6);
    assert!(!rt.animating());

    click(&mut rt, "details");
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let part = height(&rt, "details-region");
    assert!(0.0 < part && part < full(), "{part}");
    let leaving = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("details-body") && e.exiting && e.opacity > 0.9);
    assert!(leaving.is_some(), "the content stays while it is covered");
    assert!(node(&rt, "details-body").is_none());
    assert_eq!(rt.presented_focus_key(), Some("details"));
    press(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("trial"));
    settle(&mut rt);
    assert!(height(&rt, "details-region") < 0.1);
    let left = rt
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some("details-body"));
    assert!(!left, "the content unmounts");
    assert!(!rt.animating());
}

#[test]
fn a_press_during_the_motion_turns_it_around() {
    let mut rt = runtime(1.0);
    click(&mut rt, "details");
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "details");
    assert!(!rt.state.open);
    for _ in 0..2 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "details");
    assert!(rt.state.open);
    settle(&mut rt);
    assert!((height(&rt, "details-region") - full()).abs() < 0.6);
    let bodies = rt
        .elements()
        .iter()
        .filter(|e| e.key.as_deref() == Some("details-body"))
        .count();
    assert_eq!(bodies, 1);
}

#[test]
fn without_motion_the_panel_is_there_at_once() {
    let mut rt = runtime(0.0);
    for (open, expected) in [(true, full()), (false, 0.0)] {
        click(&mut rt, "details");
        assert_eq!(rt.state.open, open);
        rt.frame(0.001);
        assert!((height(&rt, "details-region") - expected).abs() < 0.6);
        assert_eq!(rt.presented("details-body").is_some(), open);
        rt.frame(0.001);
        assert!(!rt.animating());
    }
}

#[test]
fn the_trigger_states_what_it_controls() {
    let mut rt = runtime(0.0);
    let trigger = node(&rt, "details").unwrap();
    assert_eq!(format!("{:?}", trigger.role()), "Button");
    assert_eq!(trigger.label(), Some("Details"));
    assert_eq!(trigger.is_expanded(), Some(false));
    assert_eq!(trigger.controls(), []);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    let tree = rt.accessibility_tree();
    let find = |key: &str| {
        let found = tree.nodes.iter().find(|(_, n)| n.author_id() == Some(key));
        found.unwrap()
    };
    let (_, trigger) = find("details");
    let (panel_id, panel) = find("details-panel");
    assert_eq!(trigger.is_expanded(), Some(true));
    assert_eq!(trigger.controls(), [*panel_id]);
    assert_eq!(panel.label(), Some("Details"));
    press(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("details-body"));
    rt.update(|_, tx| tx.focus("details", true));
    press(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.open);
}

#[test]
fn disabled_rows_keep_their_panels_and_take_no_input() {
    let mut rt = runtime(0.0);
    rt.update(|s, _| {
        s.open = true;
        s.faq.on(&"seats".into(), Input::Open);
        s.disabled = true;
    });
    rt.frame(0.0);
    rt.frame(0.001);
    click(&mut rt, "details");
    click(&mut rt, "seats");
    assert!(rt.state.open && rt.state.faq.is_open("seats"));
    assert!(node(&rt, "details").unwrap().is_disabled());
    let mut stops = Vec::new();
    for _ in 0..4 {
        press(&mut rt, Key::Tab);
        stops.push(rt.presented_focus_key().unwrap_or_default().to_owned());
    }
    assert_eq!(stops, ["details-body", "trial", "seats-body", "export"]);
}

#[test]
fn an_accordion_swaps_panels_under_headings() {
    let mut rt = runtime(1.0);
    click(&mut rt, "trial");
    settle(&mut rt);
    let tall = height(&rt, "faq");
    click(&mut rt, "export");
    assert_eq!(rt.state.pressed, ["trial", "export"]);
    for _ in 0..6 {
        rt.frame(1.0 / 60.0);
        let now = height(&rt, "faq");
        assert!(
            (now - tall).abs() < 2.0,
            "swapping keeps the height: {now} {tall}"
        );
    }
    settle(&mut rt);
    assert!(rt.presented("trial-body").is_none());
    assert!(rt.presented("export-body").is_some());

    let headings: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.role == "heading")
        .map(|e| (e.accessible_name.unwrap_or_default(), e.level))
        .collect();
    assert_eq!(
        headings,
        ["Trial", "Seats", "Export"].map(|name| (name.to_owned(), Some(2)))
    );
    let tree = rt.accessibility_tree();
    let lines = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.orientation().is_some())
        .count();
    assert_eq!(lines, 0, "headings already separate the items");
}

#[test]
fn a_multiple_accordion_keeps_other_items_open() {
    let mut rt = runtime(0.0);
    rt.update(|s, _| s.faq = Model::default());
    rt.frame(0.0);
    click(&mut rt, "trial");
    click(&mut rt, "export");
    rt.frame(0.001);
    assert!(rt.presented("trial-body").is_some() && rt.presented("export-body").is_some());
    let [seats, export] = ["seats", "export"].map(|key| rect(&rt, key));
    assert!((export[1] - seats[1] - seats[3] - METRICS.separator).abs() < 0.6);
}
