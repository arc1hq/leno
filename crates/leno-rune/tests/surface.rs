#![cfg(test)]
//! The viewport, lasso, movement, resize and connect bindings on their own.

mod support;

use leno::Rect;
use leno_rune::{
    connect, lasso, movement,
    resize::{self, Handle, Limits},
    viewport::{self, Transform},
};
use rune::{Cx, El, Env, Key, MagnifyEvent, Mods, Runtime, Tx, WheelEvent, col, el, row};
use support::{
    chord, down, drag, focused, hold, middle, node, press, rect, said, slide, tab, text, up,
};

fn place([x, y, w, h]: Rect) -> El {
    el().absolute(x, y).size(w, h)
}

fn open<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (500.0, 400.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

#[derive(Default)]
struct Map {
    view: viewport::Model,
    changes: usize,
}

fn map_view(s: &Map, _: &mut Cx<Map>) -> El {
    let send = |s: &mut Map, event, tx: &mut Tx| {
        s.changes += usize::from(s.view.on(event, tx).is_some());
    };
    let far = el().key("far").size(40.0, 40.0).focusable(true);
    let far = viewport::item(el().child(far), [900.0, 10.0, 40.0, 40.0], send);
    let world = viewport::world(el(), &s.view).child(far);
    let surface = viewport::surface(el().size(400.0, 300.0), "map", "Map", &s.view, send);
    col().child(surface.child(world))
}

fn shown(rt: &Runtime<Map>) -> Transform {
    rt.state.view.view().transform()
}

#[test]
fn a_surface_pans_and_zooms_with_every_pointer() {
    let mut rt = open(Map::default(), map_view);
    drag(&mut rt, [100.0, 100.0], [130.0, 90.0]);
    assert_eq!(shown(&rt).offset, [30.0, -10.0]);
    middle(&mut rt, [100.0, 100.0], [90.0, 100.0]);
    assert_eq!(shown(&rt).offset, [20.0, -10.0]);
    rt.wheel_event(WheelEvent::new(0.0, 10.0).at(120.0, 90.0).precise(true));
    rt.frame(0.0);
    assert_eq!(shown(&rt).offset, [20.0, 0.0]);
    let before = rt.state.view.view().to_canvas([120.0, 90.0]);
    rt.magnify_event(MagnifyEvent::new(0.5).at(120.0, 90.0));
    rt.frame(0.0);
    assert!(shown(&rt).zoom > 1.4);
    let after = rt.state.view.view().to_canvas([120.0, 90.0]);
    assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
    assert!(rt.state.changes >= 4);
}

#[test]
fn a_surface_pans_and_zooms_with_keys_and_says_the_percent() {
    let mut rt = open(Map::default(), map_view);
    tab(&mut rt);
    assert_eq!(focused(&rt), "map");
    press(&mut rt, Key::Right);
    assert_eq!(shown(&rt).offset, [-64.0, 0.0]);
    press(&mut rt, Key::Left);
    for key in ["+", "0", "-"] {
        text(&mut rt, key);
    }
    assert!((shown(&rt).zoom - 0.8).abs() < 0.001);
    assert!(said(&mut rt).contains(&"80%".to_owned()));
    assert_eq!(node(&rt, "map").label(), Some("Map"));
    assert_eq!(node(&rt, "map").value(), Some("80%"));
}

#[test]
fn focus_brings_an_item_into_view() {
    let mut rt = open(Map::default(), map_view);
    tab(&mut rt);
    tab(&mut rt);
    assert_eq!(focused(&rt), "far");
    rt.frame(0.0);
    assert!(shown(&rt).offset[0] < -500.0);
    let [x, _, w, _] = rect(&rt, "far");
    assert!(x + w <= 400.0, "{x}");
}

#[test]
fn a_new_model_on_the_same_surface_learns_its_size() {
    let mut rt = open(Map::default(), map_view);
    let size = rt.state.view.view().surface();
    assert!(size[2] > 0.0);
    rt.update(|s, _| s.view = viewport::Model::default());
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.view.view().surface(), size);
}

struct Board {
    lasso: lasso::Model,
    selected: Vec<String>,
    accept: bool,
}

fn board_view(s: &Board, _: &mut Cx<Board>) -> El {
    let spots = [
        ("a", [20.0, 20.0, 50.0, 50.0]),
        ("b", [120.0, 20.0, 50.0, 50.0]),
    ];
    let items = spots.map(|(key, rect)| (key.to_owned(), rect));
    let surface = el().key("board").size(300.0, 200.0);
    let surface = lasso::surface(surface, move |s: &mut Board, event, tx| {
        let Some(asked) = s.lasso.on(event, &items, &s.selected, tx) else {
            return;
        };
        if s.accept {
            s.selected = asked.accept(tx);
        }
    });
    let touched = s.lasso.touches("b") == Some(true);
    let surface = surface.children(touched.then(|| el().key("touched").size(1.0, 1.0)));
    row().child(el().size(10.0, 10.0)).child(surface)
}

#[test]
fn a_lasso_selects_adds_clears_and_cancels() {
    let board = Board {
        lasso: lasso::Model::new(),
        selected: vec![],
        accept: true,
    };
    let mut rt = open(board, board_view);
    drag(&mut rt, [15.0, 100.0], [60.0, 50.0]);
    assert_eq!(rt.state.selected, ["a"]);
    assert_eq!(said(&mut rt), ["1 selected."]);
    hold(&mut rt, Mods::SHIFT);
    down(&mut rt, 300.0, 100.0);
    slide(&mut rt, 150.0, 60.0);
    assert_eq!(rt.state.lasso.rect(), Some([140.0, 60.0, 150.0, 40.0]));
    assert!(rt.presented("touched").is_some());
    up(&mut rt, 150.0, 60.0);
    hold(&mut rt, Mods::NONE);
    assert_eq!(rt.state.selected, ["a", "b"]);

    down(&mut rt, 300.0, 100.0);
    slide(&mut rt, 250.0, 90.0);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.lasso.rect(), None);
    up(&mut rt, 250.0, 90.0);
    assert_eq!(rt.state.selected, ["a", "b"]);
    // A press on an item is the item's.
    drag(&mut rt, [50.0, 50.0], [250.0, 100.0]);
    assert_eq!(rt.state.selected, ["a", "b"]);
    drag(&mut rt, [300.0, 100.0], [300.0, 100.0]);
    assert_eq!(rt.state.selected, [""; 0]);
    rt.state.accept = false;
    drag(&mut rt, [15.0, 100.0], [60.0, 50.0]);
    assert_eq!(rt.state.selected, [""; 0]);
}

struct Desk {
    movement: movement::Model,
    items: Vec<movement::Item>,
    selected: Vec<String>,
    accept: bool,
}

fn desk_view(s: &Desk, _: &mut Cx<Desk>) -> El {
    let options = movement::Options {
        bounds: Some([0.0, 0.0, 500.0, 400.0]),
        ..movement::Options::default()
    };
    let area = movement::Area::new("desk", options);
    let send = |s: &mut Desk, event, tx: &mut Tx| {
        let asked = s.movement.on(event, &s.items, &s.selected, tx);
        let Some(asked) = asked.filter(|_| s.accept) else {
            return;
        };
        for (key, [x, y]) in asked.accept(tx).positions {
            for item in s.items.iter_mut().filter(|item| item.key == key) {
                item.rect[0] = x;
                item.rect[1] = y;
            }
        }
    };
    let items = s.items.iter().map(|item| {
        let el = place(s.movement.rect(item));
        area.item(el, item, &s.movement, send)
    });
    el().size(500.0, 400.0).children(items)
}

fn desk() -> Runtime<Desk> {
    let desk = Desk {
        movement: movement::Model::new(),
        items: vec![
            movement::Item::new("a", "Lamp", [20.0, 20.0, 50.0, 50.0]),
            movement::Item::new("b", "Book", [120.0, 20.0, 50.0, 50.0]),
            movement::Item::new("c", "Glued", [300.0, 200.0, 50.0, 50.0]).disabled(true),
        ],
        selected: vec![],
        accept: true,
    };
    open(desk, desk_view)
}

fn corner<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 2] {
    let [x, y, ..] = rect(rt, key);
    [x, y]
}

#[test]
fn items_move_by_pointer_together_and_onto_guides() {
    let mut rt = desk();
    down(&mut rt, 40.0, 40.0);
    slide(&mut rt, 44.0, 223.0);
    assert_eq!(corner(&rt, "desk-item-a"), [24.0, 200.0]);
    assert!(rt.state.movement.is_dragging("a"));
    assert_ne!(rt.state.movement.guides().len(), 0);
    hold(&mut rt, Mods::ALT);
    slide(&mut rt, 44.0, 143.0);
    assert_eq!(corner(&rt, "desk-item-a"), [24.0, 123.0]);
    up(&mut rt, 44.0, 143.0);
    assert_eq!(corner(&rt, "desk-item-a"), [24.0, 123.0]);
    assert_eq!(said(&mut rt), ["Lamp moved to 24, 123."]);

    rt.update(|s, _| s.selected = vec!["a".into(), "b".into()]);
    rt.frame(0.0);
    drag(&mut rt, [150.0, 40.0], [20.0, 40.0]);
    // The first to reach the edge stops both.
    assert_eq!(corner(&rt, "desk-item-a"), [0.0, 123.0]);
    assert_eq!(corner(&rt, "desk-item-b"), [96.0, 20.0]);
    drag(&mut rt, [320.0, 220.0], [380.0, 220.0]);
    assert_eq!(corner(&rt, "desk-item-c"), [300.0, 200.0]);
}

#[test]
fn items_move_by_arrow_keys_and_the_app_can_refuse() {
    let mut rt = desk();
    tab(&mut rt);
    press(&mut rt, Key::Right);
    chord(&mut rt, Key::Down, Mods::SHIFT);
    assert_eq!(corner(&rt, "desk-item-a"), [21.0, 30.0]);
    assert_eq!(node(&rt, "desk-item-a").value(), Some("21, 30"));
    said(&mut rt);
    rt.state.accept = false;
    press(&mut rt, Key::Right);
    assert_eq!(corner(&rt, "desk-item-a"), [21.0, 30.0]);
    assert_eq!(said(&mut rt), [""; 0]);
    assert_eq!(focused(&rt), "desk-item-a");
}

#[test]
fn escape_and_a_removed_item_end_a_drag() {
    let mut rt = desk();
    down(&mut rt, 40.0, 40.0);
    slide(&mut rt, 80.0, 90.0);
    press(&mut rt, Key::Escape);
    assert_eq!(corner(&rt, "desk-item-a"), [20.0, 20.0]);
    slide(&mut rt, 90.0, 90.0);
    up(&mut rt, 90.0, 90.0);
    assert_eq!(corner(&rt, "desk-item-a"), [20.0, 20.0]);
    down(&mut rt, 40.0, 40.0);
    slide(&mut rt, 80.0, 90.0);
    rt.update(|s, _| drop(s.items.remove(0)));
    rt.frame(0.0);
    up(&mut rt, 80.0, 90.0);
    drag(&mut rt, [140.0, 40.0], [140.0, 300.0]);
    assert_eq!(corner(&rt, "desk-item-b"), [120.0, 280.0]);
}

struct Crop {
    resize: resize::Model,
    rect: Rect,
    accept: bool,
    disabled: bool,
}

fn crop_view(s: &Crop, _: &mut Cx<Crop>) -> El {
    let options = resize::Options {
        limits: Limits {
            min: [20.0, 20.0],
            bounds: Some([0.0, 0.0, 400.0, 300.0]),
            ..Limits::default()
        },
        disabled: s.disabled,
        ..resize::Options::default()
    };
    let area = resize::Area::new("crop", "Crop", options);
    let send = |s: &mut Crop, event, tx: &mut Tx| {
        let asked = s.resize.on(event, s.rect, tx);
        if let Some(asked) = asked.filter(|_| s.accept) {
            s.rect = asked.accept(tx).rect;
        }
    };
    let rect = s.resize.rect(s.rect);
    let body = area.handle(place(rect), Handle::Move, rect, &s.resize, send);
    let handles = Handle::AROUND.map(|handle| {
        let el = place(handle.area(rect, 6.0));
        area.handle(el, handle, rect, &s.resize, send)
    });
    el().size(500.0, 400.0).child(body).children(handles)
}

fn crop() -> Runtime<Crop> {
    let crop = Crop {
        resize: resize::Model::new(),
        rect: [100.0, 100.0, 80.0, 60.0],
        accept: true,
        disabled: false,
    };
    open(crop, crop_view)
}

#[test]
fn handles_resize_by_pointer_within_limits_and_keep_the_ratio_with_shift() {
    let mut rt = crop();
    drag(&mut rt, [180.0, 130.0], [220.0, 200.0]);
    assert_eq!(rt.state.rect, [100.0, 100.0, 120.0, 60.0]);
    assert_eq!(said(&mut rt), ["Crop resized to 120 by 60."]);
    down(&mut rt, 220.0, 160.0);
    hold(&mut rt, Mods::SHIFT);
    slide(&mut rt, 280.0, 160.0);
    up(&mut rt, 280.0, 160.0);
    hold(&mut rt, Mods::NONE);
    assert_eq!(rt.state.rect, [100.0, 100.0, 180.0, 90.0]);
    drag(&mut rt, [100.0, 100.0], [900.0, 900.0]);
    assert_eq!(rt.state.rect, [260.0, 170.0, 20.0, 20.0]);
    drag(&mut rt, [270.0, 180.0], [900.0, 180.0]);
    assert_eq!(rt.state.rect, [380.0, 170.0, 20.0, 20.0]);
    rt.state.accept = false;
    drag(&mut rt, [390.0, 180.0], [200.0, 180.0]);
    assert_eq!(corner(&rt, "crop-box"), [380.0, 170.0]);
}

#[test]
fn handles_resize_by_keys_and_have_names() {
    let mut rt = crop();
    tab(&mut rt);
    press(&mut rt, Key::Right);
    chord(&mut rt, Key::Down, Mods::SHIFT);
    assert_eq!(rt.state.rect, [101.0, 110.0, 80.0, 60.0]);
    rt.update(|_, tx| tx.focus("crop-w", true));
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.rect, [100.0, 110.0, 81.0, 60.0]);
    rt.update(|_, tx| tx.focus("crop-se", true));
    chord(&mut rt, Key::Up, Mods::SHIFT);
    assert_eq!(rt.state.rect, [100.0, 110.0, 81.0, 50.0]);
    assert_eq!(node(&rt, "crop-box").label(), Some("Crop"));
    let top = node(&rt, "crop-n");
    assert_eq!(top.label(), Some("Resize from the top edge"));
    assert_eq!(top.value(), Some("81 by 50"));
}

#[test]
fn escape_and_disabling_put_a_box_back() {
    let mut rt = crop();
    down(&mut rt, 180.0, 130.0);
    slide(&mut rt, 240.0, 130.0);
    assert_eq!(rect(&rt, "crop-box")[2], 140.0);
    assert_eq!(rt.state.resize.dragging(), Some(Handle::East));
    press(&mut rt, Key::Escape);
    up(&mut rt, 240.0, 130.0);
    assert_eq!(rect(&rt, "crop-box")[2], 80.0);
    down(&mut rt, 180.0, 130.0);
    slide(&mut rt, 240.0, 130.0);
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    slide(&mut rt, 250.0, 130.0);
    up(&mut rt, 250.0, 130.0);
    assert_eq!(rect(&rt, "crop-box")[2], 80.0);
    drag(&mut rt, [180.0, 130.0], [240.0, 130.0]);
    assert_eq!(rect(&rt, "crop-box")[2], 80.0);
}

struct Patch {
    connect: connect::Model,
    ports: Vec<connect::Port>,
    links: Vec<(String, String)>,
    accept: bool,
}

const PORTS: [(&str, Rect); 4] = [
    ("out", [20.0, 50.0, 10.0, 10.0]),
    ("in", [200.0, 50.0, 10.0, 10.0]),
    ("low", [200.0, 150.0, 10.0, 10.0]),
    ("busy", [110.0, 50.0, 10.0, 10.0]),
];

fn patch_view(s: &Patch, _: &mut Cx<Patch>) -> El {
    let send = |s: &mut Patch, event, tx: &mut Tx| {
        let asked = s.connect.on(event, &s.ports, |_, to| to != "busy", tx);
        if let Some(asked) = asked.filter(|_| s.accept) {
            let link = asked.accept(tx);
            s.links.push((link.from, link.to));
        }
    };
    let ports = s.ports.iter().filter_map(|port| {
        let (_, rect) = PORTS.iter().find(|(key, _)| *key == port.key)?;
        Some(connect::port(place(*rect), "patch", port, &s.connect, send))
    });
    let surface = connect::surface(el().size(400.0, 300.0), send).children(ports);
    col().child(el().size(10.0, 20.0)).child(surface)
}

fn patch() -> Runtime<Patch> {
    let patch = Patch {
        connect: connect::Model::new(),
        ports: PORTS
            .map(|(key, _)| connect::Port::new(key, format!("Port {key}")))
            .to_vec(),
        links: vec![],
        accept: true,
    };
    open(patch, patch_view)
}

#[test]
fn a_link_snaps_to_a_valid_port_by_pointer() {
    let mut rt = patch();
    down(&mut rt, 25.0, 75.0);
    slide(&mut rt, 112.0, 75.0);
    let wire = rt.state.connect.wire().unwrap();
    assert_eq!(
        (wire.to, wire.start, wire.end),
        (None, [25.0, 55.0], [112.0, 55.0])
    );
    slide(&mut rt, 190.0, 80.0);
    let wire = rt.state.connect.wire().unwrap();
    assert_eq!((wire.to.as_deref(), wire.end), (Some("in"), [205.0, 55.0]));
    said(&mut rt);
    up(&mut rt, 190.0, 80.0);
    assert_eq!(rt.state.links, [("out".to_owned(), "in".to_owned())]);
    assert_eq!(said(&mut rt), ["Port out to Port in."]);
    drag(&mut rt, [25.0, 75.0], [112.0, 75.0]);
    down(&mut rt, 25.0, 75.0);
    slide(&mut rt, 200.0, 75.0);
    press(&mut rt, Key::Escape);
    up(&mut rt, 200.0, 75.0);
    assert_eq!(rt.state.links.len(), 1);
    down(&mut rt, 25.0, 75.0);
    slide(&mut rt, 200.0, 75.0);
    rt.update(|s, _| drop(s.ports.remove(0)));
    rt.frame(0.0);
    slide(&mut rt, 201.0, 75.0);
    up(&mut rt, 201.0, 75.0);
    assert_eq!(rt.state.links.len(), 1);
    drag(&mut rt, [205.0, 75.0], [205.0, 175.0]);
    assert_eq!(rt.state.links.len(), 2);
}

#[test]
fn a_link_is_drawn_with_keys_and_tab_lets_go() {
    let mut rt = patch();
    tab(&mut rt);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Right);
    assert!(said(&mut rt).contains(&"Port in".to_owned()));
    press(&mut rt, Key::Down);
    text(&mut rt, " ");
    assert_eq!(rt.state.links, [("out".to_owned(), "low".to_owned())]);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Right);
    tab(&mut rt);
    assert!(rt.state.connect.wire().is_none());
    rt.state.accept = false;
    for key in [Key::Enter, Key::Left, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.links.len(), 1);
    assert!(rt.state.connect.wire().is_none());
}
