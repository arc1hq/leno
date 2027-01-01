use crate::support::{center, click, close, focused, held, node, press, rect, space};
use leno_rune_ui::{
    Sortable, label,
    sortable::{Event, Item, Model, Orientation, sort_to},
    theme::TYPE,
};
use rune::{
    Color, Cx, Direction, El, Env, Key, PhysicalKeyCode, Runtime, TouchPhase, col, el,
    rune_a11y::Role,
};

const NAMES: [&str; 5] = ["Ada", "Bea", "Cy", "Dot", "Eve"];

#[expect(
    clippy::struct_excessive_bools,
    reason = "One switch for each option under test"
)]
struct App {
    items: Vec<Item>,
    model: Model,
    orientation: Orientation,
    group: Vec<String>,
    handle: bool,
    dir: Direction,
    disabled: bool,
    /// Refuse a drop with `on_with`, or by leaving the items alone.
    accept: bool,
    apply: bool,
    height: f32,
    motion: f32,
    moves: Vec<String>,
    clicks: usize,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let style = leno_rune_ui::theme(false).with_motion_scale(s.motion);
    let wide = s.orientation != Orientation::Vertical;
    let size = |row: El| {
        let row = row.h(40.0);
        if wide { row.w(80.0) } else { row }
    };
    let list = Sortable::new(style, "tasks", "Tasks")
        .orientation(s.orientation)
        .group(&s.group)
        .handle(s.handle)
        .disabled(s.disabled)
        .style_row(&size)
        .build(
            &s.items,
            &s.model,
            |row| {
                let text = label(row.item.label.as_str(), TYPE.body, Color::BLACK);
                el().key(format!("name-{}", row.item.key))
                    .child(text)
                    .on_press(|s: &mut App| s.clicks += 1)
            },
            |s: &mut App, event: Event, tx| {
                let accept = s.accept;
                let Some(change) = s.model.on_with(event, |_| accept, tx) else {
                    return;
                };
                s.moves
                    .push(format!("{} to {}", change.key, change.place.index));
                if s.apply {
                    sort_to(&mut s.items, &change.value, |item| &item.key);
                }
            },
        );
    col()
        .dir(s.dir)
        .child(el().key("before").size(20.0, 20.0).focusable(true))
        .child(col().w(290.0).h(s.height).child(list))
        .child(el().key("after").size(20.0, 20.0).focusable(true))
}

fn build(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        items: NAMES
            .map(|name| Item::new(name.to_lowercase(), name))
            .into(),
        model: Model::new(),
        orientation: Orientation::Vertical,
        group: Vec::new(),
        handle: true,
        dir: Direction::Ltr,
        disabled: false,
        accept: true,
        apply: true,
        height: 400.0,
        motion: 0.0,
        moves: Vec::new(),
        clicks: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (500.0, 600.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn set(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn row(key: &str) -> String {
    format!("tasks-item-{key}")
}

fn grip(rt: &Runtime<App>, key: &str) -> (f32, f32) {
    center(rt, &format!("tasks-handle-{key}"))
}

fn order(rt: &Runtime<App>) -> String {
    let keys: Vec<_> = rt.state.items.iter().map(|item| &*item.key).collect();
    keys.join(" ")
}

fn shown(rt: &Runtime<App>) -> String {
    rt.state.model.order().join(" ")
}

fn lit(rt: &Runtime<App>) -> &str {
    rt.state.model.highlight().unwrap_or_default()
}

fn enter(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(rt, Key::Tab);
    assert_eq!(focused(rt), "tasks-items");
}

fn grab(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
}

fn drag(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn drop_at(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn said(rt: &mut Runtime<App>) -> Vec<String> {
    let said = rt.take_announcements();
    said.into_iter().map(|(words, _)| words).collect()
}

fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.into_iter().zip(b).all(|(a, b)| close(a, b))
}

#[test]
fn a_dragged_item_follows_the_pointer_and_the_others_make_room() {
    let mut rt = build(|_| {});
    let (ada, bea) = (rect(&rt, &row("ada")), rect(&rt, &row("bea")));
    let step = bea[1] - ada[1];
    let (x, y) = grip(&rt, "ada");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x + 60.0, y + 30.0));
    let [left, top, ..] = rect(&rt, &row("ada"));
    assert!(close(left, ada[0]) && close(top, ada[1] + 30.0), "{top}");
    assert!(same(rect(&rt, &row("bea")), ada), "it made room");
    assert_eq!(order(&rt), "ada bea cy dot eve");
    drag(&mut rt, (x, y + step * 2.0));
    assert_eq!(shown(&rt), "bea cy ada dot eve");
    drop_at(&mut rt, (x, y + step * 2.0));
    assert_eq!(order(&rt), "bea cy ada dot eve");
    assert!(close(rect(&rt, &row("ada"))[1], ada[1] + step * 2.0));
    assert!(same(rect(&rt, &row("bea")), ada));
    assert_eq!(rt.state.moves, ["ada to 2"]);
    assert_eq!(rt.state.clicks, 0);
    assert_eq!(lit(&rt), "ada");
    assert_eq!(focused(&rt), "tasks-items");
}

#[test]
fn a_drag_stays_inside_the_list() {
    let mut rt = build(|_| {});
    let (ada, eve) = (rect(&rt, &row("ada")), rect(&rt, &row("eve")));
    let at = grip(&rt, "ada");
    grab(&mut rt, at);
    drag(&mut rt, (450.0, 580.0));
    assert!(same(rect(&rt, &row("ada")), eve));
    drag(&mut rt, (450.0, 0.0));
    assert!(same(rect(&rt, &row("ada")), ada));
    drop_at(&mut rt, (450.0, 0.0));
    assert_eq!(rt.state.moves, [] as [String; 0]);
}

#[test]
fn keys_pick_up_move_and_drop_an_item() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    assert_eq!(lit(&rt), "ada");
    press(&mut rt, Key::Down);
    assert_eq!(lit(&rt), "bea");
    let (bea, cy) = (rect(&rt, &row("bea")), rect(&rt, &row("cy")));
    press(&mut rt, space());
    held(&mut rt, PhysicalKeyCode::Space, space());
    assert!(rt.state.model.is_moving("bea"));
    press(&mut rt, Key::Down);
    assert!(same(rect(&rt, &row("bea")), cy));
    assert!(same(rect(&rt, &row("cy")), bea));
    assert_eq!(order(&rt), "ada bea cy dot eve");
    press(&mut rt, Key::End);
    assert_eq!(shown(&rt), "ada cy dot eve bea");
    press(&mut rt, Key::Home);
    press(&mut rt, Key::Enter);
    assert_eq!(order(&rt), "bea ada cy dot eve");
    assert_eq!(lit(&rt), "bea");
    press(&mut rt, Key::Down);
    assert_eq!(lit(&rt), "ada");
    assert_eq!(focused(&rt), "tasks-items");
    assert_eq!(rt.state.moves, ["bea to 0"]);
}

#[test]
fn escape_and_leaving_put_an_item_back() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    for key in [space(), Key::Down, Key::Down, Key::Escape] {
        press(&mut rt, key);
    }
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    let back = "Moved Ada back to position 1 of 5.";
    assert_eq!(said(&mut rt).last().map(String::as_str), Some(back));
    for key in [space(), Key::Down, Key::Tab] {
        press(&mut rt, key);
    }
    assert_eq!(focused(&rt), "after");
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    enter(&mut rt);
    press(&mut rt, space());
    press(&mut rt, Key::Down);
    rt.update(|_, tx| tx.focus("after", false));
    rt.frame(0.0);
    assert_eq!(shown(&rt), "ada bea cy dot eve");

    let (x, y) = grip(&rt, "ada");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 120.0));
    assert_ne!(shown(&rt), "ada bea cy dot eve");
    press(&mut rt, Key::Escape);
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    drag(&mut rt, (x, y + 130.0));
    drop_at(&mut rt, (x, y + 130.0));
    assert_eq!(order(&rt), "ada bea cy dot eve");
    assert_eq!(rt.state.moves, [] as [String; 0]);
}

#[test]
fn the_app_can_refuse_a_drop() {
    let mut rt = build(|s| s.accept = false);
    enter(&mut rt);
    for key in [space(), Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.moves, [] as [String; 0]);
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    let back = "Moved Ada back to position 1 of 5.";
    assert_eq!(said(&mut rt).last().map(String::as_str), Some(back));
    assert_eq!(lit(&rt), "ada");

    // An app that only leaves its items alone.
    set(&mut rt, |s| (s.accept, s.apply) = (true, false));
    let (ada, (x, y)) = (rect(&rt, &row("ada")), grip(&rt, "ada"));
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 100.0));
    drop_at(&mut rt, (x, y + 100.0));
    assert_eq!(rt.state.moves.len(), 1);
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    assert!(same(rect(&rt, &row("ada")), ada));
}

#[test]
fn a_group_moves_together_and_keeps_its_order() {
    let mut rt = build(|s| s.group = vec!["dot".into(), "bea".into()]);
    enter(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, space());
    assert_eq!(said(&mut rt), ["Picked up 2 items, position 2 of 5."]);
    press(&mut rt, Key::End);
    press(&mut rt, Key::Enter);
    assert_eq!(order(&rt), "ada cy eve bea dot");
    // An item outside the group moves alone.
    for key in [Key::Home, space(), Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(order(&rt), "cy ada eve bea dot");
}

#[test]
fn a_disabled_item_stays_and_a_disabled_list_ignores_people() {
    let mut rt = build(|s| s.items[1].disabled = true);
    let (x, y) = grip(&rt, "bea");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 100.0));
    drop_at(&mut rt, (x, y + 100.0));
    enter(&mut rt);
    for key in [Key::Home, Key::Down, space(), Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(order(&rt), "ada bea cy dot eve");

    for key in [Key::Home, space(), Key::Down] {
        press(&mut rt, key);
    }
    let ada = rect(&rt, &row("cy"));
    set(&mut rt, |s| s.disabled = true);
    assert!(!same(rect(&rt, &row("ada")), ada), "it went back");
    assert_ne!(focused(&rt), "tasks-items");
    let (x, y) = grip(&rt, "ada");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 100.0));
    drop_at(&mut rt, (x, y + 100.0));
    set(&mut rt, |s| s.disabled = false);
    enter(&mut rt);
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    assert!(!rt.state.model.is_moving("ada"));
    assert_eq!(rt.state.moves, [] as [String; 0]);
}

#[test]
fn an_item_can_go_away_while_it_moves() {
    let mut rt = build(|_| {});
    let (x, y) = grip(&rt, "bea");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 60.0));
    set(&mut rt, |s| drop(s.items.remove(1)));
    drag(&mut rt, (x, y + 90.0));
    drop_at(&mut rt, (x, y + 90.0));
    assert_eq!(order(&rt), "ada cy dot eve");
    assert_eq!(rt.state.moves, [] as [String; 0]);

    enter(&mut rt);
    for key in [Key::End, space(), Key::Up] {
        press(&mut rt, key);
    }
    set(&mut rt, |s| drop(s.items.pop()));
    assert_eq!(focused(&rt), "tasks-items");
    for key in [Key::Home, space(), Key::Down, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(order(&rt), "cy ada dot");

    // Another item leaves, and the move goes on.
    press(&mut rt, space());
    press(&mut rt, Key::Down);
    set(&mut rt, |s| drop(s.items.remove(0)));
    press(&mut rt, Key::Enter);
    assert_eq!(order(&rt), "dot ada");
}

#[test]
fn rows_and_grids_move_sideways() {
    let mut rt = build(|s| s.orientation = Orientation::Grid { columns: 3 });
    let (ada, eve) = (rect(&rt, &row("ada")), rect(&rt, &row("eve")));
    assert!(eve[1] > ada[1] + ada[3]);
    enter(&mut rt);
    for key in [space(), Key::Down, Key::Right] {
        press(&mut rt, key);
    }
    assert!(same(rect(&rt, &row("ada")), eve));
    assert_eq!(shown(&rt), "bea cy dot eve ada");
    press(&mut rt, Key::Escape);
    let (x, y) = grip(&rt, "ada");
    let to = (x + eve[0] - ada[0], y + eve[1] - ada[1]);
    grab(&mut rt, (x, y));
    drag(&mut rt, to);
    assert!(same(rect(&rt, &row("ada")), eve));
    drop_at(&mut rt, to);
    assert_eq!(order(&rt), "bea cy dot eve ada");

    set(&mut rt, |s| {
        s.orientation = Orientation::Horizontal;
        s.dir = Direction::Rtl;
        s.items.truncate(3);
    });
    let (bea, cy) = (rect(&rt, &row("bea")), rect(&rt, &row("cy")));
    assert!(cy[0] + cy[2] < bea[0], "the first item is on the right");
    for key in [Key::Home, space(), Key::Left] {
        press(&mut rt, key);
    }
    assert!(same(rect(&rt, &row("bea")), cy));
    press(&mut rt, Key::Enter);
    assert_eq!(order(&rt), "cy bea dot");
}

#[test]
fn a_drag_near_an_edge_scrolls() {
    let many = |s: &mut App| {
        s.items = (0..30)
            .map(|i| Item::new(format!("t{i}"), format!("Task {i}")))
            .collect();
        s.height = 200.0;
    };
    let mut rt = build(many);
    let (x, y) = grip(&rt, "t0");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, 210.0));
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
    let scrolled = rt.state.model.area().offset()[1];
    assert!(scrolled > 60.0, "{scrolled}");
    let [_, top, _, height] = rect(&rt, &row("t0"));
    assert!((top + height / 2.0 - 210.0).abs() < 25.0, "{top}");
    drop_at(&mut rt, (x, 210.0));
    assert_ne!(rt.state.items[0].key, "t0");

    enter(&mut rt);
    for key in [Key::Home, space(), Key::End] {
        press(&mut rt, key);
    }
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [_, top, _, height] = rect(&rt, &row(lit(&rt)));
    assert!(top + height <= 221.0, "the keyboard scrolls too: {top}");
}

#[test]
fn a_sideways_list_scrolls_from_either_side() {
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = build(|s| {
            s.items = (0..12)
                .map(|i| Item::new(format!("t{i}"), format!("{i}")))
                .collect();
            s.orientation = Orientation::Horizontal;
            s.dir = dir;
        });
        let view = rect(&rt, "tasks-items");
        let (x, y) = grip(&rt, "t0");
        let edge = if dir == Direction::Rtl {
            view[0] + 4.0
        } else {
            view[0] + view[2] - 4.0
        };
        grab(&mut rt, (x, y));
        drag(&mut rt, (edge, y));
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let scrolled = rt.state.model.area().offset()[0];
        assert!(scrolled > 40.0, "{dir:?} {scrolled}");
        let (at, _) = center(&rt, &row("t0"));
        assert!((at - edge).abs() < 70.0, "{dir:?} {at} {edge}");
        drop_at(&mut rt, (edge, y));
        assert_ne!(rt.state.items[0].key, "t0");
    }
}

fn touch(rt: &mut Runtime<App>, phase: TouchPhase, (x, y): (f32, f32), at: f64) {
    rt.touch(1, phase, x, y, at);
    rt.frame(0.0);
}

#[test]
fn a_finger_drags_by_the_handle() {
    let mut rt = build(|_| {});
    let (x, y) = grip(&rt, "ada");
    touch(&mut rt, TouchPhase::Started, (x, y), 0.0);
    touch(&mut rt, TouchPhase::Moved, (x, y + 60.0), 0.1);
    assert_eq!(shown(&rt), "bea ada cy dot eve");
    touch(&mut rt, TouchPhase::Cancelled, (x, y + 60.0), 0.2);
    assert_eq!(shown(&rt), "ada bea cy dot eve");
    touch(&mut rt, TouchPhase::Started, (x, y), 1.0);
    touch(&mut rt, TouchPhase::Moved, (x, y + 60.0), 1.1);
    touch(&mut rt, TouchPhase::Ended, (x, y + 60.0), 1.2);
    assert_eq!(order(&rt), "bea ada cy dot eve");
}

#[test]
fn a_whole_item_drags_and_still_takes_clicks() {
    let mut rt = build(|s| s.handle = false);
    click(&mut rt, "name-ada");
    assert_eq!(rt.state.clicks, 1);
    // A control in an item keeps its presses, so this is beside it.
    let [left, top, _, height] = rect(&rt, &row("ada"));
    let (x, y) = (left + 5.0, top + height / 2.0);
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 60.0));
    drop_at(&mut rt, (x, y + 60.0));
    assert_eq!(order(&rt), "bea ada cy dot eve");
    assert_eq!(rt.state.clicks, 1, "the drag was no click");

    // A finger has to rest first.
    let [left, top, _, height] = rect(&rt, &row("bea"));
    let (x, y) = (left + 5.0, top + height / 2.0);
    touch(&mut rt, TouchPhase::Started, (x, y), 1.0);
    touch(&mut rt, TouchPhase::Moved, (x, y + 60.0), 1.05);
    touch(&mut rt, TouchPhase::Ended, (x, y + 60.0), 1.1);
    assert_eq!(order(&rt), "bea ada cy dot eve");
    touch(&mut rt, TouchPhase::Started, (x, y), 2.0);
    for _ in 0..50 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.model.is_moving("bea"));
    touch(&mut rt, TouchPhase::Moved, (x, y + 60.0), 3.0);
    touch(&mut rt, TouchPhase::Ended, (x, y + 60.0), 3.1);
    assert_eq!(order(&rt), "ada bea cy dot eve");
}

#[test]
fn neighbors_glide_and_the_dropped_item_settles() {
    let mut rt = build(|s| s.motion = 1.0);
    let (ada, bea) = (rect(&rt, &row("ada")), rect(&rt, &row("bea")));
    let (x, y) = grip(&rt, "ada");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, y + 35.0));
    assert!(close(rect(&rt, &row("ada"))[1], ada[1] + 35.0), "no delay");
    rt.frame(0.05);
    let midway = rect(&rt, &row("bea"))[1];
    assert!(midway < bea[1] && midway > ada[1], "{midway}");
    drop_at(&mut rt, (x, y + 35.0));
    assert_eq!(order(&rt), "bea ada cy dot eve");
    let dropped = rect(&rt, &row("ada"))[1];
    assert!((dropped - ada[1] - 35.0).abs() < 1.5, "{dropped}");
    let after = rect(&rt, &row("bea"))[1];
    assert!((after - midway).abs() < 1.5, "{after} {midway}");
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    assert!(close(rect(&rt, &row("ada"))[1], bea[1]));
    assert!(close(rect(&rt, &row("bea"))[1], ada[1]));
}

#[test]
fn a_screen_reader_gets_names_places_and_moves() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    let list = node(&rt, "tasks-items");
    assert_eq!(list.role(), Role::List);
    assert_eq!(list.label(), Some("Tasks"));
    assert!(
        list.description()
            .is_some_and(|text| text.contains("Space"))
    );
    assert!(list.active_descendant().is_some());
    let ada = node(&rt, &row("ada"));
    assert_eq!(ada.role(), Role::ListItem);
    assert_eq!(ada.label(), Some("Ada"));
    assert_eq!(ada.position_in_set(), Some(0));
    assert_eq!(node(&rt, "tasks-all").size_of_set(), Some(5));
    let words = [space(), Key::Down, Key::Enter].map(|key| {
        press(&mut rt, key);
        said(&mut rt).join(" ")
    });
    assert_eq!(
        words,
        [
            "Picked up Ada, position 1 of 5.",
            "Ada, position 2 of 5.",
            "Dropped Ada at position 2 of 5."
        ]
    );
}
