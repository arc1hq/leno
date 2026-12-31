use leno_rune_ui::{Progress, theme, theme::PROGRESS};
use rune::{Cx, El, Env, Runtime, col};

struct App {
    value: Option<f64>,
    range: (f64, f64),
    label: bool,
    bytes: bool,
    motion: f32,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let megabytes = |value: f64| format!("{value} MB");
    let mut bar = Progress::new(
        theme(false).with_motion_scale(s.motion),
        "Uploading",
        s.value,
    )
    .range(s.range.0, s.range.1)
    .label(s.label);
    if s.bytes {
        bar = bar.format(&megabytes);
    }
    col()
        .w_full()
        .h_full()
        .child(col().w(200.0).child(bar.build().key("upload")))
}

fn runtime(value: Option<f64>, motion: f32) -> Runtime<App> {
    let app = App {
        value,
        range: (0.0, 100.0),
        label: false,
        bytes: false,
        motion,
    };
    let mut rt = Runtime::new(app, view, (240.0, 80.0), Env::default());
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn opacity(rt: &Runtime<App>, key: &str) -> f32 {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().1
}

fn node(rt: &Runtime<App>) -> rune::rune_a11y::Node {
    let tree = rt.accessibility_tree();
    let found = tree
        .nodes
        .into_iter()
        .find(|(_, node)| node.author_id() == Some("upload"));
    assert!(found.is_some(), "the bar has no node");
    found.map_or_else(Default::default, |(_, node)| node)
}

#[test]
fn the_bar_fills_its_share_of_the_range() {
    let mut rt = runtime(Some(25.0), 1.0);
    let [_, _, width, height] = rect(&rt, "track");
    assert_eq!([width, height], [200.0, PROGRESS.track]);
    assert!((rect(&rt, "fill")[2] - 50.0).abs() < 0.6);
    for (value, range, expected) in [
        (0.0, (0.0, 100.0), 0.0),
        (400.0, (0.0, 100.0), 200.0),
        (3.0, (2.0, 4.0), 100.0),
    ] {
        rt.update(|s, _| {
            s.value = Some(value);
            s.range = range;
        });
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert!((rect(&rt, "fill")[2] - expected).abs() < 0.6, "{value}");
    }
}

#[test]
fn a_new_value_eases_in_and_a_zero_motion_scale_does_not() {
    for (motion, eased) in [(1.0, true), (0.0, false)] {
        let mut rt = runtime(Some(0.0), motion);
        rt.update(|s, tx| {
            s.value = Some(100.0);
            tx.animated();
        });
        rt.frame(0.0);
        rt.frame(0.05);
        let width = rect(&rt, "fill")[2];
        assert_eq!(width < 199.0, eased, "{motion}: {width}");
    }
}

#[test]
fn assistive_technology_reads_the_value_and_its_words() {
    let mut rt = runtime(Some(42.4), 1.0);
    let bar = node(&rt);
    assert_eq!(format!("{:?}", bar.role()), "ProgressIndicator");
    assert_eq!(bar.label(), Some("Uploading"));
    assert_eq!(bar.numeric_value(), Some(42.4));
    assert_eq!(bar.value(), Some("42%"));
    rt.update(|s, _| {
        s.bytes = true;
        s.value = Some(3.0);
        s.range = (0.0, 12.0);
    });
    rt.frame(0.0);
    let bar = node(&rt);
    assert_eq!(bar.value(), Some("3 MB"));
    assert_eq!(bar.max_numeric_value(), Some(12.0));

    rt.update(|s, _| s.value = None);
    rt.frame(0.0);
    let bar = node(&rt);
    assert_eq!((bar.numeric_value(), bar.value()), (None, None));
}

#[test]
fn the_label_row_is_optional_and_omits_an_unknown_value() {
    let texts = |rt: &Runtime<App>| -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    };
    let mut rt = runtime(Some(42.0), 1.0);
    assert_eq!(texts(&rt), Vec::<String>::new());
    rt.update(|s, _| s.label = true);
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(0.0);
    assert_eq!(texts(&rt), ["Uploading", "42%"]);
    let gap = rect(&rt, "track")[1] - rect(&rt, "header")[1] - rect(&rt, "header")[3];
    assert!((gap - PROGRESS.gap).abs() < 0.6, "{gap}");
    rt.update(|s, _| s.value = None);
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(0.0);
    assert_eq!(texts(&rt), ["Uploading"]);
}

#[test]
fn an_unknown_value_sweeps_and_pulses_under_reduced_motion() {
    let mut rt = runtime(None, 1.0);
    rt.frame(0.1);
    assert_eq!((opacity(&rt, "sweep"), opacity(&rt, "pulse")), (1.0, 0.0));
    rt.set_system_reduced_motion(true);
    rt.frame(0.1);
    rt.frame(0.1);
    assert_eq!((opacity(&rt, "sweep"), opacity(&rt, "pulse")), (0.0, 1.0));

    let mut rt = runtime(None, 0.0);
    rt.frame(0.1);
    assert!(rt.presented("sweep").is_none());
}
