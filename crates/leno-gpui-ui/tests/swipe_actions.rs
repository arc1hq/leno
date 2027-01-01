#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Point, Render,
    ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use leno_gpui_ui::{
    SwipeActions,
    swipe_actions::{Action, Item, Model, Side, Tone},
    theme,
    theme::FOCUS,
};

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

fn message(key: &'static str) -> Item {
    Item::new(key, format!("Message {key}"))
        .start([Action::new("read", "Read").tone(Tone::Accent)])
        .end([
            Action::new("archive", "Archive").tone(Tone::Success),
            Action::new("delete", "Delete").tone(Tone::Danger),
        ])
}

impl Render for Inbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (acts, presses) = (cx.entity(), cx.entity());
        let list = SwipeActions::new(
            theme(false).with_motion_scale(self.motion),
            "inbox",
            "Inbox",
        )
        .rtl(self.rtl)
        .full_swipe(self.full)
        .on_press(move |key, _, cx| presses.update(cx, |v, _| v.pressed.push(key.to_owned())))
        .build(
            &self.items,
            &self.model.clone(),
            move |row, action, _, cx| {
                acts.update(cx, |v, cx| {
                    if v.refuse {
                        return false;
                    }
                    v.ran.push(format!("{row}:{action}"));
                    v.items.retain(|item| action == "read" || item.key != row);
                    cx.notify();
                    true
                })
            },
            window,
            cx,
        );
        div().size_full().child(div().w(px(400.)).child(list))
    }
}

fn press(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.run_until_parked();
    }
}

type View = Entity<Inbox>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Inbox {
        model: Model::new(cx),
        items: ["a", "b", "c"].map(message).to_vec(),
        rtl: false,
        refuse: false,
        full: true,
        motion: 0.,
        ran: Vec::new(),
        pressed: Vec::new(),
    });
    cx.simulate_resize(size(px(500.), px(400.)));
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Inbox)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(name)
}

fn shown(view: &View, cx: &VisualTestContext) -> Option<(String, Side)> {
    let open = view.read_with(cx, |v, _| v.model.open());
    open.map(|(key, side)| (key.to_string(), side))
}

fn pass(cx: &mut VisualTestContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
}

fn middle(cx: &mut VisualTestContext, name: &'static str) -> Point<Pixels> {
    bounds(cx, name).unwrap().center()
}

/// Drag with the mouse, and rest before letting go.
fn hold(cx: &mut VisualTestContext, row: &'static str, by: f32) -> Point<Pixels> {
    let from = middle(cx, row);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    let to = from + point(px(by), px(0.));
    for part in [0.5, 1.] {
        pass(cx, 200);
        let at = from + point(px(by * part), px(0.));
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    }
    pass(cx, 300);
    to
}

fn drag(cx: &mut VisualTestContext, row: &'static str, by: f32) {
    let to = hold(cx, row, by);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn scroll(cx: &mut VisualTestContext, row: &'static str, by: [f32; 2], phase: TouchPhase) {
    let position = middle(cx, row);
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(by[0]), px(by[1]))),
        touch_phase: phase,
        ..Default::default()
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let at = middle(cx, name);
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn tree(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| window.debug_a11y_tree_json().unwrap_or_default())
}

fn named(cx: &mut VisualTestContext, name: &str) -> bool {
    tree(cx).contains(&format!("\"{name}\""))
}

#[gpui::test]
fn a_drag_shows_the_buttons_of_one_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    hold(cx, "inbox:a", -100.);
    assert!(bounds(cx, "a:archive").is_none(), "not yet a button");
    assert!(!named(cx, "Archive"));
    let at = middle(cx, "inbox:a") - point(px(100.), px(0.));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::End)));
    let edge = bounds(cx, "a:archive").unwrap();
    assert_eq!((edge.left(), edge.right()), (px(320.), px(400.)));
    assert_eq!(bounds(cx, "a:delete").unwrap().left(), px(240.));
    assert!(named(cx, "Archive") && named(cx, "Archive, Delete"));
    drag(cx, "inbox:b", 60.);
    assert_eq!(shown(&view, cx), Some(("b".into(), Side::Start)));
    assert!(bounds(cx, "a:archive").is_none());
    drag(cx, "inbox:b", -10.);
    drag(cx, "inbox:c", 30.);
    assert_eq!(shown(&view, cx), None, "too short");
    view.read_with(cx, |v, _| {
        assert_eq!((v.ran.len(), v.pressed.len()), (0, 0));
    });
}

#[gpui::test]
fn a_press_runs_an_action_and_one_elsewhere_hides_them(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    drag(cx, "inbox:a", -100.);
    click(cx, "inbox:b");
    assert_eq!(shown(&view, cx), None);
    view.read_with(cx, |v, _| assert_eq!(v.pressed.len(), 0));
    click(cx, "inbox:b");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["b"]));
    drag(cx, "inbox:a", -100.);
    cx.simulate_click(point(px(450.), px(350.)), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), None);
    drag(cx, "inbox:a", -100.);
    set(&view, cx, |v| v.refuse = true);
    click(cx, "a:delete");
    assert!(shown(&view, cx).is_some(), "refused");
    set(&view, cx, |v| v.refuse = false);
    click(cx, "a:delete");
    assert_eq!(shown(&view, cx), None);
    view.read_with(cx, |v, _| {
        assert_eq!(v.ran, ["a:delete"]);
        assert_eq!(v.pressed, ["b"]);
    });
}

#[gpui::test]
fn a_full_swipe_runs_the_first_action(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    drag(cx, "inbox:a", -300.);
    view.read_with(cx, |v, _| assert_eq!(v.ran, ["a:archive"]));
    assert!(named(cx, "Archive, Message a"));
    drag(cx, "inbox:b", 300.);
    view.read_with(cx, |v, _| assert_eq!(v.ran, ["a:archive", "b:read"]));
    assert_eq!(shown(&view, cx), None);
    set(&view, cx, |v| v.refuse = true);
    drag(cx, "inbox:b", -300.);
    assert_eq!(shown(&view, cx), Some(("b".into(), Side::End)));
    set(&view, cx, |v| (v.refuse, v.full) = (false, false));
    drag(cx, "inbox:c", -300.);
    assert_eq!(shown(&view, cx), Some(("c".into(), Side::End)));
    view.read_with(cx, |v, _| assert_eq!(v.ran.len(), 2));
}

#[gpui::test]
fn escape_puts_a_dragged_row_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let at = hold(cx, "inbox:a", -300.);
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), None);
    view.read_with(cx, |v, _| {
        assert_eq!((v.ran.len(), v.pressed.len()), (0, 0));
    });
}

#[gpui::test]
fn a_trackpad_swipes_and_coasts_without_another(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    scroll(cx, "inbox:a", [-20., 0.], TouchPhase::Started);
    pass(cx, 100);
    scroll(cx, "inbox:a", [-100., 0.], TouchPhase::Moved);
    pass(cx, 500);
    assert_eq!(shown(&view, cx), None, "the fingers still hold it");
    scroll(cx, "inbox:a", [0., 0.], TouchPhase::Ended);
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::End)));
    for _ in 0..5 {
        scroll(cx, "inbox:a", [-60., 0.], TouchPhase::Moved);
        pass(cx, 10);
    }
    pass(cx, 300);
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::End)));
    view.read_with(cx, |v, _| assert_eq!(v.ran.len(), 0));
    scroll(cx, "inbox:b", [0., -30.], TouchPhase::Started);
    scroll(cx, "inbox:b", [-100., -30.], TouchPhase::Moved);
    scroll(cx, "inbox:b", [0., 0.], TouchPhase::Ended);
    assert_eq!(shown(&view, cx), None, "a scroll up or down hides them");
    scroll(cx, "inbox:b", [-100., 0.], TouchPhase::Started);
    scroll(cx, "inbox:b", [0., 0.], TouchPhase::Cancelled);
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn a_scroll_without_phases_ends_after_a_pause(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    for _ in 0..5 {
        scroll(cx, "inbox:a", [20., 0.], TouchPhase::Moved);
        pass(cx, 30);
    }
    assert_eq!(shown(&view, cx), None);
    pass(cx, 200);
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::Start)));
    for _ in 0..5 {
        scroll(cx, "inbox:b", [-70., 0.], TouchPhase::Moved);
        pass(cx, 30);
    }
    pass(cx, 200);
    assert_eq!(shown(&view, cx), Some(("b".into(), Side::End)));
    view.read_with(cx, |v, _| {
        assert_eq!(v.ran.len(), 0, "a pause is no release");
    });
}

#[gpui::test]
fn the_keyboard_reaches_every_action(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    press(cx, "down left");
    assert_eq!(shown(&view, cx), Some(("b".into(), Side::End)));
    // Delete is beside the row, and Archive at the edge.
    press(cx, "right");
    press(cx, "left");
    assert!(shown(&view, cx).is_some());
    press(cx, "escape");
    assert_eq!(shown(&view, cx), None);
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["b"]));
    press(cx, "left");
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.ran, ["b:delete"]));
    // Focus moved to the row that took its place.
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["b", "c"]));
    press(cx, "right");
    assert_eq!(shown(&view, cx), Some(("c".into(), Side::Start)));
    press(cx, "up");
    assert_eq!(shown(&view, cx), None);
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["b", "c", "a"]));
}

#[gpui::test]
fn a_swipe_does_not_swallow_a_later_key(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    drag(cx, "inbox:a", -100.);
    drag(cx, "inbox:b", -20.);
    press(cx, "home");
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["a"]));
}

#[gpui::test]
fn a_button_in_the_row_shows_each_side(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let more = |cx: &mut VisualTestContext| {
        let tree = tree(cx);
        let (_, after) = tree.split_once("\"Show actions, Message a\"")?;
        let (_, open) = after.split_once("\"expanded\": ")?;
        Some(open.starts_with("true"))
    };
    assert_eq!(more(cx), Some(false));
    for side in [Some(Side::End), Some(Side::Start), None] {
        click(cx, "a:more");
        assert_eq!(shown(&view, cx).map(|(_, side)| side), side);
        assert_eq!(more(cx), Some(side.is_some()));
    }
    view.read_with(cx, |v, _| assert_eq!(v.pressed.len(), 0));
}

#[gpui::test]
fn right_to_left_swaps_the_sides(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.rtl = true);
    drag(cx, "inbox:a", 100.);
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::End)));
    assert_eq!(bounds(cx, "a:archive").unwrap().left(), px(0.));
    press(cx, "escape right");
    assert_eq!(shown(&view, cx), Some(("a".into(), Side::End)));
}

#[gpui::test]
fn disabled_and_removed_rows_let_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.items[1] = message("b").disabled(true));
    drag(cx, "inbox:b", -300.);
    assert_eq!(shown(&view, cx), None);
    assert!(bounds(cx, "b:more").is_none());
    let at = hold(cx, "inbox:a", -300.);
    set(&view, cx, |v| v.items[0] = message("a").disabled(true));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert_eq!(v.ran.len(), 0));
    let at = hold(cx, "inbox:c", -300.);
    set(&view, cx, |v| v.items.truncate(2));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert_eq!(v.ran.len(), 0));
    assert_eq!(shown(&view, cx), None);
}

#[gpui::test]
fn a_released_row_settles_over_time(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    drag(cx, "inbox:a", -100.);
    assert!(shown(&view, cx).is_some());
    let more = |cx: &mut VisualTestContext| bounds(cx, "a:more").unwrap().left();
    let start = more(cx);
    for _ in 0..5 {
        pass(cx, 16);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    let midway = more(cx);
    assert!(midway < start, "{midway} {start}");
    for _ in 0..80 {
        pass(cx, 16);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    let rest = bounds(cx, "b:more").unwrap().left() - px(160.);
    assert!((more(cx) - rest).abs() < px(1.));
}

#[gpui::test]
fn focus_stays_in_the_list_when_its_button_or_rows_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    cx.update(Window::focus_next);
    let row = focused(cx);
    cx.update(Window::focus_next);
    assert_eq!(focused(cx), row, "one Tab stop");
    press(cx, "left");
    assert_ne!(focused(cx), row);
    set(&view, cx, |v| v.items[0] = Item::new("a", "Message a"));
    assert_eq!((focused(cx), shown(&view, cx)), (row, None));
    press(cx, "end left");
    assert_eq!(shown(&view, cx), Some(("c".into(), Side::End)));
    set(&view, cx, |v| v.items.truncate(1));
    press(cx, "enter");
    view.read_with(cx, |v, _| assert_eq!(v.pressed, ["a"]));
    set(&view, cx, |v| v.items.clear());
    assert_eq!(focused(cx), None);
}

#[gpui::test]
fn the_ring_of_a_focused_button_shows_on_its_fill(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    cx.update(Window::focus_next);
    let t = theme(false);
    // A square border is drawn through a thin mask for each side.
    let ringed = |cx: &mut VisualTestContext, color: gpui::Hsla| {
        let (quads, scale) = cx.update(|window, _| (window.painted_quads(), window.scale_factor()));
        quads.iter().any(|quad| {
            let thin = quad.content_mask.bounds.size.height.0 <= FOCUS.width * scale;
            thin && quad.background == color.into()
        })
    };
    press(cx, "right");
    assert!(ringed(cx, t.on_accent) && !ringed(cx, t.focus));
    press(cx, "escape left");
    assert!(!ringed(cx, t.on_accent) && ringed(cx, t.focus));
}
