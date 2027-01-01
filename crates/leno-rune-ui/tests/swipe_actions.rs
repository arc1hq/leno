//! A list whose rows slide aside to show buttons.

use leno_rune_ui::{
    SwipeActions,
    swipe_actions::{Action, Item, Model, Side, Tone, button_key, more_key, row_key},
    theme,
};
use rune::{Cx, El, ElementInfo, Env, GesturePhase, Key, Runtime, TouchPhase, Tx, WheelEvent, col};

struct Inbox {
    model: Model,
    items: Vec<Item>,
    rtl: bool,
    refuse: bool,
    full: bool,
    motion: f32,
    ran: Vec<String>,
    pressed: Vec<String>,
}

fn message(key: &str) -> Item {
    Item::new(key, format!("Message {key}"))
        .start([Action::new("read", "Read").tone(Tone::Accent)])
        .end([
            Action::new("archive", "Archive").tone(Tone::Success),
            Action::new("delete", "Delete").tone(Tone::Danger),
        ])
}

fn act(s: &mut Inbox, row: &str, action: &str, _: &mut Tx) -> bool {
    if s.refuse {
        return false;
    }
    s.ran.push(format!("{row}:{action}"));
    s.items.retain(|item| action == "read" || item.key != row);
    true
}

fn view(s: &Inbox, _: &mut Cx<Inbox>) -> El {
    let list = SwipeActions::new(theme(false).with_motion_scale(s.motion), "inbox", "Inbox")
        .rtl(s.rtl)
        .full_swipe(s.full)
        .on_press(|s: &mut Inbox, key, _| s.pressed.push(key.to_owned()))
        .build(&s.items, &s.model, |s: &mut Inbox| &mut s.model, act);
    col().size(500.0, 400.0).child(col().w(400.0).child(list))
}

struct Test {
    rt: Runtime<Inbox>,
}

impl Test {
    fn new() -> Self {
        let app = Inbox {
            model: Model::new(),
            items: ["a", "b", "c"].map(message).to_vec(),
            rtl: false,
            refuse: false,
            full: true,
            motion: 0.0,
            ran: Vec::new(),
            pressed: Vec::new(),
        };
        let mut rt = Runtime::new(app, view, (500.0, 400.0), Env::default());
        rt.poll = Some(|s, _, tx| s.model.poll(tx));
        let mut test = Self { rt };
        test.wait(0.0);
        test
    }

    fn wait(&mut self, seconds: f64) {
        self.rt.frame(seconds);
        for _ in 0..3 {
            self.rt.frame(0.0);
        }
    }

    fn set(&mut self, change: impl FnOnce(&mut Inbox)) {
        self.rt.update(|s, _| change(s));
        self.wait(0.0);
    }

    fn row(&self, key: &str) -> (f32, f32) {
        self.rt.find(&row_key("inbox", key)).unwrap_or_default()
    }

    fn shown(&self) -> Option<(&str, Side)> {
        self.rt.state.model.open()
    }

    fn button(&self, row: &str, side: Side, action: &str) -> Option<ElementInfo> {
        let key = button_key("inbox", row, side, action);
        let all = self.rt.elements();
        all.into_iter()
            .find(|el| el.key.as_ref() == Some(&key) && !el.inert)
    }

    /// Press a row, move it and rest.
    fn hold(&mut self, row: &str, by: f32) -> (f32, f32) {
        let (x, y) = self.row(row);
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        for part in [0.5, 1.0] {
            self.wait(0.2);
            self.rt.pointer_move(x + by * part, y);
        }
        self.wait(0.3);
        (x + by, y)
    }

    fn drag(&mut self, row: &str, by: f32) {
        let (x, y) = self.hold(row, by);
        self.rt.pointer_up(x, y);
        self.wait(0.0);
    }

    fn click(&mut self, x: f32, y: f32) {
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.wait(0.0);
    }

    fn click_row(&mut self, row: &str) {
        let (x, y) = self.row(row);
        self.click(x, y);
    }

    fn click_key(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_default();
        self.click(x, y);
    }

    fn scroll(&mut self, row: &str, by: [f32; 2], phase: GesturePhase, momentum: bool) {
        let (x, y) = self.row(row);
        let event = WheelEvent::new(by[0], by[1]).at(x, y).phase(phase);
        self.rt.wheel_event(event.precise(true).momentum(momentum));
        self.wait(0.0);
    }

    fn keys(&mut self, keys: impl IntoIterator<Item = Key>) {
        for key in keys {
            self.rt.key(key.into());
            self.wait(0.0);
        }
    }

    fn focused(&self) -> Option<String> {
        let all = self.rt.elements();
        all.into_iter().find(|el| el.focused).and_then(|el| el.key)
    }

    fn said(&mut self) -> Vec<String> {
        let said = self.rt.take_announcements();
        said.into_iter().map(|said| said.0).collect()
    }
}

#[test]
fn a_drag_shows_the_buttons_of_one_row() {
    let mut test = Test::new();
    let (x, y) = test.hold("a", -100.0);
    assert!(test.button("a", Side::End, "archive").is_none(), "not yet");
    test.rt.pointer_up(x, y);
    test.wait(0.0);
    assert_eq!(test.shown(), Some(("a", Side::End)));
    let edge = test.button("a", Side::End, "archive").unwrap();
    assert_eq!((edge.rect[0], edge.rect[2]), (320.0, 80.0));
    assert_eq!(
        (edge.role, edge.label.as_deref()),
        ("button", Some("Archive"))
    );
    let inner = test.button("a", Side::End, "delete").unwrap();
    assert_eq!(inner.rect[0], 240.0);
    assert_eq!(test.said(), ["Archive, Delete"]);
    test.drag("b", 60.0);
    assert_eq!(test.shown(), Some(("b", Side::Start)));
    assert!(test.button("a", Side::End, "archive").is_none());
    test.drag("c", 30.0);
    assert_eq!(test.shown(), None, "too short");
    let s = &test.rt.state;
    assert_eq!((s.ran.len(), s.pressed.len()), (0, 0));
}

#[test]
fn a_press_runs_an_action_and_one_elsewhere_hides_them() {
    let mut test = Test::new();
    test.drag("a", -100.0);
    test.click_row("b");
    assert_eq!(test.shown(), None);
    assert_eq!(test.rt.state.pressed.len(), 0);
    test.click_row("b");
    assert_eq!(test.rt.state.pressed, ["b"]);
    test.drag("a", -100.0);
    test.click(450.0, 350.0);
    assert_eq!(test.shown(), None);
    test.drag("a", -100.0);
    test.set(|s| s.refuse = true);
    let delete = button_key("inbox", "a", Side::End, "delete");
    test.click_key(&delete);
    assert!(test.shown().is_some(), "refused");
    test.set(|s| s.refuse = false);
    test.click_key(&delete);
    assert_eq!(test.shown(), None);
    let s = &test.rt.state;
    assert_eq!(s.ran, ["a:delete"]);
    assert_eq!(s.pressed, ["b"]);
}

#[test]
fn a_full_swipe_runs_the_first_action() {
    let mut test = Test::new();
    test.drag("a", -300.0);
    assert_eq!(test.rt.state.ran, ["a:archive"]);
    assert_eq!(test.said(), ["Archive, Message a"]);
    test.drag("b", 180.0);
    assert_eq!(test.rt.state.ran.len(), 1, "the row is not past the middle");
    test.keys([Key::Escape]);
    test.click(450.0, 350.0);
    let (x, y) = test.row("b");
    test.rt.pointer_down(x - 150.0, y);
    test.rt.pointer_move(x, y);
    test.wait(0.2);
    test.rt.pointer_move(x + 150.0, y);
    test.wait(0.3);
    test.rt.pointer_up(x + 150.0, y);
    test.wait(0.0);
    assert_eq!(test.rt.state.ran, ["a:archive", "b:read"]);
    assert_eq!(test.shown(), None);
    test.set(|s| s.refuse = true);
    test.drag("b", -300.0);
    assert_eq!(test.shown(), Some(("b", Side::End)));
    test.set(|s| (s.refuse, s.full) = (false, false));
    test.drag("c", -300.0);
    assert_eq!(test.shown(), Some(("c", Side::End)));
    assert_eq!(test.rt.state.ran.len(), 2);
}

#[test]
fn a_finger_swipes_sideways_only() {
    let mut test = Test::new();
    let (x, y) = test.row("a");
    let swipe = |test: &mut Test, by: [f32; 2], start: f64| {
        test.rt.touch(1, TouchPhase::Started, x, y, start);
        for step in [0.25_f32, 0.5, 0.75, 1.0] {
            let time = start + f64::from(step);
            let at = [x + by[0] * step, y + by[1] * step];
            test.rt.touch(1, TouchPhase::Moved, at[0], at[1], time);
            test.wait(0.25);
        }
        test.rt
            .touch(1, TouchPhase::Ended, x + by[0], y + by[1], start + 1.2);
        test.wait(0.2);
    };
    swipe(&mut test, [-10.0, 80.0], 0.0);
    assert_eq!(test.shown(), None);
    swipe(&mut test, [-120.0, 5.0], 2.0);
    assert_eq!(test.shown(), Some(("a", Side::End)));
    assert_eq!(test.rt.state.pressed.len(), 0);
}

#[test]
fn escape_puts_a_dragged_row_back() {
    let mut test = Test::new();
    let (x, y) = test.hold("a", -300.0);
    test.keys([Key::Escape]);
    test.rt.pointer_move(x - 5.0, y);
    test.rt.pointer_up(x, y);
    test.wait(0.0);
    assert_eq!(test.shown(), None);
    let s = &test.rt.state;
    assert_eq!((s.ran.len(), s.pressed.len()), (0, 0));
}

#[test]
fn a_trackpad_swipes_and_coasts_without_another() {
    let mut test = Test::new();
    test.scroll("a", [-20.0, 0.0], GesturePhase::Began, false);
    test.wait(0.1);
    test.scroll("a", [-100.0, 0.0], GesturePhase::Moved, false);
    test.wait(0.5);
    assert_eq!(test.shown(), None, "the fingers still hold it");
    test.scroll("a", [0.0, 0.0], GesturePhase::Ended, false);
    assert_eq!(test.shown(), Some(("a", Side::End)));
    for _ in 0..5 {
        test.scroll("a", [-60.0, 0.0], GesturePhase::Moved, true);
    }
    test.wait(0.3);
    assert_eq!(test.shown(), Some(("a", Side::End)));
    assert_eq!(test.rt.state.ran.len(), 0);
    test.scroll("b", [0.0, -30.0], GesturePhase::Began, false);
    test.scroll("b", [-100.0, -30.0], GesturePhase::Moved, false);
    test.scroll("b", [0.0, 0.0], GesturePhase::Ended, false);
    assert_eq!(test.shown(), None, "a scroll up or down hides them");
}

#[test]
fn a_scroll_without_phases_ends_after_a_pause_and_runs_nothing() {
    let mut test = Test::new();
    for _ in 0..5 {
        test.scroll("a", [20.0, 0.0], GesturePhase::Moved, false);
        test.wait(0.03);
    }
    assert_eq!(test.shown(), None);
    test.wait(0.2);
    assert_eq!(test.shown(), Some(("a", Side::Start)));
    for _ in 0..5 {
        test.scroll("b", [-70.0, 0.0], GesturePhase::Moved, false);
        test.wait(0.03);
    }
    test.wait(0.2);
    assert_eq!(test.shown(), Some(("b", Side::End)));
    assert_eq!(test.rt.state.ran.len(), 0);
}

#[test]
fn the_keyboard_reaches_every_action() {
    let mut test = Test::new();
    test.keys([Key::Tab, Key::Down, Key::Left]);
    assert_eq!(test.shown(), Some(("b", Side::End)));
    let button = |action| Some(button_key("inbox", "b", Side::End, action));
    // Delete is beside the row, and Archive at the edge.
    assert_eq!(test.focused(), button("delete"));
    test.keys([Key::Right]);
    assert_eq!(test.focused(), button("archive"));
    test.keys([Key::Left]);
    assert_eq!(test.focused(), button("delete"));
    test.keys([Key::Escape]);
    assert_eq!(test.shown(), None);
    assert_eq!(test.focused(), Some(row_key("inbox", "b")));
    test.keys([Key::Enter]);
    assert_eq!(test.rt.state.pressed, ["b"]);
    test.keys([Key::Left, Key::Enter]);
    assert_eq!(test.rt.state.ran, ["b:delete"]);
    assert_eq!(test.focused(), Some(row_key("inbox", "c")), "its neighbor");
    test.keys([Key::Right]);
    assert_eq!(test.shown(), Some(("c", Side::Start)));
    test.keys([Key::Up]);
    assert_eq!(test.shown(), None);
    assert_eq!(test.focused(), Some(row_key("inbox", "a")));
}

#[test]
fn a_swipe_does_not_swallow_a_later_key() {
    let mut test = Test::new();
    test.keys([Key::Tab]);
    test.drag("a", -100.0);
    test.drag("b", -100.0);
    test.keys([Key::Escape]);
    test.drag("c", -20.0);
    test.rt
        .update(|_, tx| tx.focus(row_key("inbox", "b"), true));
    test.wait(0.0);
    test.keys([Key::Enter]);
    assert_eq!(test.rt.state.pressed, ["b"]);
}

#[test]
fn the_list_has_no_accessibility_problems() {
    let mut test = Test::new();
    assert_eq!(test.rt.a11y_audit(), []);
    test.drag("a", -100.0);
    assert_eq!(test.rt.a11y_audit(), []);
}

#[test]
fn a_button_in_the_row_shows_each_side() {
    let mut test = Test::new();
    let more = more_key("inbox", "a");
    let named = |test: &Test| {
        let all = test.rt.elements();
        let more = all.into_iter().find(|el| el.key.as_ref() == Some(&more));
        more.and_then(|el| el.label)
    };
    assert_eq!(named(&test).as_deref(), Some("Show actions, Message a"));
    for side in [Some(Side::End), Some(Side::Start), None] {
        test.click_key(&more);
        assert_eq!(test.shown().map(|(_, side)| side), side);
    }
    assert_eq!(test.rt.state.pressed.len(), 0);
}

#[test]
fn the_button_in_the_row_focuses_the_row_on_the_way_down() {
    let mut test = Test::new();
    let (x, y) = test.rt.find(&more_key("inbox", "b")).unwrap_or_default();
    test.rt.pointer_move(x, y);
    test.rt.pointer_down(x, y);
    test.wait(0.0);
    assert_eq!(test.focused(), Some(row_key("inbox", "b")));
    assert_eq!(test.shown(), None);
    test.rt.pointer_up(x, y);
    test.wait(0.0);
    assert_eq!(test.shown(), Some(("b", Side::End)));
    assert_eq!(test.focused(), Some(row_key("inbox", "b")));
    test.keys([Key::Right]);
    assert_eq!(
        test.focused(),
        Some(button_key("inbox", "b", Side::End, "delete"))
    );
    assert_eq!(test.rt.state.pressed.len(), 0);
}

#[test]
fn right_to_left_swaps_the_sides() {
    let mut test = Test::new();
    test.set(|s| s.rtl = true);
    test.drag("a", 100.0);
    assert_eq!(test.shown(), Some(("a", Side::End)));
    let edge = test.button("a", Side::End, "archive").unwrap();
    assert_eq!(edge.rect[0], 0.0);
    test.click(450.0, 350.0);
    test.keys([Key::Tab, Key::Right]);
    assert_eq!(test.shown(), Some(("a", Side::End)));
}

#[test]
fn disabled_and_removed_rows_let_go() {
    let mut test = Test::new();
    test.set(|s| s.items[1] = message("b").disabled(true));
    test.drag("b", -150.0);
    assert_eq!(test.shown(), None);
    assert!(test.rt.find(&more_key("inbox", "b")).is_none());
    let (x, y) = test.hold("a", -300.0);
    test.set(|s| s.items[0] = message("a").disabled(true));
    test.rt.pointer_up(x, y);
    test.wait(0.0);
    assert_eq!(test.rt.state.ran.len(), 0);
    let (x, y) = test.hold("c", -300.0);
    test.set(|s| s.items.truncate(2));
    test.rt.pointer_up(x, y);
    test.wait(0.0);
    assert_eq!(test.rt.state.ran.len(), 0);
    assert_eq!(test.shown(), None);
}

#[test]
fn focus_stays_in_the_list_when_its_button_or_rows_go() {
    let mut test = Test::new();
    test.keys([Key::Tab]);
    let row = test.focused();
    assert_eq!(row, Some(row_key("inbox", "a")));
    test.keys([Key::Left]);
    assert_ne!(test.focused(), row);
    test.set(|s| s.items[0] = Item::new("a", "Message a"));
    assert_eq!((test.focused(), test.shown()), (row, None));
    test.keys([Key::End, Key::Left]);
    assert_eq!(test.shown(), Some(("c", Side::End)));
    test.set(|s| s.items.truncate(1));
    assert_eq!(test.focused(), Some(row_key("inbox", "a")));
    test.set(|s| s.items.clear());
    assert_eq!(test.focused(), None);
    test.set(|s| s.items = vec![message("d")]);
    assert_eq!(test.focused(), None, "focus is not pulled back");
}

#[test]
fn a_released_row_settles_over_time() {
    let mut test = Test::new();
    test.set(|s| s.motion = 1.0);
    let more = more_key("inbox", "a");
    let left = |test: &Test| test.rt.presented(&more).unwrap().0[0];
    let rest = left(&test);
    test.drag("a", -100.0);
    let start = left(&test);
    test.wait(0.05);
    let midway = left(&test);
    assert!(midway < start && midway > rest - 160.0, "{midway} {start}");
    for _ in 0..80 {
        test.wait(0.016);
    }
    assert!((left(&test) - rest + 160.0).abs() < 1.0);
}
