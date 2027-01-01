use gpui::{
    Bounds, Context, FocusHandle, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext,
    TouchEvent, TouchId, TouchPhase, VisualTestContext, Window, div, point, prelude::*, px,
    relative, size,
};
use leno_gpui::area::{Area, Change, Steps};

const THUMB: f32 = 20.;

struct Fixture {
    area: Area,
    root: FocusHandle,
    /// The handler puts back anything above this on the vertical axis.
    ceiling: f32,
    log: Vec<(Change, [f32; 2])>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [x, y] = self.area.position();
        let [pan, gain] = self.area.value();
        let thumb = div()
            .id("thumb")
            .debug_selector(|| "thumb".into())
            .aria_label("Pan and gain")
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .ml(px(-THUMB / 2.))
            .mt(px(-THUMB / 2.))
            .size(px(THUMB));
        let surface = div()
            .id("surface")
            .debug_selector(|| "surface".into())
            .aria_label("Mix")
            .relative()
            .w(px(200.))
            .h(px(100.))
            .child(
                self.area
                    .thumb(thumb, format!("Pan {pan}, gain {gain}"), listen(cx)),
            );
        div()
            .size_full()
            .track_focus(&self.root)
            .p(px(100.))
            .child(self.area.control(surface, listen(cx)))
    }
}

fn listen(
    cx: &Context<Fixture>,
) -> impl Fn(Change, [f32; 2], &mut Window, &mut gpui::App) + 'static {
    let view = cx.weak_entity();
    move |change, [x, y], _, cx| {
        view.update(cx, |this, _| {
            this.log.push((change, [x, y]));
            if y > this.ceiling {
                this.area.set_value([x, this.ceiling]);
            }
        })
        .ok();
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    area: Area,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&Area)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            let axis = Steps::new(0., 100., 1.);
            let area = Area::new("mix", [50., 50.], axis, axis, cx);
            change(&area);
            Fixture {
                area,
                root,
                ceiling: 100.,
                log: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.run_until_parked();
        let area = view.read_with(cx, |this, _| this.area.clone());
        Self { view, area, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    /// The point on the surface that stands for this value.
    fn at(&mut self, x: f32, y: f32) -> Point<Pixels> {
        let surface = self.rect("surface");
        point(surface.left() + px(x * 2.), surface.top() + px(100. - y))
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    }

    fn drag(&mut self, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }

    fn touch(&mut self, phase: TouchPhase, position: Point<Pixels>) {
        self.cx.simulate_event(TouchEvent {
            id: TouchId(1),
            position,
            phase,
            predicted_position: None,
            force: None,
        });
    }

    fn log(&mut self) -> Vec<(Change, [f32; 2])> {
        self.view
            .update(self.cx, |this, _| std::mem::take(&mut this.log))
    }

    fn focused(&mut self) -> bool {
        let focus = self.area.focus_handle().clone();
        self.cx.update(|window, _| focus.is_focused(window))
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

#[gpui::test]
fn a_press_moves_the_thumb_and_a_drag_follows_past_the_edges(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let at = app.at(20., 70.);
    app.down(at);
    assert_eq!(app.area.value(), [20., 70.]);
    assert!(app.area.is_dragging() && app.focused());
    assert_eq!(app.rect("thumb").center(), at);
    app.drag(point(px(2000.), px(-50.)));
    app.drag(point(px(2000.), px(900.)));
    app.up(point(px(2000.), px(900.)));
    assert!(!app.area.is_dragging());
    assert_eq!(
        app.log(),
        [
            (Change::Live, [20., 70.]),
            (Change::Live, [100., 100.]),
            (Change::Live, [100., 0.]),
            (Change::Commit, [100., 0.]),
        ]
    );
    // The half of the thumb that hangs outside the surface can be grabbed.
    let outside = app.rect("surface").bottom_right() + point(px(5.), px(5.));
    app.down(outside);
    assert!(app.area.is_dragging());
    app.up(outside);
    assert_eq!(app.log(), [], "nothing moved");
}

#[gpui::test]
fn escape_a_cancelled_touch_and_disabling_put_the_value_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let to = app.at(80., 10.);
    app.down(to);
    app.cx.simulate_keystrokes("right");
    assert_eq!(app.area.value(), [80., 10.], "keys wait for the drag");
    app.cx.simulate_keystrokes("escape");
    app.drag(to);
    app.up(to);
    assert_eq!(
        app.log(),
        [(Change::Live, [80., 10.]), (Change::Live, [50., 50.])],
        "nothing was committed"
    );

    app.touch(TouchPhase::Started, to);
    app.touch(TouchPhase::Moved, to + point(px(-20.), px(0.)));
    app.touch(TouchPhase::Moved, to);
    assert_eq!(app.area.value(), [80., 10.]);
    app.touch(TouchPhase::Cancelled, to);
    assert_eq!(app.area.value(), [50., 50.]);
    assert!(!app.area.is_dragging());

    app.log();
    app.down(to);
    app.area.set_disabled(true);
    app.up(to);
    assert_eq!(app.area.value(), [50., 50.]);
    assert_eq!(
        app.log(),
        [(Change::Live, [80., 10.]), (Change::Live, [50., 50.])]
    );
}

#[gpui::test]
fn the_keyboard_reaches_every_value(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.cx.update(Window::focus_next);
    assert!(app.focused());
    for (key, value) in [
        ("right", [51., 50.]),
        ("left", [50., 50.]),
        ("up", [50., 51.]),
        ("down", [50., 50.]),
        ("shift-right", [60., 50.]),
        ("shift-down", [60., 40.]),
        ("pageup", [60., 50.]),
        ("pagedown", [60., 40.]),
        ("home", [0., 40.]),
        ("end", [100., 40.]),
    ] {
        app.cx.simulate_keystrokes(key);
        assert_eq!(
            app.log(),
            [(Change::Live, value), (Change::Commit, value)],
            "{key}"
        );
    }
    app.cx.simulate_keystrokes("right ctrl-left escape");
    assert_eq!(
        app.log(),
        [],
        "the end, a shortcut and Escape change nothing"
    );
}

#[gpui::test]
fn right_to_left_mirrors_the_horizontal_axis(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |area| area.set_rtl(true));
    let at = app.at(20., 70.);
    app.down(at);
    app.up(at);
    assert_eq!(app.area.value(), [80., 70.]);
    assert_eq!(app.rect("thumb").center(), at);
    app.cx.simulate_keystrokes("left");
    assert_eq!(app.area.value(), [81., 70.]);
}

#[gpui::test]
fn the_handler_can_refuse_or_adjust_a_change(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.view.update(app.cx, |this, _| this.ceiling = 50.);
    app.cx.update(Window::focus_next);
    app.cx.simulate_keystrokes("up");
    assert_eq!(app.area.value(), [50., 50.]);
    assert_eq!(app.log(), [(Change::Live, [50., 51.])]);
    let to = app.at(70., 90.);
    app.down(to);
    app.up(to);
    assert_eq!(app.log().last(), Some(&(Change::Commit, [70., 50.])));
}

#[gpui::test]
fn a_disabled_area_is_inert_and_a_read_only_one_takes_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |area| area.set_disabled(true));
    let at = app.at(20., 70.);
    app.down(at);
    app.up(at);
    app.cx.update(Window::focus_next);
    assert!(!app.focused());
    assert_eq!(app.log(), []);

    let mut app = App::new(cx, |area| area.set_read_only(true));
    app.down(at);
    app.up(at);
    app.cx.update(Window::focus_next);
    assert!(app.focused());
    app.cx.simulate_keystrokes("right end");
    assert_eq!(app.log(), []);
    let heard = app.heard();
    assert!(heard.contains("\"description\":\"Readonly\""), "{heard}");
}

#[gpui::test]
fn the_thumb_is_a_named_slider_that_says_both_numbers(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let heard = app.heard();
    for part in [
        "\"role\":\"Slider\"",
        "\"label\":\"Panandgain\"",
        "\"label\":\"Mix\"",
        "\"value\":\"Pan50,gain50\"",
        "\"numeric_value\":50.0",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}
