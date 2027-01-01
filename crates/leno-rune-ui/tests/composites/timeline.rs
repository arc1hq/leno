use crate::support::{chord, click, focused, node, press, rect};
use leno_rune_ui::{ButtonKind, Controls, Timeline, theme, timeline::Event};
use rune::{Cx, Direction, El, Env, Key, Mods, Runtime, col, rune_a11y::Role};

#[derive(Default)]
struct App {
    gone: &'static str,
    rtl: bool,
    opened: usize,
}

const EVENTS: [(&str, &str, &str, &str); 4] = [
    ("made", "Order placed", "09:12", "Monday"),
    ("sent", "Sent", "15:40", "Monday"),
    ("sorted", "Sorted", "06:05", "Tuesday"),
    ("home", "Delivered", "Expected at 18:00", "Tuesday"),
];

fn view(s: &App, _: &mut Cx<App>) -> El {
    let style = theme(false).with_motion_scale(0.0);
    let events = EVENTS.into_iter().filter(|(key, ..)| *key != s.gone);
    let events = events.map(|(key, title, time, day)| {
        let event = Event::new(key, title).time(time).heading(day);
        if key == "sent" {
            let open = |s: &mut App, _: &mut _| s.opened += 1;
            event.content(Controls::new(style).button("track", "Track", ButtonKind::Outline, open))
        } else {
            event
        }
    });
    col()
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .w_full()
        .padding(20.0)
        .child(
            Timeline::new(style, "history", "History", events)
                .pending(true)
                .build(),
        )
}

fn runtime(rtl: bool) -> Runtime<App> {
    let app = App {
        rtl,
        ..App::default()
    };
    let mut rt = Runtime::new(app, view, (500.0, 500.0), Env::default());
    rt.frame(0.0);
    rt
}

fn after(rt: &mut Runtime<App>, key: Key) -> String {
    press(rt, key);
    focused(rt).to_owned()
}

#[test]
fn arrows_move_between_events_in_one_tab_stop() {
    let mut rt = runtime(false);
    assert_eq!(after(&mut rt, Key::Tab), "made");
    assert_eq!(after(&mut rt, Key::Up), "made", "the ends stop");
    assert_eq!(after(&mut rt, Key::Down), "sent");
    assert_eq!(after(&mut rt, Key::Tab), "track", "its own stop");
    assert_eq!(after(&mut rt, Key::Down), "track", "with its own keys");
    let back = Mods {
        shift: true,
        ..Mods::default()
    };
    chord(&mut rt, Key::Tab, back);
    assert_eq!(focused(&rt), "made", "a group does not remember its place");
    press(&mut rt, Key::Down);
    assert_eq!(after(&mut rt, Key::Down), "sorted", "past the heading");
    assert_eq!(after(&mut rt, Key::End), "home");
    assert_eq!(after(&mut rt, Key::Home), "made");
}

#[test]
fn focus_stays_near_an_event_that_goes() {
    let mut rt = runtime(false);
    for key in [Key::Tab, Key::Down, Key::Down] {
        press(&mut rt, key);
    }
    assert_eq!(focused(&rt), "sorted");
    rt.update(|s, _| s.gone = "sorted");
    rt.frame(0.0);
    let held = focused(&rt);
    assert!(["sent", "home"].contains(&held), "{held}");
}

#[test]
fn controls_inside_an_event_work() {
    let mut rt = runtime(false);
    click(&mut rt, "track");
    assert_eq!(rt.state.opened, 1);
}

#[test]
fn events_and_headings_have_names_and_times() {
    let rt = runtime(false);
    let list = node(&rt, "history");
    assert_eq!((list.role(), list.label()), (Role::List, Some("History")));
    for (at, (key, title, time, _)) in EVENTS.into_iter().enumerate() {
        let event = node(&rt, key);
        assert_eq!(event.role(), Role::ListItem);
        assert_eq!(event.label(), Some(title));
        assert_eq!(event.description(), Some(time));
        assert_eq!(event.position_in_set(), Some(at));
    }
    let tree = rt.accessibility_tree();
    let nodes = tree.nodes.iter().map(|(_, node)| node);
    let headings: Vec<_> = nodes
        .filter(|node| node.role() == Role::Heading)
        .filter_map(|node| node.label())
        .collect();
    assert_eq!(headings, ["Monday", "Tuesday"]);
}

#[test]
fn events_stack_in_order_on_either_side() {
    let rt = runtime(false);
    let (made, sent) = (rect(&rt, "made"), rect(&rt, "sent"));
    assert!(made[1] + made[3] <= sent[1] + 0.1);
    let body = rect(&rt, "sent-body");
    assert!(body[0] > sent[0]);
    let rt = runtime(true);
    let (sent, body) = (rect(&rt, "sent"), rect(&rt, "sent-body"));
    assert!((body[0] - sent[0]).abs() < 0.1 && body[2] < sent[2]);
}

#[test]
fn a_time_that_wraps_sits_right_below_its_title() {
    let mut rt = runtime(false);
    rt.set_viewport((180.0, 500.0), 1.0);
    rt.frame(0.0);
    let m = theme(false).metrics.timeline;
    let lines = m.title.line_height + m.time.line_height;
    let height = rect(&rt, "home-body")[3];
    assert!((height - lines).abs() < 0.6, "{height} {lines}");
}
