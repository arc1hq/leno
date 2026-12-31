use gpui::{
    Bounds, Context, FocusHandle, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext,
    TouchEvent, TouchId, TouchPhase, VisualTestContext, Window, div, point, prelude::*, px,
    relative, size,
};
use leno_gpui::slider::{Change, Orientation, Slider, Steps};

const THUMB: f32 = 20.;

struct Fixture {
    slider: Slider,
    root: FocusHandle,
    log: Vec<(Change, Vec<f32>)>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let slider = &self.slider;
        let vertical = slider.orientation() == Orientation::Vertical;
        let thumbs = (0..slider.values().len()).map(|at| {
            let fraction = slider.fraction(at).unwrap_or_default();
            let key = ["low", "high"][at];
            let el = div()
                .id(key)
                .debug_selector(|| key.into())
                .aria_label(key)
                .absolute()
                .size(px(THUMB));
            let el = if vertical {
                el.left(px(-5.)).top(relative(fraction))
            } else {
                el.top(px(-5.)).left(relative(fraction))
            };
            let el = slider.thumb(el, at, listen(cx));
            // The travel stops half a thumb from each end.
            let shift = px(-THUMB * fraction);
            if vertical { el.mt(shift) } else { el.ml(shift) }
        });
        let track = div()
            .id("track")
            .debug_selector(|| "track".into())
            .aria_label("Price")
            .relative()
            .map(|el| {
                if vertical {
                    el.w(px(10.)).h(px(220.))
                } else {
                    el.w(px(220.)).h(px(10.))
                }
            })
            .children(thumbs);
        div()
            .size_full()
            .track_focus(&self.root)
            .p(px(100.))
            .child(slider.control(track, listen(cx)))
    }
}

fn listen(cx: &Context<Fixture>) -> impl Fn(Change, &[f32], &mut Window, &mut gpui::App) + 'static {
    let view = cx.weak_entity();
    move |change, values, _, cx| {
        let entry = (change, values.to_vec());
        view.update(cx, |this, _| this.log.push(entry)).ok();
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    slider: Slider,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, values: &[f32], change: impl FnOnce(&Slider)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            let slider = Slider::new("price", Steps::new(0., 100., 1.), values, cx);
            slider.set_inset(THUMB / 2.);
            change(&slider);
            Fixture {
                slider,
                root,
                log: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.run_until_parked();
        let slider = view.read_with(cx, |this, _| this.slider.clone());
        Self { view, slider, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn center(&mut self, key: &'static str) -> Point<Pixels> {
        self.rect(key).center()
    }

    /// The point on the track where this value's thumb would be centered.
    fn at(&mut self, value: f32) -> Point<Pixels> {
        let track = self.rect("track");
        let along = px(THUMB / 2. + value * 2.);
        point(track.left() + along, track.center().y)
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

    fn log(&mut self) -> Vec<(Change, Vec<f32>)> {
        self.view
            .update(self.cx, |this, _| std::mem::take(&mut this.log))
    }

    fn focused(&mut self) -> Option<usize> {
        let slider = self.slider.clone();
        self.cx.update(|window, _| {
            (0..slider.values().len()).find(|at| {
                slider
                    .focus_handle(*at)
                    .is_some_and(|focus| focus.is_focused(window))
            })
        })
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
fn a_track_press_moves_and_focuses_the_nearest_thumb(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[20., 80.], |_| {});
    let at = app.at(70.);
    app.down(at);
    assert_eq!(app.slider.values(), [20., 70.]);
    assert_eq!((app.slider.active(), app.focused()), (Some(1), Some(1)));
    assert_eq!(app.log(), [(Change::Live, vec![20., 70.])]);
    app.up(at);
    assert_eq!(app.slider.active(), None);
    assert_eq!(app.log(), [(Change::Commit, vec![20., 70.])]);
    assert_eq!(app.center("high").x, at.x);
}

#[gpui::test]
fn a_press_on_a_thumb_keeps_the_grabbed_offset(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let grab = app.center("low") + point(px(7.), px(3.));
    app.down(grab);
    assert_eq!(app.slider.values(), [50.]);
    assert_eq!(app.log(), []);
    app.drag(grab + point(px(20.), px(0.)));
    assert_eq!(app.slider.values(), [60.]);
    app.up(grab + point(px(20.), px(0.)));
    assert_eq!(
        app.log(),
        [(Change::Live, vec![60.]), (Change::Commit, vec![60.])]
    );
    // A press that moves nothing reports nothing.
    let grab = app.center("low");
    app.down(grab);
    app.up(grab);
    assert_eq!(app.log(), []);
}

#[gpui::test]
fn a_drag_follows_outside_the_track_and_the_window_and_stops_at_the_ends(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let grab = app.center("low");
    app.down(grab);
    app.drag(point(px(300.), px(470.)));
    let expected = (300. - 100. - THUMB / 2.) / 2.;
    assert_eq!(app.slider.values(), [expected]);
    app.drag(point(px(-900.), px(-50.)));
    assert_eq!(app.slider.values(), [0.]);
    assert_eq!(app.rect("low").left(), app.rect("track").left());
    app.drag(point(px(2000.), px(900.)));
    assert_eq!(app.slider.values(), [100.]);
    assert_eq!(app.rect("low").right(), app.rect("track").right());
    app.up(point(px(2000.), px(900.)));
    assert_eq!(app.log().last(), Some(&(Change::Commit, vec![100.])));
}

#[gpui::test]
fn a_move_without_a_button_ends_a_drag_released_elsewhere(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let grab = app.center("low");
    app.down(grab);
    app.drag(grab + point(px(20.), px(0.)));
    app.cx
        .simulate_mouse_move(grab + point(px(80.), px(0.)), None, Modifiers::default());
    assert_eq!(app.slider.values(), [60.]);
    assert_eq!(app.slider.active(), None);
    assert_eq!(app.log().last(), Some(&(Change::Commit, vec![60.])));
}

#[gpui::test]
fn a_dragged_thumb_pushes_its_neighbor_past_the_minimum_gap(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[20., 40.], |slider| {
        slider.set_steps(Steps::new(0., 100., 1.).min_steps_between(10));
    });
    let grab = app.center("low");
    app.down(grab);
    let to = app.at(50.);
    app.drag(to);
    assert_eq!(app.slider.values(), [50., 60.]);
    let to = app.at(100.);
    app.drag(to);
    assert_eq!(app.slider.values(), [90., 100.]);
}

#[gpui::test]
fn stacked_thumbs_separate_toward_the_drag(cx: &mut TestAppContext) {
    for (to, expected, active) in [(30., [30., 50.], 0), (70., [50., 70.], 1)] {
        let mut app = App::new(cx, &[50., 50.], |_| {});
        let grab = app.center("high");
        app.down(grab);
        let to = app.at(to);
        app.drag(to);
        assert_eq!(app.slider.values(), expected);
        assert_eq!(app.slider.active(), Some(active));
        assert_eq!(app.focused(), Some(active));
    }
}

#[gpui::test]
fn escape_and_a_cancelled_touch_put_the_values_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let grab = app.center("low");
    app.down(grab);
    let to = app.at(80.);
    app.drag(to);
    app.cx.simulate_keystrokes("escape");
    assert_eq!(
        (app.slider.values(), app.slider.active()),
        (vec![50.], None)
    );
    app.drag(to);
    app.up(to);
    assert_eq!(
        app.log(),
        [(Change::Live, vec![80.]), (Change::Live, vec![50.])],
        "nothing was committed"
    );

    app.touch(TouchPhase::Started, grab);
    app.touch(TouchPhase::Moved, grab + point(px(20.), px(0.)));
    app.touch(TouchPhase::Moved, to);
    assert_eq!(app.slider.values(), [80.]);
    app.touch(TouchPhase::Cancelled, to);
    assert_eq!(
        (app.slider.values(), app.slider.active()),
        (vec![50.], None)
    );
}

#[gpui::test]
fn the_keyboard_steps_jumps_and_reaches_the_ends(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[20., 60.], |_| {});
    app.cx.update(Window::focus_next);
    assert_eq!(app.focused(), Some(0));
    for (key, low) in [
        ("right", 21.),
        ("up", 22.),
        ("left", 21.),
        ("down", 20.),
        ("shift-right", 30.),
        ("shift-left", 20.),
        ("pageup", 30.),
        ("pagedown", 20.),
        ("home", 0.),
        ("end", 60.),
    ] {
        app.cx.simulate_keystrokes(key);
        assert_eq!(app.slider.values(), [low, 60.], "{key}");
        let log = app.log();
        assert_eq!(log[0], (Change::Live, vec![low, 60.]));
        assert_eq!(log[1], (Change::Commit, vec![low, 60.]));
        assert_eq!(log.len(), 2);
    }
    app.cx.simulate_keystrokes("right");
    assert_eq!(app.log(), [], "the neighbor stops it");
    app.cx.simulate_keystrokes("ctrl-left");
    assert_eq!(app.log(), [], "a shortcut is not a step");
    app.cx.update(Window::focus_next);
    assert_eq!(app.focused(), Some(1));
    app.cx.simulate_keystrokes("end");
    assert_eq!(app.slider.values(), [60., 100.]);
}

#[gpui::test]
fn right_to_left_and_vertical_sliders_turn_their_axis(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[25.], |slider| slider.set_rtl(true));
    let (track, thumb) = (app.rect("track"), app.center("low"));
    assert_eq!(track.right() - thumb.x, px(THUMB / 2. + 50.));
    app.down(thumb);
    app.drag(thumb - point(px(50.), px(0.)));
    app.up(thumb);
    assert_eq!(app.slider.values(), [50.]);
    app.cx.simulate_keystrokes("left");
    assert_eq!(app.slider.values(), [51.]);

    let mut app = App::new(cx, &[25.], |slider| {
        slider.set_orientation(Orientation::Vertical);
        slider.set_rtl(true);
    });
    let (track, thumb) = (app.rect("track"), app.center("low"));
    assert_eq!(track.bottom() - thumb.y, px(THUMB / 2. + 50.));
    app.down(thumb);
    app.drag(thumb - point(px(0.), px(50.)));
    app.up(thumb);
    assert_eq!(app.slider.values(), [50.]);
    app.cx.simulate_keystrokes("right");
    assert_eq!(
        app.slider.values(),
        [51.],
        "rtl leaves a vertical slider alone"
    );
}

#[gpui::test]
fn a_disabled_slider_is_inert_and_a_read_only_one_still_takes_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |slider| slider.set_disabled(true));
    let at = app.at(80.);
    app.down(at);
    app.up(at);
    app.cx.update(Window::focus_next);
    assert_eq!((app.focused(), app.log()), (None, vec![]));

    let mut app = App::new(cx, &[50.], |slider| slider.set_read_only(true));
    app.down(at);
    app.up(at);
    app.cx.update(Window::focus_next);
    assert_eq!(app.focused(), Some(0));
    app.cx.simulate_keystrokes("right end");
    assert_eq!((app.slider.values(), app.log()), (vec![50.], vec![]));
    let heard = app.heard();
    assert!(heard.contains("\"description\":\"Readonly\""), "{heard}");

    // Without a usable range there is nothing to move.
    let app = App::new(cx, &[50.], |slider| {
        slider.set_steps(Steps::new(0., f32::NAN, 1.));
    });
    assert!(app.slider.is_disabled());
}

#[gpui::test]
fn disabling_during_a_drag_restores_the_values(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let grab = app.center("low");
    app.down(grab);
    let to = app.at(80.);
    app.drag(to);
    app.slider.set_disabled(true);
    app.drag(to + point(px(10.), px(0.)));
    assert_eq!(
        (app.slider.values(), app.slider.active()),
        (vec![50.], None)
    );
}

#[gpui::test]
fn each_thumb_is_a_slider_with_its_own_reachable_range(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[20., 60.], |_| {});
    let heard = app.heard();
    for part in [
        "\"role\":\"Slider\"",
        "\"label\":\"low\"",
        "\"label\":\"high\"",
        "\"label\":\"Price\"",
        "\"numeric_value\":20.0",
        "\"numeric_value\":60.0",
        "\"max_numeric_value\":60.0",
        "\"min_numeric_value\":20.0",
        "\"numeric_value_step\":1.0",
        "Horizontal",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn a_tap_moves_the_nearest_thumb(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[20.], |_| {});
    let position = app.at(70.);
    app.touch(TouchPhase::Started, position);
    app.touch(TouchPhase::Ended, position);
    assert_eq!(app.slider.values(), [70.]);
    assert_eq!(app.log().last(), Some(&(Change::Commit, vec![70.])));
}
