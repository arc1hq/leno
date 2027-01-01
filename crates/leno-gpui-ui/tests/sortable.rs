#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Focusable, KeyDownEvent, Keystroke, LongPressEvent, Modifiers,
    MouseButton, Pixels, Point, Render, TestAppContext, TouchDragEvent, TouchPhase,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Sortable,
    sortable::{Handler, Item, Model, Orientation, sort_to},
    theme,
};

const NAMES: [&str; 5] = ["Ada", "Bea", "Cy", "Dot", "Eve"];

#[expect(
    clippy::struct_excessive_bools,
    reason = "One switch for each option under test"
)]
struct Tasks {
    model: Model,
    items: Vec<Item>,
    orientation: Orientation,
    group: Vec<String>,
    handle: bool,
    rtl: bool,
    disabled: bool,
    /// Refuse a drop with `accept`, or by leaving the items alone.
    accept: bool,
    apply: bool,
    height: f32,
    motion: f32,
    moves: Vec<String>,
    clicks: usize,
}

impl Render for Tasks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let clicked = view.clone();
        let accept = self.accept;
        let wide = self.orientation != Orientation::Vertical;
        let list = Sortable::new(
            theme(false).with_motion_scale(self.motion),
            "tasks",
            "Tasks",
        )
        .orientation(self.orientation)
        .group(self.group.clone())
        .handle(self.handle)
        .rtl(self.rtl)
        .disabled(self.disabled)
        .style_row(|row| {
            let row = row.h(px(40.));
            if wide { row.w(px(80.)) } else { row }
        })
        .build(
            &self.items,
            &self.model.clone(),
            |row, _, _| {
                let clicked = clicked.clone();
                div()
                    .id("name")
                    .size_full()
                    .child(row.item.label.clone())
                    .on_click(move |_, _, cx| clicked.update(cx, |this, _| this.clicks += 1))
            },
            Handler::new(move |change: &leno_gpui_ui::sortable::Change, _, cx| {
                view.update(cx, |this, _| {
                    this.moves
                        .push(format!("{} to {}", change.key, change.place.index));
                    if this.apply {
                        sort_to(&mut this.items, &change.value, |item| &item.key);
                    }
                });
            })
            .accept(move |_, _| accept),
            window,
            cx,
        );
        div()
            .size_full()
            .child(div().w(px(280.)).h(px(self.height)).child(list))
    }
}

impl Focusable for Tasks {
    fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.model.focus_handle(cx)
    }
}

type View = Entity<Tasks>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Tasks {
        model: Model::new(cx),
        items: NAMES
            .map(|name| Item::new(name.to_lowercase(), name))
            .into(),
        orientation: Orientation::Vertical,
        group: Vec::new(),
        handle: true,
        rtl: false,
        disabled: false,
        accept: true,
        apply: true,
        height: 400.,
        motion: 0.,
        moves: Vec::new(),
        clicks: 0,
    });
    cx.simulate_resize(size(px(500.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Tasks)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn row(cx: &mut VisualTestContext, key: &str) -> Bounds<Pixels> {
    cx.debug_bounds(String::leak(format!("tasks:{key}")))
        .unwrap()
}

fn grip(cx: &mut VisualTestContext, key: &str) -> Point<Pixels> {
    let row = row(cx, key);
    point(row.left() + px(16.), row.center().y)
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("f13");
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn order(view: &View, cx: &VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        let keys = v.items.iter().map(|item| item.key.as_str());
        keys.collect::<Vec<_>>().join(" ")
    })
}

fn shown(view: &View, cx: &VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.model.order().join(" "))
}

fn lit(view: &View, cx: &VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.model.highlight())
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
}

fn drag(cx: &mut VisualTestContext, to: Point<Pixels>) {
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn drop_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

/// What a screen reader gets, without spaces.
fn heard(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
        .split_whitespace()
        .collect()
}

fn hold(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_dragged_item_follows_the_pointer_and_the_others_make_room(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (ada, bea) = (row(cx, "ada"), row(cx, "bea"));
    let step = bea.top() - ada.top();
    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, at + point(px(60.), px(30.)));
    assert_eq!(row(cx, "ada").origin, ada.origin + point(px(0.), px(30.)));
    assert_eq!(row(cx, "bea").top(), ada.top(), "it made room");
    assert_eq!(order(&view, cx), "ada bea cy dot eve");
    drag(cx, at + point(px(0.), step * 2.));
    assert_eq!(shown(&view, cx), "bea cy ada dot eve");
    drop_at(cx, at + point(px(0.), step * 2.));
    assert_eq!(order(&view, cx), "bea cy ada dot eve");
    assert_eq!(row(cx, "ada").top(), ada.top() + step * 2.);
    assert_eq!(row(cx, "bea").top(), ada.top());
    view.read_with(cx, |v, _| {
        assert_eq!(v.moves, ["ada to 2"]);
        assert_eq!(v.clicks, 0);
    });
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));
}

#[gpui::test]
fn a_drag_stays_inside_the_list(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (ada, eve) = (row(cx, "ada"), row(cx, "eve"));
    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, point(px(450.), px(480.)));
    assert_eq!(row(cx, "ada"), eve);
    drag(cx, point(px(450.), px(-40.)));
    assert_eq!(row(cx, "ada"), ada);
    drop_at(cx, point(px(450.), px(-40.)));
    assert!(view.read_with(cx, |v, _| v.moves.is_empty()));
}

#[gpui::test]
fn keys_pick_up_move_and_drop_an_item(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));
    cx.simulate_keystrokes("down");
    assert_eq!(lit(&view, cx).as_deref(), Some("bea"));
    let (bea, cy) = (row(cx, "bea"), row(cx, "cy"));
    cx.simulate_keystrokes("space");
    hold(cx, "space");
    assert!(view.read_with(cx, |v, _| v.model.is_moving("bea")));
    cx.simulate_keystrokes("down");
    assert_eq!(row(cx, "bea"), cy);
    assert_eq!(row(cx, "cy"), bea);
    assert_eq!(order(&view, cx), "ada bea cy dot eve");
    cx.simulate_keystrokes("end");
    assert_eq!(shown(&view, cx), "ada cy dot eve bea");
    cx.simulate_keystrokes("home enter");
    assert_eq!(order(&view, cx), "bea ada cy dot eve");
    assert_eq!(lit(&view, cx).as_deref(), Some("bea"));
    cx.simulate_keystrokes("down");
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));
    assert_eq!(view.read_with(cx, |v, _| v.moves.clone()), ["bea to 0"]);
}

#[gpui::test]
fn escape_and_leaving_put_an_item_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    cx.simulate_keystrokes("space down down escape");
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    assert!(heard(cx).contains("MovedAdabacktoposition1of5."));
    cx.simulate_keystrokes("space down tab");
    assert!(!view.read_with(cx, |v, _| v.model.is_moving("ada")));
    focus(&view, cx);
    cx.simulate_keystrokes("space down");
    cx.update(Window::blur);
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");

    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, at + point(px(0.), px(120.)));
    assert_ne!(shown(&view, cx), "ada bea cy dot eve");
    cx.simulate_keystrokes("escape");
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    drag(cx, at + point(px(0.), px(130.)));
    drop_at(cx, at + point(px(0.), px(130.)));
    assert_eq!(order(&view, cx), "ada bea cy dot eve");
    assert!(view.read_with(cx, |v, _| v.moves.is_empty()));
}

#[gpui::test]
fn the_app_can_refuse_a_drop(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.accept = false);
    focus(&view, cx);
    cx.simulate_keystrokes("space down enter");
    assert!(view.read_with(cx, |v, _| v.moves.is_empty()));
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    assert!(heard(cx).contains("MovedAdabacktoposition1of5."));
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));

    // An app that only leaves its items alone.
    set(&view, cx, |v| (v.accept, v.apply) = (true, false));
    let (ada, at) = (row(cx, "ada"), grip(cx, "ada"));
    press(cx, at);
    drag(cx, at + point(px(0.), px(100.)));
    drop_at(cx, at + point(px(0.), px(100.)));
    assert_eq!(view.read_with(cx, |v, _| v.moves.len()), 1);
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    assert_eq!(row(cx, "ada"), ada);
}

#[gpui::test]
fn a_group_moves_together_and_keeps_its_order(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.group = vec!["dot".into(), "bea".into()]);
    focus(&view, cx);
    cx.simulate_keystrokes("down space");
    assert!(heard(cx).contains("Pickedup2items,position2of5."));
    cx.simulate_keystrokes("end enter");
    assert_eq!(order(&view, cx), "ada cy eve bea dot");
    // An item outside the group moves alone.
    cx.simulate_keystrokes("home space down enter");
    assert_eq!(order(&view, cx), "cy ada eve bea dot");
}

#[gpui::test]
fn a_disabled_item_stays_and_a_disabled_list_ignores_people(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.items[1].disabled = true);
    let at = grip(cx, "bea");
    press(cx, at);
    drag(cx, at + point(px(0.), px(100.)));
    drop_at(cx, at + point(px(0.), px(100.)));
    focus(&view, cx);
    cx.simulate_keystrokes("home down space down enter");
    assert_eq!(order(&view, cx), "ada bea cy dot eve");

    cx.simulate_keystrokes("home space down");
    set(&view, cx, |v| v.disabled = true);
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, at + point(px(0.), px(100.)));
    drop_at(cx, at + point(px(0.), px(100.)));
    assert!(view.read_with(cx, |v, _| v.moves.is_empty()));
    assert!(!cx.update(|window, cx| view.focus_handle(cx).is_focused(window)));
}

#[gpui::test]
fn an_item_can_go_away_while_it_moves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let at = grip(cx, "bea");
    press(cx, at);
    drag(cx, at + point(px(0.), px(60.)));
    set(&view, cx, |v| drop(v.items.remove(1)));
    drag(cx, at + point(px(0.), px(90.)));
    drop_at(cx, at + point(px(0.), px(90.)));
    assert_eq!(order(&view, cx), "ada cy dot eve");
    assert!(view.read_with(cx, |v, _| v.moves.is_empty()));
    assert_eq!(lit(&view, cx).as_deref(), Some("dot"), "the next one there");

    focus(&view, cx);
    cx.simulate_keystrokes("end space up");
    set(&view, cx, |v| drop(v.items.pop()));
    assert_eq!(shown(&view, cx), "ada cy dot");
    assert!(cx.update(|window, cx| view.focus_handle(cx).is_focused(window)));
    cx.simulate_keystrokes("home space down enter");
    assert_eq!(order(&view, cx), "cy ada dot");

    // Another item leaves, and the move goes on.
    cx.simulate_keystrokes("space down");
    set(&view, cx, |v| drop(v.items.remove(0)));
    cx.simulate_keystrokes("enter");
    assert_eq!(order(&view, cx), "dot ada");
}

#[gpui::test]
fn rows_and_grids_move_sideways(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.orientation = Orientation::Grid { columns: 3 };
    });
    let (ada, eve) = (row(cx, "ada"), row(cx, "eve"));
    assert!(eve.top() > ada.bottom());
    focus(&view, cx);
    cx.simulate_keystrokes("space down right");
    assert_eq!(row(cx, "ada"), eve);
    assert_eq!(shown(&view, cx), "bea cy dot eve ada");
    cx.simulate_keystrokes("escape");
    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, at + (eve.origin - ada.origin));
    assert_eq!(row(cx, "ada"), eve);
    drop_at(cx, at + (eve.origin - ada.origin));
    assert_eq!(order(&view, cx), "bea cy dot eve ada");

    set(&view, cx, |v| {
        v.orientation = Orientation::Horizontal;
        v.rtl = true;
        v.items.truncate(3);
    });
    let (bea, cy) = (row(cx, "bea"), row(cx, "cy"));
    assert!(cy.right() < bea.left(), "the first item is on the right");
    cx.simulate_keystrokes("home space left");
    assert_eq!(row(cx, "bea"), cy);
    cx.simulate_keystrokes("enter");
    assert_eq!(order(&view, cx), "cy bea dot");
}

#[gpui::test]
fn a_drag_near_an_edge_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.items = (0..30)
            .map(|i| Item::new(format!("t{i}"), format!("Task {i}")))
            .collect();
        v.height = 200.;
    });
    let at = grip(cx, "t0");
    press(cx, at);
    drag(cx, point(at.x, px(195.)));
    for _ in 0..40 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    let scrolled = view.read_with(cx, |v, _| v.model.area().handle().offset().y);
    assert!(scrolled < px(-60.), "{scrolled:?}");
    let t0 = row(cx, "t0");
    assert!(t0.bottom() > px(150.) && t0.bottom() < px(240.), "{t0:?}");
    drop_at(cx, point(at.x, px(195.)));
    assert!(view.read_with(cx, |v, _| v.items[0].key != "t0"));

    focus(&view, cx);
    cx.simulate_keystrokes("home space end");
    let t = lit(&view, cx).unwrap();
    assert!(row(cx, &t).bottom() <= px(201.), "the keyboard scrolls too");
}

#[gpui::test]
fn a_finger_drags_by_the_handle(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let at = grip(cx, "ada");
    let touch = |cx: &mut VisualTestContext, phase, to: Point<Pixels>| {
        cx.simulate_event(TouchDragEvent {
            start_position: at,
            position: to,
            phase,
        });
        cx.run_until_parked();
    };
    let to = at + point(px(0.), px(60.));
    touch(cx, TouchPhase::Started, at);
    touch(cx, TouchPhase::Moved, to);
    assert_eq!(shown(&view, cx), "bea ada cy dot eve");
    touch(cx, TouchPhase::Cancelled, to);
    assert_eq!(shown(&view, cx), "ada bea cy dot eve");
    touch(cx, TouchPhase::Started, at);
    touch(cx, TouchPhase::Moved, to);
    touch(cx, TouchPhase::Ended, to);
    assert_eq!(order(&view, cx), "bea ada cy dot eve");
}

#[gpui::test]
fn a_whole_item_drags_and_still_takes_clicks(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.handle = false);
    let at = row(cx, "ada").center();
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.clicks), 1);
    press(cx, at);
    drag(cx, at + point(px(0.), px(60.)));
    drop_at(cx, at + point(px(0.), px(60.)));
    assert_eq!(order(&view, cx), "bea ada cy dot eve");
    assert_eq!(view.read_with(cx, |v, _| v.clicks), 1, "a drag is no click");
}

#[gpui::test]
fn a_finger_rests_on_a_whole_item_to_drag_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.handle = false);
    let from = row(cx, "ada").center();
    let to = from + point(px(0.), px(60.));
    for (last, after) in [
        (TouchPhase::Cancelled, "ada bea cy dot eve"),
        (TouchPhase::Ended, "bea ada cy dot eve"),
    ] {
        for (phase, position) in [
            (TouchPhase::Started, from),
            (TouchPhase::Moved, to),
            (last, to),
        ] {
            cx.simulate_event(LongPressEvent {
                phase,
                start_position: from,
                position,
            });
            cx.run_until_parked();
        }
        assert_eq!(order(&view, cx), after);
    }
}

#[gpui::test]
fn neighbors_glide_and_the_dropped_item_settles(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    let (ada, bea) = (row(cx, "ada"), row(cx, "bea"));
    let at = grip(cx, "ada");
    press(cx, at);
    drag(cx, at + point(px(0.), px(35.)));
    assert_eq!(row(cx, "ada").top(), ada.top() + px(35.), "no delay here");
    assert_eq!(
        row(cx, "bea").top(),
        bea.top(),
        "it sets off from its place"
    );
    let tick = |cx: &mut VisualTestContext, millis| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(millis));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    };
    tick(cx, 50);
    let midway = row(cx, "bea").top();
    assert!(midway < bea.top() && midway > ada.top(), "{midway:?}");
    drop_at(cx, at + point(px(0.), px(35.)));
    assert_eq!(order(&view, cx), "bea ada cy dot eve");
    let dropped = row(cx, "ada").top();
    assert!(
        (dropped - ada.top() - px(35.)).abs() < px(1.),
        "{dropped:?}"
    );
    tick(cx, 2000);
    tick(cx, 2000);
    assert_eq!(row(cx, "ada").top(), bea.top());
    assert_eq!(row(cx, "bea").top(), ada.top());
}

#[gpui::test]
fn a_screen_reader_gets_names_places_and_moves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    let tree = heard(cx);
    for part in [
        "\"List\"",
        "\"ListItem\"",
        "\"Tasks\"",
        "\"Ada\"",
        "\"size_of_set\":5",
        "PressSpacetopickupanitem",
    ] {
        assert!(tree.contains(part), "{part} is missing in {tree}");
    }
    cx.simulate_keystrokes("space");
    assert!(heard(cx).contains("PickedupAda,position1of5."));
    cx.simulate_keystrokes("down");
    assert!(heard(cx).contains("\"Ada,position2of5.\""));
    cx.simulate_keystrokes("enter");
    assert!(heard(cx).contains("DroppedAdaatposition2of5."));
}

#[gpui::test]
fn a_sideways_list_from_right_to_left_starts_at_its_first_item(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.orientation = Orientation::Horizontal;
        v.rtl = true;
        v.items = (0..30)
            .map(|i| Item::new(format!("t{i}"), format!("Task {i}")))
            .collect();
    });
    assert!(row(cx, "t0").left() > px(0.) && row(cx, "t0").right() <= px(500.));
    assert!(row(cx, "t29").right() < px(0.));
    focus(&view, cx);
    cx.simulate_keystrokes("end");
    assert!(
        row(cx, "t29").left() >= px(0.),
        "the last item can be reached"
    );
}
