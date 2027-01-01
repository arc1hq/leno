#![cfg(test)]
//! The viewport, lasso, movement, resize and connect bindings on their own.

use std::rc::Rc;

use gpui::{
    Bounds, Context, KeyUpEvent, Keystroke, Modifiers, MouseButton, PinchEvent, Pixels, Render,
    ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use leno::Rect;
use leno_gpui::{
    connect::Connect,
    lasso::Lasso,
    movement::{self, Movement},
    resize::{self, Handle, Limits, Resize},
    viewport::{self, Transform, Viewport},
};

type Cx<'a> = &'a mut VisualTestContext;

fn draw<V: Render>(
    cx: &mut TestAppContext,
    view: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (gpui::Entity<V>, Cx<'_>) {
    let (view, cx) = cx.add_window_view(view);
    cx.simulate_resize(size(px(500.), px(400.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn hover(cx: Cx, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.run_until_parked();
}

fn down(cx: Cx, x: f32, y: f32, button: MouseButton, modifiers: Modifiers) {
    hover(cx, x, y);
    cx.simulate_mouse_down(point(px(x), px(y)), button, modifiers);
    cx.run_until_parked();
}

fn slide(cx: Cx, x: f32, y: f32, button: MouseButton, modifiers: Modifiers) {
    cx.simulate_mouse_move(point(px(x), px(y)), button, modifiers);
    cx.run_until_parked();
}

fn up(cx: Cx, x: f32, y: f32, button: MouseButton) {
    cx.simulate_mouse_up(point(px(x), px(y)), button, Modifiers::default());
    cx.run_until_parked();
}

fn drag(cx: Cx, from: [f32; 2], to: [f32; 2]) {
    let plain = Modifiers::default();
    down(cx, from[0], from[1], MouseButton::Left, plain);
    slide(cx, to[0], to[1], MouseButton::Left, plain);
    up(cx, to[0], to[1], MouseButton::Left);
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

fn place([x, y, w, h]: Rect) -> gpui::Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

struct Map {
    view: Viewport,
    changes: usize,
}

impl Render for Map {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let send: viewport::Handler =
            Rc::new(move |_, _, cx| view.update(cx, |this, _| this.changes += 1));
        let far = div()
            .id("far")
            .debug_selector(|| "far".into())
            .size_full()
            .tab_index(0);
        let far = self
            .view
            .item("pin", [900., 10., 40., 40.], far, &send, window, cx);
        let surface = div().id("map").w(px(400.)).h(px(300.));
        self.view.bind(surface, "Map", &send, window).child(far)
    }
}

fn map(cx: &mut TestAppContext) -> (gpui::Entity<Map>, Cx<'_>) {
    draw(cx, |_, cx| Map {
        view: Viewport::new(cx),
        changes: 0,
    })
}

fn shown(view: &gpui::Entity<Map>, cx: Cx) -> Transform {
    view.read_with(cx, |v, _| v.view.view().transform())
}

#[gpui::test]
fn a_surface_pans_and_zooms_with_every_pointer(cx: &mut TestAppContext) {
    let (view, cx) = map(cx);
    drag(cx, [100., 100.], [130., 90.]);
    assert_eq!(shown(&view, cx).offset, [30., -10.]);
    let plain = Modifiers::default();
    down(cx, 100., 100., MouseButton::Middle, plain);
    slide(cx, 90., 100., MouseButton::Middle, plain);
    up(cx, 90., 100., MouseButton::Middle);
    assert_eq!(shown(&view, cx).offset, [20., -10.]);

    let wheel = |modifiers| ScrollEvent {
        position: point(px(120.), px(90.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(10.))),
        modifiers,
        ..Default::default()
    };
    cx.simulate_event(wheel(plain));
    assert_eq!(shown(&view, cx).offset, [20., 0.]);
    let before = view.read_with(cx, |v, _| v.view.view().to_canvas([120., 90.]));
    cx.simulate_event(wheel(Modifiers::control()));
    assert!(shown(&view, cx).zoom > 1.);
    cx.simulate_event(PinchEvent {
        position: point(px(120.), px(90.)),
        delta: 0.5,
        modifiers: plain,
        phase: TouchPhase::Moved,
    });
    let after = view.read_with(cx, |v, _| v.view.view().to_canvas([120., 90.]));
    assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
    assert!(view.read_with(cx, |v, _| v.changes) >= 5);
}

#[gpui::test]
fn a_surface_pans_and_zooms_with_keys_and_says_the_percent(cx: &mut TestAppContext) {
    let (view, cx) = map(cx);
    next(cx);
    keys(cx, "right");
    assert_eq!(shown(&view, cx).offset, [-64., 0.]);
    keys(cx, "left + 0 -");
    assert!((shown(&view, cx).zoom - 0.8).abs() < 0.001);
    let tree = tree(cx);
    assert!(tree.contains("Map") && tree.contains("80%"), "{tree}");
    // With Space held, the hand pans over anything.
    keys(cx, "space");
    let space = cx.update(|_, cx| Keystroke::parse_with_os("space", cx.platform_info().os));
    cx.simulate_event(KeyUpEvent {
        keystroke: space.unwrap(),
    });
    assert!(!view.read_with(cx, |v, _| v.view.view().panning()));
}

#[gpui::test]
fn focus_brings_an_item_into_view(cx: &mut TestAppContext) {
    let (view, cx) = map(cx);
    next(cx);
    // Only a key should move the view.
    keys(cx, "f13");
    next(cx);
    cx.run_until_parked();
    let x = shown(&view, cx).offset[0];
    assert!(x < -500., "{x}");
    let pin = cx.debug_bounds("far").unwrap();
    assert!(pin.right() <= px(400.));
}

struct Board {
    lasso: Lasso,
    selected: Vec<String>,
    accept: bool,
}

const SPOTS: [(&str, Rect); 2] = [("a", [20., 20., 50., 50.]), ("b", [120., 20., 50., 50.])];

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let send: leno_gpui::lasso::Handler = Rc::new(move |keys, _, cx| {
            view.update(cx, |this, _| {
                if this.accept {
                    this.selected = keys.to_vec();
                }
                this.accept
            })
        });
        let items = SPOTS.map(|(key, rect)| (key.to_owned(), rect)).to_vec();
        let surface = div().ml(px(10.)).w(px(300.)).h(px(200.));
        self.lasso.bind(surface, items, &self.selected, &send)
    }
}

fn board(cx: &mut TestAppContext) -> (gpui::Entity<Board>, Cx<'_>) {
    draw(cx, |_, _| Board {
        lasso: Lasso::new(),
        selected: vec![],
        accept: true,
    })
}

#[gpui::test]
fn a_lasso_selects_adds_clears_and_cancels(cx: &mut TestAppContext) {
    let (view, cx) = board(cx);
    let selected = |cx: Cx| view.read_with(cx, |v, _| v.selected.clone());
    drag(cx, [15., 100.], [60., 50.]);
    assert_eq!(selected(cx), ["a"]);
    assert!(tree(cx).contains("1 selected."));
    down(cx, 300., 100., MouseButton::Left, Modifiers::shift());
    slide(cx, 150., 60., MouseButton::Left, Modifiers::shift());
    let (rect, touches) = view.read_with(cx, |v, _| (v.lasso.rect(), v.lasso.touches("b")));
    assert_eq!(rect, Some([140., 60., 150., 40.]));
    assert_eq!(touches, Some(true));
    up(cx, 150., 60., MouseButton::Left);
    assert_eq!(selected(cx), ["a", "b"]);

    down(cx, 300., 100., MouseButton::Left, Modifiers::default());
    slide(cx, 250., 90., MouseButton::Left, Modifiers::default());
    keys(cx, "escape");
    assert_eq!(view.read_with(cx, |v, _| v.lasso.rect()), None);
    up(cx, 250., 90., MouseButton::Left);
    assert_eq!(selected(cx), ["a", "b"]);
    // A press on an item is the item's.
    drag(cx, [50., 50.], [250., 100.]);
    assert_eq!(selected(cx), ["a", "b"]);
    drag(cx, [300., 100.], [300., 100.]);
    assert_eq!(selected(cx), [""; 0]);
    view.update(cx, |v, _| v.accept = false);
    drag(cx, [15., 100.], [60., 50.]);
    assert_eq!(selected(cx), [""; 0]);
}

struct Desk {
    movement: Movement,
    items: Vec<movement::Item>,
    selected: Vec<String>,
    accept: bool,
    options: movement::Options,
}

impl Render for Desk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.movement
            .layout(&self.items, &self.selected, self.options);
        let view = cx.entity();
        let send: movement::Handler = Rc::new(move |change, _, cx| {
            view.update(cx, |this, _| {
                if this.accept {
                    for (key, [x, y]) in &change.positions {
                        for item in this.items.iter_mut().filter(|item| &item.key == key) {
                            item.rect[0] = *x;
                            item.rect[1] = *y;
                        }
                    }
                }
                this.accept
            })
        });
        let items = self.items.iter().map(|item| {
            let key = item.key.clone();
            let el = place(self.movement.rect(item))
                .id(gpui::SharedString::from(key.clone()))
                .role(gpui::Role::Group)
                .debug_selector(move || key);
            self.movement.item(el, &item.key, &send, cx)
        });
        div().size_full().relative().children(items)
    }
}

fn desk(cx: &mut TestAppContext) -> (gpui::Entity<Desk>, Cx<'_>) {
    draw(cx, |_, _| Desk {
        movement: Movement::new(),
        items: vec![
            movement::Item::new("a", "Lamp", [20., 20., 50., 50.]),
            movement::Item::new("b", "Book", [120., 20., 50., 50.]),
            movement::Item::new("c", "Glued", [300., 200., 50., 50.]).disabled(true),
        ],
        selected: vec![],
        accept: true,
        options: movement::Options {
            bounds: Some([0., 0., 500., 400.]),
            ..movement::Options::default()
        },
    })
}

fn left(cx: Cx, name: &'static str) -> [f32; 2] {
    let Bounds { origin, .. }: Bounds<Pixels> = cx.debug_bounds(name).unwrap();
    [origin.x.as_f32(), origin.y.as_f32()]
}

#[gpui::test]
fn items_move_by_pointer_together_and_onto_guides(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    let plain = Modifiers::default();
    down(cx, 40., 40., MouseButton::Left, plain);
    slide(cx, 44., 223., MouseButton::Left, plain);
    assert_eq!(left(cx, "a"), [24., 200.]);
    let (guides, dragging) = view.read_with(cx, |v, _| {
        (v.movement.guides(), v.movement.is_dragging("a"))
    });
    assert!(dragging && !guides.is_empty());
    slide(cx, 44., 143., MouseButton::Left, Modifiers::alt());
    assert_eq!(left(cx, "a"), [24., 123.]);
    up(cx, 44., 143., MouseButton::Left);
    assert_eq!(left(cx, "a"), [24., 123.]);
    assert!(tree(cx).contains("Lamp moved to 24, 123."));

    view.update(cx, |v, cx| {
        v.selected = vec!["a".into(), "b".into()];
        cx.notify();
    });
    cx.run_until_parked();
    down(cx, 150., 40., MouseButton::Left, plain);
    slide(cx, 20., 40., MouseButton::Left, Modifiers::alt());
    up(cx, 20., 40., MouseButton::Left);
    // The first to reach the edge stops both.
    assert_eq!((left(cx, "a"), left(cx, "b")), ([0., 123.], [96., 20.]));
    drag(cx, [320., 220.], [380., 220.]);
    assert_eq!(left(cx, "c"), [300., 200.]);
}

#[gpui::test]
fn items_move_by_arrow_keys_and_the_app_can_refuse(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    next(cx);
    keys(cx, "right shift-down");
    assert_eq!(left(cx, "a"), [21., 30.]);
    let json = tree(cx);
    assert!(json.contains("21, 30"), "{json}");
    view.update(cx, |v, _| v.accept = false);
    keys(cx, "right");
    assert_eq!(left(cx, "a"), [21., 30.]);
    assert!(!tree(cx).contains("22, 30"));
    let focus = view.read_with(cx, |v, _| v.movement.focus_handle("a").unwrap());
    assert!(cx.update(|window, _| focus.is_focused(window)));
}

#[gpui::test]
fn escape_and_a_removed_item_end_a_drag(cx: &mut TestAppContext) {
    let (view, cx) = desk(cx);
    let plain = Modifiers::default();
    down(cx, 40., 40., MouseButton::Left, plain);
    slide(cx, 80., 90., MouseButton::Left, plain);
    keys(cx, "escape");
    assert_eq!(left(cx, "a"), [20., 20.]);
    slide(cx, 90., 90., MouseButton::Left, plain);
    up(cx, 90., 90., MouseButton::Left);
    assert_eq!(left(cx, "a"), [20., 20.]);
    down(cx, 40., 40., MouseButton::Left, plain);
    slide(cx, 80., 90., MouseButton::Left, plain);
    view.update(cx, |v, cx| {
        v.items.remove(0);
        cx.notify();
    });
    cx.run_until_parked();
    up(cx, 80., 90., MouseButton::Left);
    drag(cx, [140., 40.], [140., 300.]);
    assert_eq!(left(cx, "b"), [120., 280.]);
}

struct Crop {
    resize: Resize,
    rect: Rect,
    accept: bool,
    options: resize::Options,
}

impl Render for Crop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resize.layout("Crop", self.rect, self.options);
        let view = cx.entity();
        let send: resize::Handler = Rc::new(move |change, _, cx| {
            view.update(cx, |this, _| {
                if this.accept {
                    this.rect = change.rect;
                }
                this.accept
            })
        });
        let rect = self.resize.rect();
        let body = place(rect).id("box").debug_selector(|| "box".into());
        let body = self.resize.handle(body, Handle::Move, &send, cx);
        let handles = Handle::AROUND.map(|handle| {
            let el = place(handle.area(rect, 6.)).id(handle.label());
            self.resize.handle(el, handle, &send, cx)
        });
        div().size_full().relative().child(body).children(handles)
    }
}

fn crop(cx: &mut TestAppContext) -> (gpui::Entity<Crop>, Cx<'_>) {
    draw(cx, |_, _| Crop {
        resize: Resize::new(),
        rect: [100., 100., 80., 60.],
        accept: true,
        options: resize::Options {
            limits: Limits {
                min: [20., 20.],
                bounds: Some([0., 0., 400., 300.]),
                ..Limits::default()
            },
            ..resize::Options::default()
        },
    })
}

fn rect(view: &gpui::Entity<Crop>, cx: Cx) -> Rect {
    view.read_with(cx, |v, _| v.rect)
}

#[gpui::test]
fn handles_resize_by_pointer_within_limits_and_keep_the_ratio_with_shift(cx: &mut TestAppContext) {
    let (view, cx) = crop(cx);
    drag(cx, [180., 130.], [220., 200.]);
    assert_eq!(rect(&view, cx), [100., 100., 120., 60.]);
    assert!(tree(cx).contains("Crop resized to 120 by 60."));
    let plain = Modifiers::default();
    down(cx, 220., 160., MouseButton::Left, plain);
    slide(cx, 280., 160., MouseButton::Left, Modifiers::shift());
    up(cx, 280., 160., MouseButton::Left);
    assert_eq!(rect(&view, cx), [100., 100., 180., 90.]);
    drag(cx, [100., 100.], [900., 900.]);
    assert_eq!(rect(&view, cx), [260., 170., 20., 20.]);
    drag(cx, [270., 180.], [900., 180.]);
    assert_eq!(rect(&view, cx), [380., 170., 20., 20.]);
    view.update(cx, |v, _| v.accept = false);
    drag(cx, [390., 180.], [200., 180.]);
    assert_eq!(rect(&view, cx), [380., 170., 20., 20.]);
    assert_eq!(left(cx, "box"), [380., 170.]);
}

#[gpui::test]
fn handles_resize_by_keys_and_have_names(cx: &mut TestAppContext) {
    let (view, cx) = crop(cx);
    next(cx);
    keys(cx, "right shift-down");
    assert_eq!(rect(&view, cx), [101., 110., 80., 60.]);
    let focus = |handle: Handle, cx: Cx| {
        let focus = view.read_with(cx, |v, _| v.resize.focus_handle(handle).unwrap());
        cx.update(|window, cx| focus.focus(window, cx));
        cx.run_until_parked();
    };
    focus(Handle::West, cx);
    keys(cx, "left");
    assert_eq!(rect(&view, cx), [100., 110., 81., 60.]);
    focus(Handle::SouthEast, cx);
    keys(cx, "shift-up");
    assert_eq!(rect(&view, cx), [100., 110., 81., 50.]);
    let json = tree(cx);
    for name in ["Crop", "Resize from the top edge", "81 by 50"] {
        assert!(json.contains(name), "{name}: {json}");
    }
}

#[gpui::test]
fn escape_and_disabling_put_a_box_back(cx: &mut TestAppContext) {
    let (view, cx) = crop(cx);
    let plain = Modifiers::default();
    down(cx, 180., 130., MouseButton::Left, plain);
    slide(cx, 240., 130., MouseButton::Left, plain);
    assert_eq!(
        view.read_with(cx, |v, _| (v.resize.rect()[2], v.resize.dragging())),
        (140., Some(Handle::East))
    );
    keys(cx, "escape");
    up(cx, 240., 130., MouseButton::Left);
    assert_eq!(rect(&view, cx)[2], 80.);
    down(cx, 180., 130., MouseButton::Left, plain);
    slide(cx, 240., 130., MouseButton::Left, plain);
    view.update(cx, |v, cx| {
        v.options.disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    up(cx, 240., 130., MouseButton::Left);
    assert_eq!(rect(&view, cx)[2], 80.);
    drag(cx, [180., 130.], [240., 130.]);
    assert_eq!(rect(&view, cx)[2], 80.);
}

struct Patch {
    connect: Connect,
    ports: Vec<&'static str>,
    links: Vec<(String, String)>,
    accept: bool,
}

const PORTS: [(&str, Rect); 4] = [
    ("out", [20., 50., 10., 10.]),
    ("in", [200., 50., 10., 10.]),
    ("low", [200., 150., 10., 10.]),
    ("busy", [110., 50., 10., 10.]),
];

impl Render for Patch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ports: Vec<_> = self
            .ports
            .iter()
            .map(|key| ((*key).to_owned(), format!("Port {key}").into()))
            .collect();
        let joins: leno_gpui::connect::Joins = Rc::new(|_, to| to != "busy");
        self.connect.layout(&ports, &joins, cx);
        let view = cx.entity();
        let send: leno_gpui::connect::Handler = Rc::new(move |from, to, _, cx| {
            view.update(cx, |this, _| {
                if this.accept {
                    this.links.push((from.to_owned(), to.to_owned()));
                }
                this.accept
            })
        });
        let spots = PORTS.iter().filter(|(key, _)| self.ports.contains(key));
        let ports: Vec<_> = spots
            .map(|(key, rect)| self.connect.port(place(*rect).id(*key), key, &send, window))
            .collect();
        div().size_full().relative().children(ports)
    }
}

fn patch(cx: &mut TestAppContext) -> (gpui::Entity<Patch>, Cx<'_>) {
    draw(cx, |_, _| Patch {
        connect: Connect::new(),
        ports: PORTS.map(|(key, _)| key).to_vec(),
        links: vec![],
        accept: true,
    })
}

#[gpui::test]
fn a_link_snaps_to_a_valid_port_by_pointer(cx: &mut TestAppContext) {
    let (view, cx) = patch(cx);
    let plain = Modifiers::default();
    down(cx, 25., 55., MouseButton::Left, plain);
    slide(cx, 112., 55., MouseButton::Left, plain);
    let wire = view.read_with(cx, |v, _| v.connect.wire()).unwrap();
    assert_eq!(
        (wire.to, wire.start, wire.end),
        (None, [25., 55.], [112., 55.])
    );
    slide(cx, 190., 60., MouseButton::Left, plain);
    let wire = view.read_with(cx, |v, _| v.connect.wire()).unwrap();
    assert_eq!((wire.to.as_deref(), wire.end), (Some("in"), [205., 55.]));
    up(cx, 190., 60., MouseButton::Left);
    let links = |cx: Cx| view.read_with(cx, |v, _| v.links.clone());
    assert_eq!(links(cx), [("out".to_owned(), "in".to_owned())]);
    assert!(tree(cx).contains("Port out to Port in."));
    drag(cx, [25., 55.], [112., 55.]);
    down(cx, 25., 55., MouseButton::Left, plain);
    slide(cx, 200., 55., MouseButton::Left, plain);
    keys(cx, "escape");
    up(cx, 200., 55., MouseButton::Left);
    assert_eq!(links(cx).len(), 1);
    down(cx, 25., 55., MouseButton::Left, plain);
    slide(cx, 200., 55., MouseButton::Left, plain);
    view.update(cx, |v, cx| {
        v.ports.remove(0);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.connect.wire()).is_none());
}

#[gpui::test]
fn a_link_is_drawn_with_keys_and_tab_lets_go(cx: &mut TestAppContext) {
    let (view, cx) = patch(cx);
    next(cx);
    keys(cx, "enter right");
    assert!(tree(cx).contains("Port in"));
    keys(cx, "down enter");
    let links = |cx: Cx| view.read_with(cx, |v, _| v.links.clone());
    assert_eq!(links(cx), [("out".to_owned(), "low".to_owned())]);
    keys(cx, "enter right tab");
    assert!(view.read_with(cx, |v, _| v.connect.wire()).is_none());
    view.update(cx, |v, _| v.accept = false);
    keys(cx, "enter right enter");
    assert_eq!(links(cx).len(), 1);
    assert!(view.read_with(cx, |v, _| v.connect.wire()).is_none());
}
