#![cfg(test)]

use std::{rc::Rc, time::Duration};

use gpui::{
    Context, Entity, Focusable, KeyUpEvent, Keystroke, Modifiers, MouseButton, Render, ScrollDelta,
    ScrollEvent, SharedString, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    Window, div, point, prelude::*, px, size,
};
use leno::Side;
use leno_gpui::{
    canvas::{Canvas, Change, End, Handler, Item, Joins, Limits, Mode, Options, Port, Zoom},
    choices::{self, Status},
    input::{Editor, Input},
};

struct Board {
    canvas: Canvas,
    items: Vec<Item>,
    links: Vec<(End, End)>,
    editor: Entity<Editor>,
    options: Options,
    accept: bool,
    outer_keys: Vec<String>,
    pressed: usize,
}

impl Board {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let port = |key: &str, side| Port::new(key, key, side);
        Self {
            canvas: Canvas::new(cx),
            items: vec![
                Item::new("a", "Source", [20., 20., 100., 60.]).port(port("out", Side::Right)),
                Item::new("b", "Filter", [200., 20., 100., 60.])
                    .port(port("in", Side::Left))
                    .resizable(Limits {
                        min: [40., 40.],
                        ..Limits::default()
                    }),
                Item::new("c", "Note", [20., 200., 100., 60.]),
                Item::new("far", "Far", [2000., 20., 100., 60.]),
            ],
            links: vec![],
            editor: cx.new(|cx| Editor::new("hello", window, cx)),
            options: Options::default(),
            accept: true,
            outer_keys: vec![],
            pressed: 0,
        }
    }

    fn apply(&mut self, change: &Change) -> bool {
        if !self.accept {
            return false;
        }
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moved) => {
                for (key, [x, y]) in moved {
                    for item in self.items.iter_mut().filter(|item| &item.key == key) {
                        item.rect[0] = *x;
                        item.rect[1] = *y;
                    }
                }
            }
            Change::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| &item.key == key) {
                    item.rect = *rect;
                }
            }
            Change::Link(from, to) => self.links.push((from.clone(), to.clone())),
            Change::Delete(keys) => self.items.retain(|item| !keys.contains(&item.key)),
        }
        true
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let send: Handler =
            Rc::new(move |change, _, cx| view.update(cx, |this, _| this.apply(change)));
        let joins: Joins = Rc::new(|from, to| from.item != to.item);
        let canvas = self.canvas.clone();
        canvas.layout(&self.items, &joins, self.options);
        let surface = div().id("board").size_full();
        let surface = canvas.bind(surface, "Board", &send, window, cx);
        let keys: Vec<String> = (canvas.view().visible(&self.items).into_iter())
            .map(|item| item.key.clone())
            .collect();
        let items: Vec<_> = self
            .items
            .iter()
            .filter(|item| keys.contains(&item.key))
            .map(|item| {
                let field = (item.key == "c").then(|| {
                    Input::new("field", "Text")
                        .build(&self.editor, window, cx)
                        .h(px(20.))
                });
                let button = (item.key == "b").then(|| {
                    let count = cx.listener(|this, _, _, _| this.pressed += 1);
                    let button = div().id("button").size(px(20.));
                    choices::button(button, Status::Enabled, count)
                });
                let content = div().size_full().children(field).children(button);
                canvas.item(item, content, &send, window, cx)
            })
            .collect();
        div()
            .size_full()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, _| {
                this.outer_keys.push(event.keystroke.key.clone());
            }))
            .child(surface.children(items))
    }
}

type Cx<'a> = &'a mut VisualTestContext;

fn open(cx: &mut TestAppContext) -> (Entity<Board>, Cx<'_>) {
    let (view, cx) = cx.add_window_view(Board::new);
    cx.simulate_resize(size(px(500.), px(400.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn read<R>(view: &Entity<Board>, cx: Cx, read: impl FnOnce(&Board) -> R) -> R {
    view.read_with(cx, |board, _| read(board))
}

fn selection(view: &Entity<Board>, cx: Cx) -> Vec<String> {
    read(view, cx, |v| v.canvas.view().selection().to_vec())
}

fn down(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.simulate_mouse_down(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn slide(cx: Cx, x: f32, y: f32, modifiers: Modifiers) {
    cx.simulate_mouse_move(point(px(x), px(y)), MouseButton::Left, modifiers);
    cx.run_until_parked();
}

fn up(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_up(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn drag(cx: Cx, from: [f32; 2], to: [f32; 2]) {
    down(cx, from[0], from[1]);
    slide(cx, to[0], to[1], Modifiers::alt());
    up(cx, to[0], to[1]);
}

fn keys(cx: Cx, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn focus(view: &Entity<Board>, cx: Cx) {
    let canvas = read(view, cx, |v| v.canvas.clone());
    cx.update(|window, cx| canvas.focus_handle().focus(window, cx));
    cx.run_until_parked();
}

fn is_focused(view: &Entity<Board>, cx: Cx) -> bool {
    let canvas = read(view, cx, |v| v.canvas.clone());
    cx.update(|window, _| canvas.focus_handle().is_focused(window))
}

fn tree(cx: Cx) -> String {
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

#[gpui::test]
fn each_press_reaches_one_behavior(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    // An item moves.
    drag(cx, [40., 40.], [50., 60.]);
    assert_eq!(read(&view, cx, |v| v.items[0].rect), [30., 40., 100., 60.]);
    assert_eq!(selection(&view, cx), ["a"]);
    assert!(is_focused(&view, cx));
    // A port links.
    drag(cx, [130., 70.], [196., 52.]);
    let links = read(&view, cx, |v| v.links.clone());
    assert_eq!(links, [(End::new("a", "out"), End::new("b", "in"))]);
    assert!(tree(cx).contains("Source out to Filter in."));
    // The surface selects.
    drag(cx, [180., 120.], [250., 60.]);
    assert_eq!(selection(&view, cx), ["b"]);
    // A handle of the selected item resizes.
    drag(cx, [300., 60.], [340., 60.]);
    assert_eq!(read(&view, cx, |v| v.items[1].rect), [200., 20., 140., 60.]);
    assert_eq!(
        read(&view, cx, |v| v.canvas.view().transform().offset),
        [0., 0.]
    );
}

#[gpui::test]
fn a_field_in_an_item_keeps_its_press_and_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    drag(cx, [30., 210.], [90., 212.]);
    assert_eq!(read(&view, cx, |v| v.items[2].rect[0]), 20.);
    let editor = read(&view, cx, |v| v.editor.clone());
    let focused = cx.update(|window, cx| editor.focus_handle(cx).is_focused(window));
    assert!(focused);
    // Its item is the selected one, and Backspace deletes text, not the item.
    assert_eq!(selection(&view, cx), ["c"]);
    keys(cx, "backspace + c left");
    assert_eq!(read(&view, cx, |v| v.items.len()), 4);
    assert_eq!(read(&view, cx, |v| v.canvas.view().percent()), 100.);
    assert_eq!(read(&view, cx, |v| v.canvas.view().mode()), None);
    // Escape goes back to the canvas, and F2 into the field.
    keys(cx, "escape");
    assert!(is_focused(&view, cx));
    assert_eq!(selection(&view, cx), ["c"]);
    keys(cx, "f2");
    assert!(cx.update(|window, cx| editor.focus_handle(cx).is_focused(window)));
}

#[gpui::test]
fn a_button_in_an_item_keeps_its_press(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let pressed = |cx: Cx| read(&view, cx, |v| (v.pressed, v.items[1].rect[0]));
    drag(cx, [205., 25.], [205., 25.]);
    assert_eq!(pressed(cx), (1, 200.));
    drag(cx, [205., 25.], [260., 90.]);
    assert_eq!(pressed(cx), (1, 200.));
    assert!(!read(&view, cx, |v| v.canvas.view().is_pressed()));
    // Beside the button, the item moves as ever, and the button stays usable.
    drag(cx, [250., 50.], [260., 50.]);
    assert_eq!(pressed(cx), (1, 210.));
    drag(cx, [215., 25.], [215., 25.]);
    assert_eq!(pressed(cx), (2, 210.));
    // The middle button pans over anything.
    let at = point(px(215.), px(25.));
    cx.simulate_mouse_down(at, MouseButton::Middle, Modifiers::default());
    assert!(read(&view, cx, |v| v.canvas.view().is_pressed()));
    cx.simulate_mouse_up(at, MouseButton::Middle, Modifiers::default());
}

#[gpui::test]
fn an_item_covers_the_controls_behind_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |v, cx| {
        v.items
            .push(Item::new("top", "Top", [190., 10., 100., 60.]));
        cx.notify();
    });
    cx.run_until_parked();
    drag(cx, [205., 25.], [205., 25.]);
    assert_eq!(read(&view, cx, |v| v.pressed), 0);
    assert_eq!(selection(&view, cx), ["top"]);
    drag(cx, [205., 25.], [205., 125.]);
    assert_eq!(read(&view, cx, |v| v.items[4].rect[1]), 110.);
    drag(cx, [205., 25.], [205., 25.]);
    assert_eq!(read(&view, cx, |v| v.pressed), 1);
}

fn offset(view: &Entity<Board>, cx: Cx) -> [f32; 2] {
    read(view, cx, |v| v.canvas.view().transform().offset)
}

#[gpui::test]
fn the_view_follows_a_nudge_only_when_it_is_accepted(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    view.update(cx, |v, _| v.accept = false);
    keys(cx, "shift-alt-left shift-alt-left shift-alt-left");
    assert_eq!(offset(&view, cx), [0., 0.]);
    view.update(cx, |v, _| v.accept = true);
    keys(cx, "shift-alt-left shift-alt-left shift-alt-left");
    assert_eq!(read(&view, cx, |v| v.items[0].rect[0]), -10.);
    let shown = cx.debug_bounds("canvas:a").unwrap().origin.x;
    assert_eq!(shown, px(32.), "after the last key too");
}

#[gpui::test]
fn an_item_held_at_an_edge_pulls_the_view_while_it_rests(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let tick = |cx: Cx| {
        cx.executor().advance_clock(Duration::from_secs(1) / 60);
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    };
    down(cx, 70., 50.);
    slide(cx, 250., 50., Modifiers::alt());
    tick(cx);
    assert_eq!(offset(&view, cx), [0., 0.]);
    slide(cx, 600., 50., Modifiers::alt());
    tick(cx);
    tick(cx);
    let [x, y] = offset(&view, cx);
    assert!((x + 36.).abs() < 0.1 && y == 0., "{x}, {y}");
    assert_eq!(cx.debug_bounds("canvas:a").unwrap().origin.x, px(550.));
    up(cx, 600., 50.);
    let moved = read(&view, cx, |v| v.items[0].rect[0]);
    assert!((moved - 586.).abs() < 1.1, "{moved}");
    tick(cx);
    assert_eq!(offset(&view, cx), [x, y]);
}

#[gpui::test]
fn keys_select_move_resize_and_link(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    keys(cx, "right");
    assert_eq!(selection(&view, cx), ["b"]);
    keys(cx, "enter shift-down right enter");
    let rect = |cx: Cx| read(&view, cx, |v| v.items[1].rect);
    assert_eq!(rect(cx), [201., 30., 100., 60.]);
    assert!(tree(cx).contains("Filter moved to 201, 30."));
    keys(cx, "shift-enter shift-right escape");
    assert_eq!(rect(cx), [201., 30., 100., 60.]);
    keys(cx, "shift-enter shift-right enter alt-up");
    assert_eq!(rect(cx), [201., 29., 110., 60.]);
    keys(cx, "left c right enter");
    assert_eq!(read(&view, cx, |v| v.links.len()), 1);
    // Keys that mean nothing here go on to the app.
    keys(cx, "x");
    assert_eq!(read(&view, cx, |v| v.outer_keys.clone()), ["x"]);
}

#[gpui::test]
fn tab_ends_a_mode_and_leaves_through_the_fields(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    keys(cx, "right enter right");
    assert_eq!(
        read(&view, cx, |v| v.canvas.view().mode()),
        Some(Mode::Move)
    );
    keys(cx, "tab");
    assert_eq!(read(&view, cx, |v| v.canvas.view().mode()), None);
    assert_eq!(read(&view, cx, |v| v.items[1].rect[0]), 200.);
    keys(cx, "enter right");
    cx.update(Window::focus_next);
    cx.run_until_parked();
    assert!(!is_focused(&view, cx));
    assert_eq!(read(&view, cx, |v| v.canvas.view().mode()), None);
    assert!(tree(cx).contains("Cancelled."));
}

#[gpui::test]
fn a_refused_change_is_not_announced(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |v, _| v.accept = false);
    drag(cx, [40., 40.], [50., 60.]);
    assert_eq!(read(&view, cx, |v| v.items[0].rect[0]), 20.);
    assert!(!tree(cx).contains("moved to"));
    keys(cx, "delete");
    assert_eq!(read(&view, cx, |v| v.items.len()), 4);
    view.update(cx, |v, _| v.accept = true);
    keys(cx, "delete");
    assert_eq!(read(&view, cx, |v| v.items.len()), 3);
    assert!(tree(cx).contains("Source deleted."));
    assert!(is_focused(&view, cx));
    keys(cx, "right");
    assert_eq!(selection(&view, cx).len(), 1);
}

#[gpui::test]
fn escape_and_a_removed_item_end_a_drag(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    down(cx, 40., 40.);
    slide(cx, 90., 140., Modifiers::default());
    keys(cx, "escape");
    assert_eq!(cx.debug_bounds("canvas:a").unwrap().origin.x, px(20.));
    slide(cx, 95., 140., Modifiers::default());
    up(cx, 95., 140.);
    assert_eq!(read(&view, cx, |v| v.items[0].rect[0]), 20.);
    down(cx, 40., 40.);
    slide(cx, 90., 140., Modifiers::default());
    view.update(cx, |v, cx| {
        v.items.remove(0);
        cx.notify();
    });
    cx.run_until_parked();
    up(cx, 90., 140.);
    // The next press works.
    drag(cx, [250., 50.], [250., 90.]);
    assert_eq!(read(&view, cx, |v| v.items[0].rect[1]), 60.);
}

#[gpui::test]
fn space_and_the_wheel_move_the_view_and_far_items_are_not_drawn(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!(cx.debug_bounds("canvas:far").is_none());
    focus(&view, cx);
    keys(cx, "space");
    drag(cx, [40., 40.], [60., 40.]);
    let space = cx.update(|_, cx| Keystroke::parse_with_os("space", cx.platform_info().os));
    cx.simulate_event(KeyUpEvent {
        keystroke: space.unwrap(),
    });
    assert_eq!(cx.debug_bounds("canvas:a").unwrap().origin.x, px(40.));
    assert_eq!(read(&view, cx, |v| v.items[0].rect[0]), 20.);
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-1800.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("canvas:far").is_some());
    // The item that the keyboard is on stays for a screen reader.
    assert!(cx.debug_bounds("canvas:a").is_some());
    assert!(cx.debug_bounds("canvas:b").is_none());
}

#[gpui::test]
fn a_finger_moves_an_item(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    for (phase, x) in [
        (TouchPhase::Started, 50.),
        (TouchPhase::Moved, 70.),
        (TouchPhase::Moved, 90.),
        (TouchPhase::Ended, 90.),
    ] {
        cx.simulate_event(TouchEvent {
            id: TouchId(1),
            position: point(px(x), px(50.)),
            phase,
            predicted_position: None,
            force: None,
        });
        cx.run_until_parked();
    }
    let x = read(&view, cx, |v| v.items[0].rect[0]);
    assert!(x > 40., "{x}");
}

#[gpui::test]
fn the_canvas_and_its_items_have_roles_names_and_states(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |v, cx| {
        v.items[0].locked = true;
        v.options.read_only = true;
        cx.notify();
    });
    cx.run_until_parked();
    focus(&view, cx);
    keys(cx, "right");
    let json = tree(cx);
    for part in [
        "Board",
        "Read only",
        "Source",
        "Locked",
        "ListBox",
        "ListBoxOption",
        "selected",
        "active_descendant_focus",
    ] {
        assert!(json.contains(part), "{part}: {json}");
    }
    keys(cx, "enter");
    assert_eq!(read(&view, cx, |v| v.canvas.view().mode()), None);
}

#[gpui::test]
fn the_app_can_zoom_and_fit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let canvas = read(&view, cx, |v| v.canvas.clone());
    let send: Handler = Rc::new(|_, _, _| true);
    cx.update(|window, cx| canvas.zoom(Zoom::In, &send, window, cx));
    cx.run_until_parked();
    assert_eq!(read(&view, cx, |v| v.canvas.view().percent()), 125.);
    assert!(tree(cx).contains("125%"));
    cx.update(|window, cx| canvas.zoom(Zoom::Fit, &send, window, cx));
    cx.run_until_parked();
    let far = cx.debug_bounds("canvas:far").unwrap();
    assert!(far.right() <= px(500.));
    let name: SharedString = "a".into();
    cx.update(|window, _| canvas.select([name.to_string()], window));
    assert_eq!(selection(&view, cx), ["a"]);
}
