use super::*;
use crate::behavior::{resize, viewport::PAN_STEP};

type Key_ = &'static str;
type Scene_<'a> = Scene<'a, Key_>;

const SHIFT: Modifiers = Modifiers {
    shift: true,
    command: false,
    alt: false,
};
const ALT: Modifiers = Modifiers {
    shift: false,
    command: false,
    alt: true,
};
const COMMAND: Modifiers = Modifiers {
    shift: false,
    command: true,
    alt: false,
};
const PLAIN: Modifiers = Modifiers {
    shift: false,
    command: false,
    alt: false,
};

const NONE: [Change<Key_>; 0] = [];

/// Three items in a row and one below. Ports sit on the sides that face.
fn board() -> Vec<Item<Key_>> {
    let port = |key, name, side| Port::new(key, name, side);
    vec![
        Item::new("a", "Source", [0.0, 0.0, 100.0, 60.0]).port(port("out", "output", Side::Right)),
        Item::new("b", "Filter", [200.0, 0.0, 100.0, 60.0])
            .port(port("in", "input", Side::Left))
            .port(port("out", "output", Side::Right))
            .resizable(Limits {
                min: [40.0, 40.0],
                ..Limits::default()
            }),
        Item::new("c", "Sink", [400.0, 0.0, 100.0, 60.0]).port(port("in", "input", Side::Left)),
        Item::new("d", "Note", [203.0, 200.0, 100.0, 60.0]),
    ]
}

fn joins(from: &End<Key_>, to: &End<Key_>) -> bool {
    from.item != to.item && from.port != to.port
}

fn scene(items: &[Item<Key_>]) -> Scene_<'_> {
    Scene {
        items,
        joins: &joins,
    }
}

fn open(items: &[Item<Key_>]) -> Canvas<Key_> {
    let mut canvas = Canvas::new();
    canvas.on(Input::Surface([10.0, 20.0, 800.0, 600.0]), &scene(items));
    canvas
}

/// A press at a canvas point while the view is at rest.
fn press(x: f32, y: f32) -> Press {
    Press {
        id: 1,
        at: [x + 10.0, y + 20.0],
        ..Press::default()
    }
}

fn to(x: f32, y: f32) -> Input<Key_> {
    Input::Move {
        id: 1,
        at: [x + 10.0, y + 20.0],
        even: false,
        free: true,
    }
}

fn drag(
    canvas: &mut Canvas<Key_>,
    items: &[Item<Key_>],
    from: [f32; 2],
    by: [f32; 2],
) -> Reply<Key_> {
    canvas.on(Input::Down(press(from[0], from[1])), &scene(items));
    canvas.on(to(from[0] + by[0], from[1] + by[1]), &scene(items));
    canvas.on(Input::Up(1), &scene(items))
}

fn key(
    canvas: &mut Canvas<Key_>,
    items: &[Item<Key_>],
    key: Key,
    modifiers: Modifiers,
) -> Reply<Key_> {
    canvas.on(Input::Key(key, modifiers), &scene(items))
}

fn end(item: Key_, port: Key_) -> End<Key_> {
    End::new(item, port)
}

#[test]
fn each_press_goes_to_one_target() {
    let items = board();
    let mut canvas = open(&items);
    let at =
        |canvas: &Canvas<Key_>, x: f32, y: f32| canvas.target([x + 10.0, y + 20.0], false, &items);
    assert_eq!(at(&canvas, 50.0, 30.0), Target::Item("a"));
    assert_eq!(at(&canvas, 150.0, 30.0), Target::Surface);
    assert_eq!(at(&canvas, 106.0, 30.0), Target::Port(end("a", "out")));
    // An edge is part of the item until the item is the one selected.
    assert_eq!(at(&canvas, 250.0, 2.0), Target::Item("b"));
    canvas.select(["b"]);
    assert_eq!(at(&canvas, 250.0, 2.0), Target::Handle(Handle::North));
    assert_eq!(at(&canvas, 300.0, 60.0), Target::Handle(Handle::SouthEast));
    assert_eq!(at(&canvas, 200.0, 50.0), Target::Handle(Handle::West));
    // The port wins over the edge below it, and the middle still moves.
    assert_eq!(at(&canvas, 200.0, 30.0), Target::Port(end("b", "in")));
    assert_eq!(at(&canvas, 250.0, 30.0), Target::Item("b"));
    canvas.select(["a", "b"]);
    assert_eq!(at(&canvas, 250.0, 2.0), Target::Item("b"));
}

#[test]
fn the_front_item_takes_the_press_and_touch_reaches_further() {
    let mut items = board();
    items.push(Item::new("top", "Top", [50.0, 20.0, 100.0, 60.0]));
    let canvas = open(&items);
    // The port of an item in the back is covered.
    assert_eq!(
        canvas.target([110.0, 50.0], false, &items),
        Target::Item("top")
    );
    let near = [10.0 + 400.0 - 15.0, 50.0];
    assert_eq!(canvas.target(near, false, &items), Target::Surface);
    assert_eq!(
        canvas.target(near, true, &items),
        Target::Port(end("c", "in"))
    );
}

#[test]
fn the_cursor_says_what_a_press_would_do() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["b"]);
    let at = |x: f32, y: f32| [x + 10.0, y + 20.0];
    assert_eq!(canvas.cursor(at(150.0, 30.0), &items), Cursor::Arrow);
    assert_eq!(canvas.cursor(at(100.0, 30.0), &items), Cursor::Link);
    assert_eq!(
        canvas.cursor(at(300.0, 60.0), &items),
        Cursor::Resize(resize::Cursor::NorthWestSouthEast)
    );
    key(&mut canvas, &items, Key::Space, PLAIN);
    assert_eq!(canvas.cursor(at(300.0, 60.0), &items), Cursor::Grab);
    canvas.on(Input::Down(press(300.0, 60.0)), &scene(&items));
    assert_eq!(canvas.cursor(at(300.0, 60.0), &items), Cursor::Grabbing);
    canvas.on(Input::Up(1), &scene(&items));
    canvas.on(Input::SpaceUp, &scene(&items));
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    canvas.on(to(70.0, 30.0), &scene(&items));
    assert_eq!(canvas.cursor(at(70.0, 30.0), &items), Cursor::Move);
}

#[test]
fn a_click_selects_and_shift_adds_and_removes() {
    let items = board();
    let mut canvas = open(&items);
    let click = |canvas: &mut Canvas<Key_>, x: f32, y: f32, add: bool| {
        let down = Press { add, ..press(x, y) };
        canvas.on(Input::Down(down), &scene(&items));
        canvas.on(Input::Up(1), &scene(&items))
    };
    click(&mut canvas, 50.0, 30.0, false);
    assert_eq!(canvas.selection(), ["a"]);
    click(&mut canvas, 250.0, 30.0, true);
    assert_eq!(canvas.selection(), ["a", "b"]);
    let reply = click(&mut canvas, 50.0, 30.0, true);
    assert_eq!(reply.changes, [Change::Select(vec!["b"])]);
    click(&mut canvas, 50.0, 30.0, true);
    click(&mut canvas, 50.0, 30.0, false);
    assert_eq!(canvas.selection(), ["a"]);
    click(&mut canvas, 150.0, 30.0, true);
    assert_eq!(canvas.selection(), ["a"]);
    click(&mut canvas, 150.0, 30.0, false);
    assert_eq!(canvas.selection(), [""; 0]);
}

#[test]
fn a_drag_selects_what_it_takes_and_proposes_one_move() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["b"]);
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    assert_eq!(canvas.selection(), ["a"]);
    canvas.on(to(70.0, 45.0), &scene(&items));
    assert_eq!(canvas.rect(&items[0]), [20.0, 15.0, 100.0, 60.0]);
    assert!(canvas.is_held(&"a") && !canvas.is_held(&"b"));
    let reply = canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(reply.changes, [Change::Move(vec![("a", [20.0, 15.0])])]);
    assert_eq!(reply.say.as_deref(), Some("Source moved to 20, 15."));
    // The host refused by leaving its items alone.
    assert_eq!(canvas.rect(&items[0]), items[0].rect);
}

#[test]
fn selected_items_move_together_and_a_locked_one_stays() {
    let mut items = board();
    items[2].locked = true;
    let mut canvas = open(&items);
    canvas.select(["a", "b", "c"]);
    let reply = drag(&mut canvas, &items, [250.0, 30.0], [0.0, 40.0]);
    assert_eq!(
        reply.changes,
        [Change::Move(vec![("b", [200.0, 40.0]), ("a", [0.0, 40.0])])]
    );
    assert_eq!(reply.say.as_deref(), Some("2 items moved to 200, 40."));
    let reply = drag(&mut canvas, &items, [450.0, 30.0], [0.0, 40.0]);
    assert_eq!(reply.changes, [Change::Select(vec!["c"])]);
}

#[test]
fn a_moving_item_lines_up_with_guides_unless_told_not_to() {
    let items = board();
    let mut canvas = open(&items);
    let near = |free| Input::Move {
        id: 1,
        at: [243.0 + 10.0, 230.0 + 20.0],
        even: false,
        free,
    };
    canvas.on(Input::Down(press(250.0, 230.0)), &scene(&items));
    canvas.on(near(true), &scene(&items));
    assert!(canvas.guides().iter().next().is_none());
    assert_eq!(canvas.rect(&items[3])[0], 196.0);
    canvas.on(near(false), &scene(&items));
    assert_eq!(canvas.rect(&items[3])[0], 200.0);
    assert!(canvas.guides().iter().next().is_some());
    let reply = canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(reply.changes, [Change::Move(vec![("d", [200.0, 200.0])])]);
    assert!(canvas.guides().iter().next().is_none());
}

#[test]
fn bounds_hold_the_whole_group_and_the_grid_scales_with_the_zoom() {
    let items = board();
    let mut canvas = open(&items);
    canvas.options.bounds = Some([0.0, 0.0, 520.0, 400.0]);
    canvas.options.align = 0.0;
    canvas.options.grid.step = 10.0;
    canvas.select(["a", "c"]);
    let reply = drag(&mut canvas, &items, [50.0, 30.0], [90.0, 13.0]);
    assert_eq!(
        reply.changes,
        [Change::Move(vec![
            ("a", [20.0, 10.0]),
            ("c", [420.0, 10.0])
        ])]
    );
    let mut canvas = open(&items).viewed(Transform {
        offset: [0.0; 2],
        zoom: 2.0,
    });
    canvas.options.grid.step = 10.0;
    canvas.options.align = 0.0;
    let reply = drag(&mut canvas, &items, [50.0, 30.0], [60.0, 0.0]);
    assert_eq!(reply.changes, [Change::Move(vec![("a", [30.0, 0.0])])]);
}

#[test]
fn escape_puts_a_drag_back_and_the_release_does_nothing() {
    let items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    canvas.on(to(90.0, 30.0), &scene(&items));
    let reply = key(&mut canvas, &items, Key::Escape, PLAIN);
    assert!(reply.handled);
    assert_eq!(reply.say.as_deref(), Some("Cancelled."));
    assert_eq!(canvas.rect(&items[0]), items[0].rect);
    assert_eq!(canvas.on(Input::Up(1), &scene(&items)), Reply::default());
    // A lost pointer does the same.
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    canvas.on(to(90.0, 30.0), &scene(&items));
    assert_eq!(canvas.on(Input::Cancel(1), &scene(&items)).changes, NONE);
    assert!(!canvas.is_held(&"a"));
}

#[test]
fn removing_an_item_ends_its_drag_and_the_nearest_becomes_current() {
    let mut items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(450.0, 30.0)), &scene(&items));
    canvas.on(to(460.0, 30.0), &scene(&items));
    items.remove(2);
    assert!(canvas.sync(&scene(&items)));
    assert_eq!(canvas.selection(), [""; 0]);
    assert_eq!(canvas.current(), Some(&"b"));
    assert_eq!(canvas.on(Input::Up(1), &scene(&items)).changes, NONE);

    canvas.select(["b"]);
    key(&mut canvas, &items, Key::Enter, PLAIN);
    assert_eq!(canvas.mode(), Some(Mode::Move));
    items.remove(1);
    assert!(canvas.sync(&scene(&items)));
    assert_eq!(canvas.mode(), None);
}

#[test]
fn a_lasso_selects_what_it_touches_and_shift_keeps_the_rest() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["d"]);
    canvas.on(Input::Down(press(150.0, 100.0)), &scene(&items));
    canvas.on(to(-5.0, 10.0), &scene(&items));
    assert_eq!(canvas.lasso(), Some([-5.0, 10.0, 155.0, 90.0]));
    assert!(canvas.is_selected(&"a") && !canvas.is_selected(&"d"));
    let reply = canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(reply.changes, [Change::Select(vec!["a"])]);
    assert_eq!(reply.say.as_deref(), Some("1 selected."));
    let more = Press {
        add: true,
        ..press(190.0, 100.0)
    };
    canvas.on(Input::Down(more), &scene(&items));
    canvas.on(to(320.0, 30.0), &scene(&items));
    canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(canvas.selection(), ["a", "b"]);
}

#[test]
fn a_handle_resizes_within_the_limits_of_the_item() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["b"]);
    let reply = drag(&mut canvas, &items, [300.0, 60.0], [20.0, -50.0]);
    let rect = [200.0, 0.0, 120.0, 40.0];
    assert_eq!(reply.changes, [Change::Resize("b", rect)]);
    assert_eq!(reply.say.as_deref(), Some("Filter resized to 120 by 40."));
    // The opposite edge stays.
    let reply = drag(&mut canvas, &items, [200.0, 50.0], [90.0, 0.0]);
    let rect = [260.0, 0.0, 40.0, 60.0];
    assert_eq!(reply.changes, [Change::Resize("b", rect)]);
}

#[test]
fn a_link_snaps_to_a_valid_port_and_refuses_the_others() {
    let items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(100.0, 30.0)), &scene(&items));
    canvas.on(to(150.0, 90.0), &scene(&items));
    let (wire, reached) = canvas.wire(&items).unwrap();
    assert_eq!(
        (wire.from, wire.to, reached),
        ([100.0, 30.0], [150.0, 90.0], false)
    );
    assert_eq!(canvas.role(&end("b", "in")), Some(Role::Candidate));
    assert_eq!(canvas.role(&end("b", "out")), None);
    canvas.on(to(190.0, 40.0), &scene(&items));
    let (wire, reached) = canvas.wire(&items).unwrap();
    assert_eq!((wire.to, reached), ([200.0, 30.0], true));
    let reply = canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(
        reply.changes,
        [Change::Link(end("a", "out"), end("b", "in"))]
    );
    assert_eq!(reply.say.as_deref(), Some("Source output to Filter input."));
    // An output does not take an output.
    let reply = drag(&mut canvas, &items, [100.0, 30.0], [200.0, 0.0]);
    assert_eq!(reply.changes, NONE);
    assert!(canvas.wire(&items).is_none());
}

#[test]
fn space_and_the_middle_button_pan_over_anything() {
    let items = board();
    let mut canvas = open(&items);
    let middle = Press {
        button: Button::Middle,
        ..press(50.0, 30.0)
    };
    canvas.on(Input::Down(middle), &scene(&items));
    canvas.on(to(80.0, 40.0), &scene(&items));
    canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(canvas.transform().offset, [30.0, 10.0]);
    assert_eq!(canvas.selection(), [""; 0]);
    key(&mut canvas, &items, Key::Space, PLAIN);
    drag(&mut canvas, &items, [80.0, 40.0], [-30.0, -10.0]);
    assert_eq!(canvas.transform().offset, [0.0, 0.0]);
    canvas.on(Input::SpaceUp, &scene(&items));
    let reply = drag(&mut canvas, &items, [50.0, 30.0], [10.0, 0.0]);
    assert!(matches!(reply.changes.as_slice(), [Change::Move(_)]));
}

#[test]
fn one_finger_pans_two_pinch_and_a_tap_clears() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    let touch = |id, x: f32| {
        Input::Down(Press {
            id,
            button: Button::Touch,
            ..press(x, 150.0)
        })
    };
    let slide = |id, x: f32| Input::Move {
        id,
        at: [x + 10.0, 170.0],
        even: false,
        free: false,
    };
    canvas.on(touch(1, 100.0), &scene(&items));
    canvas.on(slide(1, 120.0), &scene(&items));
    assert_eq!(canvas.transform().offset, [20.0, 0.0]);
    canvas.on(touch(2, 220.0), &scene(&items));
    canvas.on(slide(2, 320.0), &scene(&items));
    assert_eq!(canvas.transform().zoom, 2.0);
    canvas.on(Input::Up(2), &scene(&items));
    canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(canvas.selection(), ["a"]);
    canvas.on(touch(3, 700.0), &scene(&items));
    canvas.on(Input::Up(3), &scene(&items));
    assert_eq!(canvas.selection(), [""; 0]);
}

#[test]
fn the_wheel_waits_for_a_drag_but_not_for_a_link() {
    let items = board();
    let mut canvas = open(&items);
    let wheel = || Input::Wheel {
        delta: [0.0, 50.0],
        unit: Unit::Pixel,
        zoom: false,
        at: [100.0; 2],
    };
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    canvas.on(to(60.0, 30.0), &scene(&items));
    assert_eq!(canvas.on(wheel(), &scene(&items)).changes, NONE);
    canvas.on(Input::Cancel(1), &scene(&items));
    canvas.on(Input::Down(press(100.0, 30.0)), &scene(&items));
    canvas.on(wheel(), &scene(&items));
    assert_eq!(canvas.transform().offset, [0.0, -50.0]);
    // The ports moved with the view, and the link still finds them.
    canvas.on(to(200.0, -20.0), &scene(&items));
    assert!(canvas.wire(&items).is_some_and(|(_, reached)| reached));
}

#[test]
fn arrows_go_to_the_nearest_item_and_shift_adds_it() {
    let items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Focus, &scene(&items));
    assert_eq!(canvas.current(), Some(&"a"));
    let right = Key::Arrow(Arrow::Right);
    let reply = key(&mut canvas, &items, right, PLAIN);
    assert!(reply.changes.contains(&Change::Select(vec!["b"])));
    key(&mut canvas, &items, right, SHIFT);
    assert_eq!(canvas.selection(), ["b", "c"]);
    assert_eq!(canvas.current(), Some(&"c"));
    key(&mut canvas, &items, right, PLAIN);
    assert_eq!(canvas.selection(), ["c"]);
    key(&mut canvas, &items, Key::Arrow(Arrow::Left), PLAIN);
    key(&mut canvas, &items, Key::Arrow(Arrow::Down), PLAIN);
    assert_eq!(canvas.selection(), ["d"]);
}

#[test]
fn an_arrow_brings_a_far_item_into_view() {
    let mut items = board();
    items.push(Item::new("far", "Far", [2000.0, 0.0, 100.0, 60.0]));
    let mut canvas = open(&items);
    canvas.select(["c"]);
    assert!(!canvas.sees(items[4].rect));
    assert_eq!(canvas.visible(&items).len(), 4);
    key(&mut canvas, &items, Key::Arrow(Arrow::Right), PLAIN);
    assert!(canvas.sees(items[4].rect));
    // The last place was left behind, and the current item is always drawn.
    let drawn: Vec<_> = canvas.visible(&items).iter().map(|item| item.key).collect();
    assert_eq!(drawn, ["far"]);
    canvas.on(
        Input::Wheel {
            delta: [5000.0, 0.0],
            unit: Unit::Pixel,
            zoom: false,
            at: [0.0; 2],
        },
        &scene(&items),
    );
    assert_eq!(canvas.visible(&items).len(), 1);
}

#[test]
fn alt_arrows_nudge_at_once_and_shift_goes_further() {
    let items = board();
    let mut canvas = open(&items);
    canvas.options.grid.step = 5.0;
    canvas.select(["a", "b"]);
    let down = Key::Arrow(Arrow::Down);
    let reply = key(&mut canvas, &items, down, ALT);
    let moved = vec![("b", [200.0, 5.0]), ("a", [0.0, 5.0])];
    assert!(reply.changes.contains(&Change::Move(moved)));
    let both = Modifiers { shift: true, ..ALT };
    let reply = key(&mut canvas, &items, down, both);
    let moved = vec![("b", [200.0, 50.0]), ("a", [0.0, 50.0])];
    assert!(reply.changes.contains(&Change::Move(moved)));
}

#[test]
fn the_view_follows_a_nudge_once_the_host_took_it() {
    let mut items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    // The item leaves through the left edge.
    let left = Key::Arrow(Arrow::Left);
    let both = Modifiers { shift: true, ..ALT };
    let rest = canvas.transform();
    for _ in 0..3 {
        let reply = key(&mut canvas, &items, left, both);
        assert!(matches!(reply.changes.as_slice(), [Change::Move(_)]));
        assert!(!canvas.follows(&items));
    }
    assert_eq!(canvas.transform(), rest);

    key(&mut canvas, &items, left, both);
    items[0].rect[0] = -10.0;
    assert!(canvas.follows(&items));
    let reply = canvas.on(Input::Follow, &scene(&items));
    assert!(matches!(reply.changes.as_slice(), [Change::View(_)]));
    assert!(canvas.frame(items[0].rect)[0] > 0.0);
    assert!(!canvas.follows(&items));
    // A held key may come before the host says so.
    key(&mut canvas, &items, left, both);
    items[0].rect[0] = -20.0;
    key(&mut canvas, &items, left, both);
    assert!(canvas.frame(items[0].rect)[0] > 0.0);
    // Another input means that people look elsewhere now.
    items[0].rect[0] = -900.0;
    canvas.on(Input::Down(press(700.0, 500.0)), &scene(&items));
    assert!(!canvas.follows(&items));
}

#[test]
fn the_view_comes_back_with_an_item_that_was_put_back() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    let far = |canvas: &mut Canvas<Key_>| {
        key(canvas, &items, Key::Enter, PLAIN);
        for _ in 0..200 {
            key(canvas, &items, Key::Arrow(Arrow::Right), SHIFT);
        }
        assert!(!canvas.sees(items[0].rect));
    };
    far(&mut canvas);
    key(&mut canvas, &items, Key::Escape, PLAIN);
    assert!(canvas.sees(items[0].rect));
    far(&mut canvas);
    let reply = key(&mut canvas, &items, Key::Enter, PLAIN);
    assert!(matches!(reply.changes.as_slice(), [Change::Move(_)]));
    // The host refused.
    assert!(canvas.follows(&items));
    canvas.on(Input::Follow, &scene(&items));
    assert!(canvas.sees(items[0].rect));
}

fn pull(canvas: &mut Canvas<Key_>, items: &[Item<Key_>], frames: f32) -> Reply<Key_> {
    canvas.on(Input::Pull { frames }, &scene(items))
}

#[test]
fn an_item_held_at_an_edge_pulls_the_view_along() {
    let items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    assert!(!canvas.pulls());
    canvas.on(to(400.0, 30.0), &scene(&items));
    assert!(!canvas.pulls());
    assert_eq!(pull(&mut canvas, &items, 1.0).changes, NONE);
    // Past the edge the view goes at full speed, here 18 a frame.
    canvas.on(to(900.0, 30.0), &scene(&items));
    assert!(canvas.pulls());
    let reply = pull(&mut canvas, &items, 2.0);
    assert!(matches!(reply.changes.as_slice(), [Change::View(_)]));
    assert_eq!(canvas.transform().offset, [-36.0, 0.0]);
    // The item stays under the pointer.
    assert_eq!(canvas.frame(canvas.rect(&items[0]))[0], 850.0);
    // A long pause between frames makes no leap.
    pull(&mut canvas, &items, 500.0);
    assert_eq!(canvas.transform().offset, [-90.0, 0.0]);
    let reply = canvas.on(Input::Up(1), &scene(&items));
    assert_eq!(reply.changes, [Change::Move(vec![("a", [940.0, 0.0])])]);
    assert!(!canvas.pulls());
}

#[test]
fn what_is_picked_up_at_an_edge_stays_until_it_goes_further_out() {
    let items = board();
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(20.0, 30.0)), &scene(&items));
    canvas.on(to(30.0, 30.0), &scene(&items));
    assert!(!canvas.pulls());
    canvas.on(to(10.0, 30.0), &scene(&items));
    assert!(canvas.pulls());
    canvas.on(
        Input::Key(Key::Escape, Modifiers::default()),
        &scene(&items),
    );
    assert!(!canvas.pulls());
    // A press that moves nothing pulls nothing either.
    canvas.options.read_only = true;
    canvas.on(Input::Down(press(50.0, 30.0)), &scene(&items));
    canvas.on(to(900.0, 30.0), &scene(&items));
    assert!(!canvas.pulls());
}

#[test]
fn a_lasso_a_handle_and_a_link_pull_the_view_too() {
    let mut items = board();
    items.push(
        Item::new("far", "Far", [900.0, 0.0, 100.0, 60.0]).port(Port::new(
            "in",
            "input",
            Side::Left,
        )),
    );
    // A lasso keeps its start on the items, and takes what comes into reach.
    let mut canvas = open(&items);
    canvas.on(Input::Down(press(520.0, 100.0)), &scene(&items));
    canvas.on(to(800.0, 10.0), &scene(&items));
    assert!(!canvas.is_selected(&"far"));
    for _ in 0..10 {
        pull(&mut canvas, &items, 1.0);
    }
    assert_eq!(canvas.lasso().map(|[x, ..]| x), Some(520.0 - 180.0));
    assert!(canvas.is_selected(&"far"));

    let mut canvas = open(&items);
    canvas.select(["b"]);
    canvas.on(Input::Down(press(300.0, 50.0)), &scene(&items));
    canvas.on(to(800.0, 50.0), &scene(&items));
    for _ in 0..10 {
        pull(&mut canvas, &items, 1.0);
    }
    assert_eq!(canvas.rect(&items[1]), [200.0, 0.0, 780.0, 60.0]);

    let mut canvas = open(&items);
    canvas.on(Input::Down(press(300.0, 30.0)), &scene(&items));
    canvas.on(to(795.0, 30.0), &scene(&items));
    assert_eq!(canvas.role(&end("far", "in")), Some(Role::Candidate));
    while canvas.to_canvas([805.0, 0.0])[0] < 895.0 {
        pull(&mut canvas, &items, 1.0);
    }
    let reply = canvas.on(Input::Up(1), &scene(&items));
    let link = Change::Link(end("b", "out"), end("far", "in"));
    assert_eq!(reply.changes, [link]);
}

#[test]
fn enter_starts_a_move_that_enter_keeps_and_escape_puts_back() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    let reply = key(&mut canvas, &items, Key::Enter, PLAIN);
    assert!(
        reply
            .say
            .is_some_and(|say| say.starts_with("Moving Source."))
    );
    let right = Key::Arrow(Arrow::Right);
    let reply = key(&mut canvas, &items, right, SHIFT);
    assert_eq!(reply.say.as_deref(), Some("10, 0"));
    assert!(reply.changes.iter().all(|change| !change.is_proposal()));
    key(&mut canvas, &items, Key::Arrow(Arrow::Down), PLAIN);
    assert_eq!(canvas.rect(&items[0])[..2], [10.0, 1.0]);
    let reply = key(&mut canvas, &items, Key::Enter, PLAIN);
    assert_eq!(reply.changes, [Change::Move(vec![("a", [10.0, 1.0])])]);
    assert_eq!(canvas.mode(), None);

    key(&mut canvas, &items, Key::Enter, PLAIN);
    key(&mut canvas, &items, right, PLAIN);
    let reply = key(&mut canvas, &items, Key::Escape, PLAIN);
    assert_eq!(reply.changes, NONE);
    assert_eq!(canvas.rect(&items[0]), items[0].rect);
    assert_eq!(canvas.selection(), ["a"]);
}

#[test]
fn leaving_the_canvas_ends_a_mode_and_lets_tab_through() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    key(&mut canvas, &items, Key::Enter, PLAIN);
    key(&mut canvas, &items, Key::Arrow(Arrow::Right), PLAIN);
    let reply = key(&mut canvas, &items, Key::Tab, PLAIN);
    assert!(!reply.handled);
    assert_eq!(canvas.mode(), None);
    key(&mut canvas, &items, Key::Enter, PLAIN);
    let reply = canvas.on(Input::Blur, &scene(&items));
    assert_eq!(reply.say.as_deref(), Some("Cancelled."));
    assert_eq!(canvas.mode(), None);
    assert_eq!(canvas.on(Input::Blur, &scene(&items)).say, None);
}

#[test]
fn shift_enter_resizes_only_what_can_be_resized() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    assert!(!key(&mut canvas, &items, Key::Enter, SHIFT).handled);
    canvas.select(["b"]);
    key(&mut canvas, &items, Key::Enter, SHIFT);
    assert_eq!(canvas.mode(), Some(Mode::Resize));
    key(&mut canvas, &items, Key::Arrow(Arrow::Right), SHIFT);
    let reply = key(&mut canvas, &items, Key::Arrow(Arrow::Up), PLAIN);
    assert_eq!(reply.say.as_deref(), Some("110 by 59"));
    let reply = key(&mut canvas, &items, Key::Enter, PLAIN);
    let rect = [200.0, 0.0, 110.0, 59.0];
    assert_eq!(reply.changes, [Change::Resize("b", rect)]);
}

#[test]
fn keys_draw_a_link_from_each_port_that_has_somewhere_to_go() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["b"]);
    let reply = key(&mut canvas, &items, Key::Char('c'), PLAIN);
    assert!(
        reply
            .say
            .is_some_and(|say| say.starts_with("Linking from Filter input."))
    );
    let reply = key(&mut canvas, &items, Key::Char('c'), PLAIN);
    assert!(
        reply
            .say
            .is_some_and(|say| say.starts_with("Linking from Filter output."))
    );
    // Enter waits until an arrow chose a port.
    key(&mut canvas, &items, Key::Enter, PLAIN);
    assert_eq!(canvas.mode(), Some(Mode::Link));
    let reply = key(&mut canvas, &items, Key::Arrow(Arrow::Right), PLAIN);
    assert_eq!(reply.say.as_deref(), Some("Sink input"));
    let reply = key(&mut canvas, &items, Key::Enter, PLAIN);
    assert_eq!(
        reply.changes,
        [Change::Link(end("b", "out"), end("c", "in"))]
    );
    assert_eq!(canvas.mode(), None);
    canvas.select(["d"]);
    canvas.on(
        Input::Inside {
            key: "d",
            reveal: false,
        },
        &scene(&items),
    );
    assert!(!key(&mut canvas, &items, Key::Char('c'), PLAIN).handled);
}

#[test]
fn keys_zoom_about_the_current_item_and_say_the_percent() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    canvas.on(Input::Focus, &scene(&items));
    let before = canvas.place([50.0, 30.0]);
    let reply = key(&mut canvas, &items, Key::Char('+'), PLAIN);
    assert_eq!(reply.say.as_deref(), Some("125%"));
    assert_eq!(canvas.place([50.0, 30.0]), before);
    key(&mut canvas, &items, Key::Char('0'), PLAIN);
    assert_eq!(canvas.percent(), 100.0);
    assert!(!key(&mut canvas, &items, Key::Char('+'), COMMAND).handled);
    canvas.on(Input::Zoom(Zoom::Fit), &scene(&items));
    for item in &items {
        let [x, y, w, h] = canvas.frame(item.rect);
        assert!(x >= 0.0 && y >= 0.0 && x + w <= 800.0 && y + h <= 600.0);
    }
}

#[test]
fn keys_pan_with_space_pages_or_nothing_to_select() {
    let items = board();
    let mut canvas = open(&items);
    key(&mut canvas, &items, Key::Space, PLAIN);
    key(&mut canvas, &items, Key::Arrow(Arrow::Right), PLAIN);
    assert_eq!(canvas.transform().offset, [-PAN_STEP, 0.0]);
    canvas.on(Input::SpaceUp, &scene(&items));
    key(&mut canvas, &items, Key::PageDown, PLAIN);
    assert_eq!(canvas.transform().offset, [-PAN_STEP, -540.0]);
    let mut empty = open(&[]);
    key(&mut empty, &[], Key::Arrow(Arrow::Up), PLAIN);
    assert_eq!(empty.transform().offset, [0.0, PAN_STEP]);
}

#[test]
fn keys_select_all_clear_and_delete_what_is_not_locked() {
    let mut items = board();
    items[0].locked = true;
    let mut canvas = open(&items);
    assert!(!key(&mut canvas, &items, Key::Escape, PLAIN).handled);
    assert!(!key(&mut canvas, &items, Key::Delete, PLAIN).handled);
    let reply = key(&mut canvas, &items, Key::Char('a'), COMMAND);
    assert_eq!(reply.say.as_deref(), Some("4 selected."));
    let reply = key(&mut canvas, &items, Key::Delete, PLAIN);
    assert_eq!(reply.changes, [Change::Delete(vec!["b", "c", "d"])]);
    assert_eq!(reply.say.as_deref(), Some("3 items deleted."));
    assert!(key(&mut canvas, &items, Key::Escape, PLAIN).handled);
    assert_eq!(canvas.selection(), [""; 0]);
}

#[test]
fn read_only_still_selects_and_looks_around() {
    let items = board();
    let mut canvas = open(&items);
    canvas.options.read_only = true;
    let reply = drag(&mut canvas, &items, [50.0, 30.0], [40.0, 0.0]);
    assert_eq!(reply.changes, NONE);
    assert_eq!(canvas.selection(), ["a"]);
    drag(&mut canvas, &items, [150.0, 100.0], [100.0, -50.0]);
    assert_eq!(canvas.selection(), ["b"]);
    for (pressed, modifiers) in [
        (Key::Enter, PLAIN),
        (Key::Enter, SHIFT),
        (Key::Arrow(Arrow::Left), ALT),
        (Key::Delete, PLAIN),
        (Key::Char('c'), PLAIN),
    ] {
        let reply = key(&mut canvas, &items, pressed, modifiers);
        assert_eq!(reply, Reply::default(), "{pressed:?}");
    }
    assert_eq!(canvas.target([110.0, 50.0], false, &items), Target::Surface);
}

#[test]
fn a_fitted_canvas_waits_for_a_size_and_for_items() {
    let items = board();
    let mut canvas = Canvas::new().fitted();
    canvas.on(Input::Surface([0.0; 4]), &scene(&items));
    assert_eq!(canvas.transform(), Transform::default());
    canvas.on(Input::Surface([0.0, 0.0, 300.0, 300.0]), &scene(&[]));
    assert_eq!(canvas.transform(), Transform::default());
    let surface = Input::Surface([0.0, 0.0, 300.0, 300.0]);
    let reply = canvas.on(surface.clone(), &scene(&items));
    assert!(matches!(reply.changes.as_slice(), [Change::View(view)] if view.zoom < 1.0));
    assert_eq!(canvas.on(surface, &scene(&items)).changes, NONE);
}

#[test]
fn a_field_in_an_item_selects_it_and_ends_a_mode() {
    let items = board();
    let mut canvas = open(&items);
    canvas.select(["a"]);
    key(&mut canvas, &items, Key::Enter, PLAIN);
    let inside = Input::Inside {
        key: "d",
        reveal: true,
    };
    let reply = canvas.on(inside, &scene(&items));
    assert_eq!(canvas.mode(), None);
    assert_eq!(reply.changes, [Change::Select(vec!["d"])]);
    assert_eq!(canvas.current(), Some(&"d"));
}

#[test]
fn dots_keep_their_distance_at_any_zoom_and_stay_on_the_canvas() {
    let items = board();
    let mut canvas = open(&items);
    for zoom in [0.1, 0.3, 0.5, 0.9, 1.0, 1.7, 2.0, 4.0] {
        canvas.view.on(viewport::Input::Set(Transform {
            offset: [7.0, -5.0],
            zoom,
        }));
        let (gap, [x, y]) = canvas.dots(24.0);
        assert!(gap > 11.9 && gap <= 24.1, "{zoom}: {gap}");
        assert!((0.0..gap).contains(&x) && (0.0..gap).contains(&y));
    }
    canvas.view.on(viewport::Input::Set(Transform::default()));
    assert_eq!(canvas.dots(24.0), (24.0, [0.0, 0.0]));
}
