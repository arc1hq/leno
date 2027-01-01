#![cfg(test)]

mod support;

use leno::Side;
use leno_rune::canvas::{
    self, Area, Change, End, Item, Limits, Mode, Model, Options, Port, Scene, Zoom,
};
use rune::{
    Cursor, Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, TouchPhase, Tx, WheelEvent,
    a11y::Action, col, el, rune_a11y::Role,
};
use support::{
    chord, down, drag, focused, hold, middle, node, press, rect, said, slide, tab, text, up,
};

struct Board {
    canvas: Model,
    items: Vec<Item>,
    links: Vec<(End, End)>,
    field: TextEdit,
    options: Options,
    accept: bool,
    outer_keys: Vec<Key>,
    pressed: usize,
}

impl Board {
    fn new() -> Self {
        let port = |key: &str, side| Port::new(key, key, side);
        Self {
            canvas: Model::new(),
            items: vec![
                Item::new("a", "Source", [20.0, 20.0, 100.0, 60.0]).port(port("out", Side::Right)),
                Item::new("b", "Filter", [200.0, 20.0, 100.0, 60.0])
                    .port(port("in", Side::Left))
                    .resizable(Limits {
                        min: [40.0, 40.0],
                        ..Limits::default()
                    }),
                Item::new("c", "Note", [20.0, 200.0, 100.0, 60.0]),
                Item::new("far", "Far", [2000.0, 20.0, 100.0, 60.0]),
            ],
            links: vec![],
            field: TextEdit::new("hello"),
            options: Options::default(),
            accept: true,
            outer_keys: vec![],
            pressed: 0,
        }
    }

    fn on(&mut self, event: canvas::Event, tx: &mut Tx) {
        let joins = |from: &End, to: &End| from.item != to.item;
        let scene = Scene {
            items: &self.items,
            joins: &joins,
        };
        let Some(asked) = self.canvas.on(event, &scene, tx) else {
            return;
        };
        if !self.accept {
            return;
        }
        for change in asked.accept(tx) {
            self.apply(change);
        }
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moved) => {
                for (key, [x, y]) in moved {
                    for item in self.items.iter_mut().filter(|item| item.key == key) {
                        item.rect[0] = x;
                        item.rect[1] = y;
                    }
                }
            }
            Change::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| item.key == key) {
                    item.rect = rect;
                }
            }
            Change::Link(from, to) => self.links.push((from, to)),
            Change::Delete(keys) => self.items.retain(|item| !keys.contains(&item.key)),
        }
    }
}

fn view(s: &Board, _: &mut Cx<Board>) -> El {
    let area = Area::new("board", "Board", s.options);
    let count = s.items.len();
    let items = s.canvas.view().visible(&s.items).into_iter().map(|item| {
        let at = s.items.iter().position(|at| at.key == item.key);
        let content = match item.key.as_str() {
            "c" => el().child(
                rune::text_input(&s.field, rune::TextStyle::new(12.0, 400.0))
                    .key("field")
                    .single_line()
                    .on_edit(|s: &mut Board| &mut s.field)
                    .size(80.0, 20.0),
            ),
            "b" => el().child(
                el().key("button")
                    .size(20.0, 20.0)
                    .focusable(true)
                    .on_press(|s: &mut Board| s.pressed += 1),
            ),
            _ => el(),
        };
        let place = (at.unwrap_or_default() + 1, count);
        area.item(content, item, place, &s.canvas, Board::on)
    });
    let world = area.world(el(), &s.canvas).children(items);
    let surface = area.surface(el().size(500.0, 400.0), &s.items, &s.canvas, Board::on);
    col()
        .key("outer")
        .on_key(|s: &mut Board, event: &KeyEvent, _: &mut Tx| {
            s.outer_keys.push(event.key.clone());
            false
        })
        .child(surface.child(world))
        .child(el().key("after").size(10.0, 10.0).focusable(true))
}

fn open() -> Runtime<Board> {
    let mut rt = Runtime::new(Board::new(), view, (500.0, 420.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn selection(rt: &Runtime<Board>) -> &[String] {
    rt.state.canvas.view().selection()
}

fn at(rt: &Runtime<Board>, item: usize) -> [f32; 4] {
    rt.state.items[item].rect
}

/// Drag without guides, which Option holds off.
fn free(rt: &mut Runtime<Board>, from: [f32; 2], to: [f32; 2]) {
    down(rt, from[0], from[1]);
    hold(rt, Mods::ALT);
    slide(rt, to[0], to[1]);
    up(rt, to[0], to[1]);
    hold(rt, Mods::NONE);
}

#[test]
fn each_press_reaches_one_behavior() {
    let mut rt = open();
    // An item moves.
    free(&mut rt, [40.0, 40.0], [50.0, 60.0]);
    assert_eq!(at(&rt, 0), [30.0, 40.0, 100.0, 60.0]);
    assert_eq!(selection(&rt), ["a"]);
    assert_eq!(focused(&rt), "board");
    // A port links.
    said(&mut rt);
    drag(&mut rt, [130.0, 70.0], [196.0, 52.0]);
    assert_eq!(
        rt.state.links,
        [(End::new("a", "out"), End::new("b", "in"))]
    );
    assert_eq!(said(&mut rt), ["Source out to Filter in."]);
    // The surface selects.
    drag(&mut rt, [180.0, 120.0], [250.0, 60.0]);
    assert_eq!(selection(&rt), ["b"]);
    // A handle of the selected item resizes.
    slide(&mut rt, 300.0, 60.0);
    assert_eq!(rt.cursor(), Cursor::ResizeEw);
    free(&mut rt, [300.0, 60.0], [340.0, 60.0]);
    assert_eq!(at(&rt, 1), [200.0, 20.0, 140.0, 60.0]);
    let offset = rt.state.canvas.view().transform().offset;
    assert_eq!(offset, [0.0, 0.0]);
}

#[test]
fn controls_in_an_item_keep_their_presses_and_keys() {
    let mut rt = open();
    drag(&mut rt, [30.0, 210.0], [90.0, 212.0]);
    assert_eq!(at(&rt, 2)[0], 20.0);
    assert_eq!(focused(&rt), "field");
    // Its item is the selected one, and Backspace deletes text, not the item.
    assert_eq!(selection(&rt), ["c"]);
    press(&mut rt, Key::Backspace);
    text(&mut rt, "+");
    text(&mut rt, "c");
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.items.len(), 4);
    assert_eq!(rt.state.canvas.view().percent(), 100.0);
    assert_eq!(rt.state.canvas.view().mode(), None);
    // Escape goes back to the canvas, and F2 into the field.
    press(&mut rt, Key::Escape);
    assert_eq!(focused(&rt), "board");
    assert_eq!(selection(&rt), ["c"]);
    press(&mut rt, Key::Function(2));
    assert_eq!(focused(&rt), "field");
    let [x, y, ..] = rect(&rt, "button").map(|n| n + 5.0);
    drag(&mut rt, [x, y], [x, y]);
    assert_eq!(rt.state.pressed, 1);
    assert_eq!(at(&rt, 1)[0], 200.0);
}

fn offset(rt: &Runtime<Board>) -> [f32; 2] {
    rt.state.canvas.view().transform().offset
}

#[test]
fn a_button_in_an_item_keeps_a_press_that_slides_off() {
    let mut rt = open();
    let [x, y, ..] = rect(&rt, "button").map(|n| n + 5.0);
    drag(&mut rt, [x, y], [x + 60.0, y + 70.0]);
    assert_eq!(at(&rt, 1)[0], 200.0);
    assert!(!rt.state.canvas.view().is_pressed());
}

#[test]
fn the_view_follows_a_nudge_only_when_it_is_accepted() {
    let mut rt = open();
    tab(&mut rt);
    let far = Mods {
        shift: true,
        ..Mods::ALT
    };
    rt.state.accept = false;
    for _ in 0..3 {
        chord(&mut rt, Key::Left, far);
    }
    assert_eq!(offset(&rt), [0.0, 0.0]);
    rt.state.accept = true;
    for _ in 0..3 {
        chord(&mut rt, Key::Left, far);
    }
    rt.frame(0.0);
    assert_eq!(at(&rt, 0)[0], -10.0);
    let shown = rect(&rt, "board-item-a")[0];
    assert!(
        (shown - 32.0).abs() < 0.1,
        "after the last key too: {shown}"
    );
}

#[test]
fn an_item_held_at_an_edge_pulls_the_view_while_it_rests() {
    let mut rt = open();
    down(&mut rt, 70.0, 50.0);
    hold(&mut rt, Mods::ALT);
    slide(&mut rt, 250.0, 50.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(offset(&rt), [0.0, 0.0]);
    slide(&mut rt, 600.0, 50.0);
    let before = offset(&rt)[0];
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    let [x, y] = offset(&rt);
    assert!((x - before + 36.0).abs() < 0.1 && y == 0.0, "{before} {x}");
    up(&mut rt, 600.0, 50.0);
    hold(&mut rt, Mods::NONE);
    let [x, _] = offset(&rt);
    assert!(
        (at(&rt, 0)[0] - (550.0 - x)).abs() < 1.1,
        "{}",
        at(&rt, 0)[0]
    );
    rt.frame(1.0 / 60.0);
    assert_eq!(offset(&rt), [x, y]);
}

#[test]
fn keys_select_move_resize_and_link() {
    let mut rt = open();
    tab(&mut rt);
    press(&mut rt, Key::Right);
    assert_eq!(selection(&rt), ["b"]);
    press(&mut rt, Key::Enter);
    chord(&mut rt, Key::Down, Mods::SHIFT);
    press(&mut rt, Key::Right);
    // The view came along to keep the item off the edge.
    assert_eq!(rect(&rt, "board-item-b")[..2], [201.0, 42.0]);
    said(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(at(&rt, 1), [201.0, 30.0, 100.0, 60.0]);
    assert_eq!(said(&mut rt), ["Filter moved to 201, 30."]);
    chord(&mut rt, Key::Enter, Mods::SHIFT);
    chord(&mut rt, Key::Right, Mods::SHIFT);
    press(&mut rt, Key::Escape);
    assert_eq!(at(&rt, 1), [201.0, 30.0, 100.0, 60.0]);
    chord(&mut rt, Key::Enter, Mods::SHIFT);
    chord(&mut rt, Key::Right, Mods::SHIFT);
    press(&mut rt, Key::Enter);
    chord(&mut rt, Key::Up, Mods::ALT);
    assert_eq!(at(&rt, 1), [201.0, 29.0, 110.0, 60.0]);
    press(&mut rt, Key::Left);
    text(&mut rt, "c");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.links.len(), 1);
    // Keys that mean nothing here go on to the app.
    text(&mut rt, "x");
    assert_eq!(rt.state.outer_keys.last(), Some(&Key::Text("x".into())));
    let passed = rt.state.outer_keys.iter().filter(|key| **key != Key::Tab);
    assert_eq!(passed.count(), 1);
}

#[test]
fn tab_ends_a_mode_and_leaves() {
    let mut rt = open();
    tab(&mut rt);
    for key in [Key::Right, Key::Enter, Key::Right] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.canvas.view().mode(), Some(Mode::Move));
    said(&mut rt);
    tab(&mut rt);
    assert_ne!(focused(&rt), "board");
    assert_eq!(rt.state.canvas.view().mode(), None);
    assert_eq!(at(&rt, 1)[0], 200.0);
    assert!(said(&mut rt).contains(&"Cancelled.".to_owned()));
}

#[test]
fn a_refused_change_is_not_announced() {
    let mut rt = open();
    rt.state.accept = false;
    free(&mut rt, [40.0, 40.0], [50.0, 60.0]);
    assert_eq!(rect(&rt, "board-item-a")[0], 20.0);
    assert!(said(&mut rt).iter().all(|words| !words.contains("moved")));
    press(&mut rt, Key::Delete);
    assert_eq!(rt.state.items.len(), 4);
    rt.state.accept = true;
    press(&mut rt, Key::Delete);
    assert_eq!(rt.state.items.len(), 3);
    assert_eq!(said(&mut rt), ["Source deleted."]);
    assert_eq!(focused(&rt), "board");
    press(&mut rt, Key::Right);
    assert_eq!(selection(&rt).len(), 1);
}

#[test]
fn escape_and_a_removed_item_end_a_drag() {
    let mut rt = open();
    down(&mut rt, 40.0, 40.0);
    slide(&mut rt, 90.0, 140.0);
    press(&mut rt, Key::Escape);
    assert_eq!(rect(&rt, "board-item-a")[0], 20.0);
    slide(&mut rt, 95.0, 140.0);
    up(&mut rt, 95.0, 140.0);
    assert_eq!(at(&rt, 0)[0], 20.0);
    down(&mut rt, 40.0, 40.0);
    slide(&mut rt, 90.0, 140.0);
    rt.update(|s, _| drop(s.items.remove(0)));
    rt.frame(0.0);
    up(&mut rt, 90.0, 140.0);
    // The next press works.
    free(&mut rt, [250.0, 50.0], [250.0, 90.0]);
    assert_eq!(at(&rt, 0)[1], 60.0);
}

#[test]
fn space_the_middle_button_and_the_wheel_move_the_view() {
    let mut rt = open();
    assert!(rt.presented("board-item-far").is_none());
    tab(&mut rt);
    text(&mut rt, " ");
    drag(&mut rt, [40.0, 40.0], [60.0, 40.0]);
    rt.key_up(Key::Text(" ".into()).into());
    rt.frame(0.0);
    assert_eq!(rect(&rt, "board-item-a")[0], 40.0);
    assert_eq!(at(&rt, 0)[0], 20.0);
    middle(&mut rt, [60.0, 40.0], [50.0, 40.0]);
    assert_eq!(rect(&rt, "board-item-a")[0], 30.0);
    rt.wheel_event(WheelEvent::new(-1800.0, 0.0).at(10.0, 10.0).precise(true));
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rect(&rt, "board-item-far")[0], 210.0);
    assert!(rt.presented("board-item-b").is_none());
}

#[test]
fn items_zoom_with_the_view_and_still_take_presses() {
    let mut rt = open();
    let area = Area::new("board", "Board", Options::default());
    rt.update(|s, tx| s.on(area.zoom(Zoom::In), tx));
    rt.frame(0.0);
    assert_eq!(said(&mut rt), ["125%"]);
    let [x, y, w, h] = rect(&rt, "board-item-b");
    assert!((w - 125.0).abs() < 0.1 && (h - 75.0).abs() < 0.1, "{w} {h}");
    let [cx, cy] = [x + w / 2.0, y + h / 2.0];
    free(&mut rt, [cx, cy], [cx + 50.0, cy + 100.0]);
    assert!((at(&rt, 1)[0] - 240.0).abs() < 0.1);
    let [x, y, ..] = rect(&rt, "button");
    drag(&mut rt, [x + 20.0, y + 20.0], [x + 20.0, y + 20.0]);
    assert_eq!(rt.state.pressed, 1);
    rt.update(|s, tx| s.on(area.zoom(Zoom::Fit), tx));
    rt.frame(0.0);
    rt.frame(0.0);
    let [x, _, w, _] = rect(&rt, "board-item-far");
    assert!(x + w <= 500.0);
}

#[test]
fn a_finger_moves_an_item_and_pans_the_surface() {
    let mut rt = open();
    for [from, to] in [[50.0, 90.0], [300.0, 260.0]] {
        let y = if from < 100.0 { 50.0 } else { 300.0 };
        rt.touch(1, TouchPhase::Started, from, y, 0.0);
        rt.frame(0.0);
        rt.touch(1, TouchPhase::Moved, f32::midpoint(from, to), y, 0.1);
        rt.touch(1, TouchPhase::Moved, to, y, 0.2);
        rt.touch(1, TouchPhase::Ended, to, y, 0.3);
        rt.frame(0.0);
    }
    assert!(at(&rt, 0)[0] > 40.0);
    let offset = rt.state.canvas.view().transform().offset;
    assert!(offset[0] < -20.0, "{offset:?}");
}

#[test]
fn the_canvas_and_its_items_have_roles_names_and_states() {
    let mut rt = open();
    rt.update(|s, _| {
        s.items[0].locked = true;
        s.options.read_only = true;
    });
    rt.frame(0.0);
    tab(&mut rt);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Left);
    let board = node(&rt, "board");
    assert_eq!(board.role(), Role::ListBox);
    assert_eq!(board.label(), Some("Board"));
    assert!(board.is_read_only() && board.is_multiselectable());
    assert!(board.active_descendant().is_some());
    let item = node(&rt, "board-item-a");
    assert_eq!(item.role(), Role::ListBoxOption);
    assert_eq!(item.label(), Some("Source"));
    assert_eq!(item.description(), Some("Locked"));
    assert_eq!(item.is_selected(), Some(true));
    assert_eq!(item.position_in_set(), Some(0));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.canvas.view().mode(), None);
    // A screen reader can select an item directly.
    rt.accessibility_action("board-item-c", Action::Click, None);
    rt.frame(0.0);
    assert_eq!(selection(&rt), ["c"]);
}

#[test]
fn a_new_model_on_the_same_surface_learns_its_size() {
    let mut rt = open();
    let size = rt.state.canvas.view().surface();
    assert!(size[2] > 0.0);
    rt.update(|s, _| s.canvas = Model::new());
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.canvas.view().surface(), size);
}
