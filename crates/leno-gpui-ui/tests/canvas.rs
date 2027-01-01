#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Modifiers, MouseButton, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Canvas,
    canvas::{Background, Change, End, Item, Limits, Mode, Model, Options, Port, Side},
    theme,
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Graph {
    model: Model,
    items: Vec<Item>,
    links: Vec<(End, End)>,
    options: Options,
    background: Background,
    controls: bool,
    rtl: bool,
    dark: bool,
    accept: bool,
    zooms: Vec<f32>,
}

impl Graph {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let limits = Limits {
            min: [40., 40.],
            ..Limits::default()
        };
        Self {
            model: Model::new(cx),
            items: vec![
                Item::new("a", "Source", [20., 60., 100., 60.]).port(Port::new(
                    "out",
                    "image",
                    Side::Right,
                )),
                Item::new("b", "Filter", [220., 60., 100., 60.])
                    .resizable(limits)
                    .port(Port::new("in", "input", Side::Left)),
                Item::new("far", "Far", [3000., 60., 100., 60.]),
            ],
            links: vec![],
            options: Options::default(),
            background: Background::Dots,
            controls: true,
            rtl: false,
            dark: false,
            accept: true,
            zooms: vec![],
        }
    }

    fn apply(&mut self, change: &Change) -> bool {
        if !self.accept {
            return false;
        }
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moves) => {
                for (key, [x, y]) in moves {
                    for item in self.items.iter_mut().filter(|item| &item.key == key) {
                        (item.rect[0], item.rect[1]) = (*x, *y);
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

impl Render for Graph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let mut zooms = vec![];
        let canvas = Canvas::new(theme(self.dark), "graph", "Filters")
            .options(self.options)
            .background(self.background)
            .controls(self.controls)
            .rtl(self.rtl)
            .items(&self.items)
            .links(&self.links)
            .joins(|from, to| from.port == "out" && to.port == "in")
            .on_change(move |change, _, cx| view.update(cx, |this, _| this.apply(change)))
            .build(
                &self.model,
                |item, zoom, _, _| {
                    zooms.push(zoom);
                    div().p(px(12. * zoom)).child(item.name.clone())
                },
                window,
                cx,
            );
        self.zooms = zooms;
        div().size_full().child(canvas)
    }
}

type Cx<'a> = &'a mut VisualTestContext;

fn open(cx: &mut TestAppContext) -> (Entity<Graph>, Cx<'_>) {
    let (view, cx) = cx.add_window_view(Graph::new);
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn read<R>(view: &Entity<Graph>, cx: Cx, read: impl FnOnce(&Graph) -> R) -> R {
    view.read_with(cx, |graph, _| read(graph))
}

fn change(view: &Entity<Graph>, cx: Cx, change: impl FnOnce(&mut Graph)) {
    view.update(cx, |graph, cx| {
        change(graph);
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(cx: Cx, part: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(part)
}

fn down(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.simulate_mouse_down(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn slide(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), MouseButton::Left, Modifiers::alt());
    cx.run_until_parked();
}

fn up(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_up(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn click(cx: Cx, part: &'static str) {
    let at = bounds(cx, part).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn keys(cx: Cx, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn next(cx: Cx) {
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

fn tree(cx: Cx) -> String {
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

#[gpui::test]
fn people_move_link_and_resize_what_they_see(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!(bounds(cx, "canvas:far").is_none());
    down(cx, 60., 90.);
    slide(cx, 70., 110.);
    assert_eq!(
        bounds(cx, "canvas:a").unwrap().origin,
        point(px(30.), px(80.))
    );
    up(cx, 70., 110.);
    assert_eq!(read(&view, cx, |v| v.items[0].rect[1]), 80.);

    let port = bounds(cx, "graph-a-out").unwrap().center();
    assert_eq!(port, point(px(130.), px(110.)));
    down(cx, 130., 110.);
    slide(cx, 214., 92.);
    assert!(bounds(cx, "graph-lines").is_some());
    up(cx, 214., 92.);
    assert!(bounds(cx, "graph-lines").is_none());
    let links = read(&view, cx, |v| v.links.clone());
    assert_eq!(links, [(End::new("a", "out"), End::new("b", "in"))]);

    down(cx, 350., 200.);
    slide(cx, 280., 100.);
    let lasso = bounds(cx, "graph-lasso").unwrap();
    assert_eq!(lasso.size, size(px(70.), px(100.)));
    up(cx, 280., 100.);
    down(cx, 320., 120.);
    slide(cx, 360., 150.);
    up(cx, 360., 150.);
    let rect = read(&view, cx, |v| v.items[1].rect);
    assert_eq!(rect, [220., 60., 140., 90.]);
}

#[gpui::test]
fn a_mode_says_what_its_keys_do(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    next(cx);
    keys(cx, "right");
    let ring = bounds(cx, "graph-focus").unwrap();
    assert_eq!(ring, bounds(cx, "canvas:b").unwrap());
    assert!(bounds(cx, "graph-hint").is_none());
    for (key, mode) in [
        ("enter", Mode::Move),
        ("shift-enter", Mode::Resize),
        ("c", Mode::Link),
    ] {
        if mode == Mode::Link {
            keys(cx, "left");
        }
        keys(cx, key);
        assert_eq!(read(&view, cx, |v| v.model.view().mode()), Some(mode));
        assert!(bounds(cx, "graph-hint").is_some(), "{key}");
        keys(cx, "escape");
        assert!(bounds(cx, "graph-hint").is_none(), "{key}");
    }
    keys(cx, "right enter down enter");
    assert_eq!(read(&view, cx, |v| v.items[1].rect[1]), 61.);
}

#[gpui::test]
fn zoom_buttons_share_one_stop_and_leave_the_surface_alone(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let percent = |cx: Cx| read(&view, cx, |v| v.model.view().percent());
    click(cx, "graph-zoom-in");
    assert_eq!(percent(cx), 125.);
    assert_eq!(read(&view, cx, |v| v.zooms.clone()), [1.25, 1.25]);
    let json = tree(cx);
    for part in ["Zoom in", "Zoom out", "Zoom to fit", "125%, zoom to 100%"] {
        assert!(json.contains(part), "{part}");
    }
    click(cx, "graph-zoom-actual");
    assert_eq!(percent(cx), 100.);
    click(cx, "graph-zoom-out");
    assert_eq!(percent(cx), 80.);
    click(cx, "graph-zoom-fit");
    assert!(bounds(cx, "canvas:far").is_some());
    assert!(percent(cx) < 30.);
    assert_eq!(read(&view, cx, |v| v.model.view().selection().len()), 0);
    // The arrows move between the buttons, not between the items.
    keys(cx, "left left left enter");
    assert!(percent(cx) < 20.);
    assert_eq!(read(&view, cx, |v| v.model.view().selection().len()), 0);
    change(&view, cx, |v| v.rtl = true);
    let [out, fit] = ["graph-zoom-out", "graph-zoom-fit"].map(|key| bounds(cx, key).unwrap());
    assert!(out.left() > fit.right() && fit.left() > px(300.));
    change(&view, cx, |v| v.controls = false);
    assert!(bounds(cx, "graph-zoom").is_none());
}

#[gpui::test]
fn a_refused_or_read_only_canvas_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let start = read(&view, cx, |v| v.items.clone());
    let attempt = |cx: Cx| {
        down(cx, 60., 90.);
        slide(cx, 90., 150.);
        up(cx, 90., 150.);
        keys(cx, "alt-right delete");
    };
    change(&view, cx, |v| v.accept = false);
    attempt(cx);
    assert_eq!(read(&view, cx, |v| v.items.clone()), start);
    assert_eq!(
        read(&view, cx, |v| v.model.view().rect(&v.items[0])[0]),
        20.
    );
    change(&view, cx, |v| {
        v.accept = true;
        v.options.read_only = true;
        v.background = Background::Plain;
        v.dark = true;
    });
    attempt(cx);
    assert_eq!(read(&view, cx, |v| v.items.clone()), start);
    assert_eq!(
        read(&view, cx, |v| v.model.view().selection().to_vec()),
        ["a"]
    );
}

#[gpui::test]
fn removing_the_current_item_keeps_the_keyboard_on_the_canvas(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    next(cx);
    keys(cx, "right enter right");
    change(&view, cx, |v| drop(v.items.remove(1)));
    assert!(bounds(cx, "graph-hint").is_none());
    keys(cx, "left");
    assert_eq!(
        read(&view, cx, |v| v.model.view().selection().to_vec()),
        ["a"]
    );
}
