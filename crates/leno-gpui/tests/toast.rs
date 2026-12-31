use std::time::Duration;

use gpui::{
    Bounds, Context, FocusHandle, Focusable, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, Render, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use leno_gpui::{
    panels::{self, Popup},
    toast::{Direction, Face, Kind, Motion, Priority, Region, SWIPE, Stack, Toast, Toasts},
};

const STACK: Stack = Stack {
    width: 200.,
    gap: 10.,
    peek: 8.,
    shrink: 0.1,
    travel: 1.5,
};
const MOTION: Motion = Motion {
    stack: 0.4,
    back: 0.3,
    fade: 0.2,
    pulse: 0.14,
    pulse_scale: 1.1,
    pulse_hold: 0.1,
};
const SHORT: f32 = 40.;
const TALL: f32 = 80.;
const INSET: f32 = 16.;

struct Fixture {
    toasts: Toasts,
    dialog: Popup,
    root: FocusHandle,
    field: FocusHandle,
    inner: FocusHandle,
    motion: Motion,
    swipe: Vec<Direction>,
}

impl Fixture {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.activate_window();
        let root = cx.focus_handle();
        root.focus(window, cx);
        let inner = cx.focus_handle().tab_stop(true);
        let dialog = Popup::dialog("dialog", cx);
        dialog.set_initial_focus(Some(inner.clone()));
        Self {
            toasts: Toasts::new(cx),
            dialog,
            inner,
            root,
            field: cx.focus_handle().tab_stop(true),
            motion: Motion::default(),
            swipe: SWIPE.to_vec(),
        }
    }
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let region = Region::new(STACK)
            .inset(INSET)
            .estimate(SHORT)
            .motion(self.motion)
            .swipe(&self.swipe);
        let toasts = self.toasts.clone();
        let stack = self.toasts.render(
            region,
            move |item, _, _| {
                let id = item.id.to_owned();
                let height = if item.toast.description.is_some() {
                    TALL
                } else {
                    SHORT
                };
                let close = (!item.inert).then(|| {
                    let (toasts, id) = (toasts.clone(), id.clone());
                    let key = format!("{id}-close");
                    div()
                        .id("close")
                        .aria_label("Close")
                        .debug_selector(move || key)
                        .size(px(20.))
                        .tab_index(0)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| toasts.dismiss(&id, cx))
                });
                let content = div().w_full().h(px(height)).children(close);
                Face::new(div().id(id.clone()).debug_selector(move || id), content)
            },
            window,
            cx,
        );
        let inner = div().id("inner").size(px(30.)).track_focus(&self.inner);
        let dialog = self.dialog.clone().render(
            div().id("open").size(px(30.)),
            false,
            |_| panels::Surface::new(div().id("panel").size(px(100.)).child(inner)),
            window,
            cx,
        );
        div()
            .size_full()
            .track_focus(&self.root)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            })
            .child(div().id("field").size(px(30.)).track_focus(&self.field))
            .child(dialog)
            .child(stack)
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    toasts: Toasts,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::with(cx, |_| {})
    }

    fn with(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            let mut fixture = Fixture::new(window, cx);
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(480.), px(400.)));
        cx.run_until_parked();
        let toasts = view.read_with(cx, |this, _| this.toasts.clone());
        Self { view, toasts, cx }
    }

    fn add(&mut self, toast: Toast) -> String {
        let toasts = self.toasts.clone();
        let id = self.cx.update(|_, cx| toasts.add(toast, cx));
        self.cx.run_until_parked();
        id
    }

    fn act(&mut self, act: impl FnOnce(&Toasts, &mut gpui::App)) {
        let toasts = self.toasts.clone();
        self.cx.update(|_, cx| act(&toasts, cx));
        self.cx.run_until_parked();
    }

    fn wait(&mut self, millis: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.cx.run_until_parked();
    }

    /// Let `count` frames of 10ms each pass.
    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.wait(10);
            self.cx.update(Window::simulate_next_frame);
            self.cx.run_until_parked();
        }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn shown(&mut self, key: &'static str) -> bool {
        self.cx.debug_bounds(key).is_some()
    }

    fn move_to(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn hover(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.move_to(at);
    }

    fn away(&mut self) {
        self.move_to(point(px(100.), px(100.)));
    }

    /// Drag slowly by `(x, y)`, so that only the distance counts.
    fn swipe(&mut self, key: &'static str, x: f32, y: f32) {
        let from = self.rect(key).center();
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for step in 1_u8..=10 {
            self.wait(100);
            let part = f32::from(step) / 10.;
            let to = from + point(px(x * part), px(y * part));
            self.cx
                .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        }
        self.wait(100);
        let to = from + point(px(x), px(y));
        self.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn scroll(&mut self, key: &'static str, x: f32, y: f32) {
        let position = self.rect(key).center();
        for (phase, part) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, 0.5),
            (TouchPhase::Moved, 0.5),
            (TouchPhase::Ended, 0.),
        ] {
            self.wait(100);
            self.cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(x * part), px(y * part))),
                touch_phase: phase,
                ..ScrollEvent::default()
            });
        }
        self.cx.run_until_parked();
    }

    fn key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    fn focus_field(&mut self) {
        let field = self.view.read_with(self.cx, |this, _| this.field.clone());
        self.cx.update(|window, cx| field.focus(window, cx));
        self.cx.run_until_parked();
        assert!(self.on_field());
    }

    fn on_field(&mut self) -> bool {
        let field = self.view.read_with(self.cx, |this, _| this.field.clone());
        self.cx.update(|window, _| field.is_focused(window))
    }

    fn inside(&mut self) -> bool {
        let toasts = self.toasts.clone();
        self.cx
            .update(|window, cx| toasts.focus_handle(cx).contains_focused(window, cx))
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

fn toast(id: &'static str) -> Toast {
    Toast::new(id).id(id)
}

fn near(a: Pixels, b: f32) -> bool {
    (a.as_f32() - b).abs() < 0.6
}

#[gpui::test]
fn a_toast_closes_by_itself_and_is_removed_after_it_leaves(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    assert!(app.toasts.is_empty());
    app.add(toast("a"));
    app.add(toast("b").timeout(1.));
    app.add(toast("c").timeout(0.));
    app.wait(990);
    assert!(app.toasts.is_open("b"));
    app.wait(20);
    assert!(!app.toasts.is_open("b"));
    assert!(app.shown("b"), "it is still leaving");
    app.wait(500);
    assert!(!app.shown("b"));
    app.wait(3480);
    assert!(app.toasts.is_open("a"));
    app.wait(20);
    assert!(!app.toasts.is_open("a"));
    app.wait(60_000);
    assert!(app.toasts.is_open("c"), "zero keeps it open");
    app.act(Toasts::close_all);
    app.wait(510);
    assert!(app.toasts.is_empty());
}

#[gpui::test]
fn hover_holds_every_timer_and_leaving_resumes_them(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a"));
    app.add(toast("b"));
    app.wait(4000);
    app.hover("b");
    assert!(app.toasts.is_expanded());
    app.wait(20_000);
    assert!(app.toasts.is_open("a") && app.toasts.is_open("b"));
    // The gap between two toasts belongs to the stack.
    let gap = app.rect("b").top() - px(5.);
    app.move_to(point(px(350.), gap));
    assert!(app.toasts.is_expanded());
    app.away();
    assert!(!app.toasts.is_expanded());
    app.wait(900);
    assert!(app.toasts.is_open("a"));
    app.wait(200);
    assert!(!app.toasts.is_open("a") && !app.toasts.is_open("b"));
}

#[gpui::test]
fn hover_works_again_after_the_last_toast_closed_under_the_pointer(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a"));
    app.hover("a");
    app.act(|toasts, cx| toasts.close("a", cx));
    app.add(toast("b"));
    app.hover("b");
    assert!(app.toasts.is_expanded());
}

#[gpui::test]
fn an_inactive_window_holds_the_timers(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a"));
    app.wait(4000);
    app.cx.deactivate_window();
    app.cx.run_until_parked();
    app.wait(20_000);
    assert!(app.toasts.is_open("a"));
    app.cx.update(|window, _| window.activate_window());
    app.cx.run_until_parked();
    app.wait(900);
    assert!(app.toasts.is_open("a"));
    app.wait(200);
    assert!(!app.toasts.is_open("a"));
}

#[gpui::test]
fn the_stack_peeks_until_it_expands(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a"));
    app.add(toast("b").description("More"));
    app.add(toast("c"));
    let (a, b, c) = (app.rect("a"), app.rect("b"), app.rect("c"));
    assert_eq!(
        (c.right(), c.bottom()),
        (px(480. - INSET), px(400. - INSET))
    );
    assert_eq!(c.size, size(px(200.), px(SHORT)));
    // Smaller, centered, as tall as the front and showing only a strip.
    for (behind, k) in [(b, 1.), (a, 2.)] {
        let scale = 1. - 0.1 * k;
        assert!(near(behind.size.width, 200. * scale), "{behind:?}");
        assert!(near(behind.size.height, SHORT * scale), "{behind:?}");
        assert!(near(behind.center().x, c.center().x.as_f32()), "{behind:?}");
        assert!(near(behind.top(), c.top().as_f32() - 8. * k), "{behind:?}");
    }
    app.hover("c");
    let (a, b, c) = (app.rect("a"), app.rect("b"), app.rect("c"));
    assert_eq!(b.size, size(px(200.), px(TALL)));
    assert_eq!(b.bottom() + px(10.), c.top());
    assert_eq!(a.bottom() + px(10.), b.top());
    app.away();
    assert!(app.rect("a").size.width < px(200.));

    // A fourth sends the oldest away until there is room again.
    app.add(toast("d"));
    app.hover("d");
    assert!(app.shown("d-close") && !app.shown("a-close"));
    app.act(|toasts, cx| toasts.close("d", cx));
    assert!(app.shown("a-close"));
}

#[gpui::test]
fn a_repeated_id_updates_in_place_and_swells(cx: &mut TestAppContext) {
    let mut app = App::with(cx, |this| this.motion = MOTION);
    app.add(toast("a"));
    app.add(toast("b"));
    app.frames(100);
    let before = app.rect("a");
    app.wait(3000);
    app.add(toast("a").description("Again"));
    app.frames(8);
    let grown = app.rect("a");
    assert!(grown.size.width > before.size.width, "{grown:?}");
    app.frames(60);
    assert!(near(app.rect("a").size.width, before.size.width.as_f32()));
    app.wait(3000);
    assert!(app.toasts.is_open("a"), "its timer started again");
    assert!(!app.toasts.is_open("b"));
}

#[gpui::test]
fn loading_waits_and_settling_starts_the_timer(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.act(|toasts, cx| {
        let id = toasts.loading(toast("a"), cx);
        assert_eq!(id, "a");
    });
    app.wait(60_000);
    app.act(|toasts, cx| {
        toasts.settle("a", Toast::new("Done").kind(Kind::Success), cx);
        toasts.update("a", |toast| toast.title = "Saved".into(), cx);
    });
    assert!(app.heard().contains("\"label\":\"Saved\""));
    app.wait(4900);
    assert!(app.toasts.is_open("a"));
    app.wait(200);
    assert!(!app.toasts.is_open("a"));
    app.wait(500);
    app.act(|toasts, cx| toasts.settle("a", Toast::new("Late"), cx));
    assert!(app.toasts.is_empty(), "a removed toast stays gone");
}

#[gpui::test]
fn a_slow_drag_past_the_threshold_dismisses_and_a_short_one_returns(cx: &mut TestAppContext) {
    for (x, y, open) in [
        (60., 0., false),
        (0., 60., false),
        (20., 0., true),
        (-60., 0., true),
        (0., -60., true),
    ] {
        let mut app = App::new(cx);
        app.add(toast("a").timeout(0.));
        let rest = app.rect("a");
        app.swipe("a", x, y);
        assert_eq!(app.toasts.is_open("a"), open, "{x} {y}");
        if open {
            app.wait(10);
            assert_eq!(app.rect("a"), rest, "{x} {y}");
        }
    }
}

#[gpui::test]
fn a_drag_moves_the_toast_holds_the_timers_and_springs_back(cx: &mut TestAppContext) {
    let mut app = App::with(cx, |this| this.motion = MOTION);
    app.add(toast("a"));
    app.frames(100);
    let rest = app.rect("a");
    let from = rest.center();
    app.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for x in [6., 12., 30.] {
        app.wait(200);
        app.cx.simulate_mouse_move(
            from + point(px(x), px(0.)),
            MouseButton::Left,
            Modifiers::default(),
        );
    }
    app.cx.run_until_parked();
    let pulled = app.rect("a").left() - rest.left();
    assert!(pulled > px(20.) && pulled <= px(30.), "{pulled:?}");
    app.wait(20_000);
    assert!(app.toasts.is_open("a"));
    app.cx.simulate_mouse_up(
        from + point(px(30.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    app.frames(3);
    let part = app.rect("a").left() - rest.left();
    assert!(part > px(1.) && part < pulled, "{part:?}");
    app.frames(60);
    assert!(near(app.rect("a").left(), rest.left().as_f32()));
}

#[gpui::test]
fn a_flick_leaves_the_way_it_was_thrown(cx: &mut TestAppContext) {
    let mut app = App::with(cx, |this| {
        this.motion = MOTION;
        this.swipe = vec![Direction::Left, Direction::Right];
    });
    app.add(toast("a").timeout(0.));
    app.frames(100);
    let rest = app.rect("a");
    let from = rest.center();
    app.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for x in [-10., -20., -30.] {
        app.wait(10);
        app.cx.simulate_mouse_move(
            from + point(px(x), px(0.)),
            MouseButton::Left,
            Modifiers::default(),
        );
    }
    app.cx.simulate_mouse_up(
        from + point(px(-30.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert!(!app.toasts.is_open("a"));
    app.frames(20);
    let gone = app.rect("a");
    assert!(gone.left() < rest.left() - px(100.), "{gone:?}");
    assert!(near(gone.top(), rest.top().as_f32()));
}

#[gpui::test]
fn two_fingers_swipe_sideways_but_not_down(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a").timeout(0.));
    app.scroll("a", 0., 80.);
    assert!(app.toasts.is_open("a"));
    app.scroll("a", -80., 0.);
    assert!(app.toasts.is_open("a"), "left is not a direction here");
    app.scroll("a", 80., 0.);
    assert!(!app.toasts.is_open("a"));
}

#[gpui::test]
fn no_directions_means_no_swipe(cx: &mut TestAppContext) {
    let mut app = App::with(cx, |this| this.swipe.clear());
    app.add(toast("a").timeout(0.));
    app.swipe("a", 150., 0.);
    app.scroll("a", 150., 0.);
    assert!(app.toasts.is_open("a"));
}

#[gpui::test]
fn f6_enters_the_front_toast_and_escape_moves_on_then_returns(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.key("f6");
    app.focus_field();
    app.add(toast("a"));
    app.add(toast("b"));
    app.key("f6");
    assert!(app.inside() && app.toasts.is_expanded());
    app.wait(20_000);
    assert!(app.toasts.is_open("a"), "focus holds the timers");
    app.key("escape");
    assert!(!app.toasts.is_open("b") && app.toasts.is_open("a"));
    assert!(app.inside(), "the next toast takes focus");
    app.key("escape");
    assert!(!app.toasts.is_open("a"));
    assert!(app.on_field());
}

#[gpui::test]
fn tab_walks_the_stack_from_the_front_and_leaves_to_where_f6_was_pressed(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus_field();
    app.add(toast("a"));
    app.add(toast("b"));
    app.key("f6");
    // b, its close button, a, its close button
    for _ in 0..3 {
        app.key("tab");
        assert!(app.inside());
    }
    app.key("tab");
    assert!(app.on_field());
    assert!(!app.toasts.is_expanded());
    app.key("f6");
    app.key("shift-tab");
    assert!(app.on_field());
}

#[gpui::test]
fn a_close_button_keeps_focus_in_the_stack_and_then_returns_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus_field();
    app.add(toast("a"));
    app.add(toast("b"));
    app.key("f6 tab");
    app.key("enter");
    app.cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    app.cx.run_until_parked();
    assert!(!app.toasts.is_open("b") && app.inside());
    // A pointer leaves the keyboard where it was.
    app.key("escape");
    assert!(app.on_field());
    app.add(toast("c"));
    let at = app.rect("c-close").center();
    app.cx.simulate_click(at, Modifiers::default());
    app.cx.run_until_parked();
    assert!(!app.toasts.is_open("c"));
    assert!(app.on_field());
}

#[gpui::test]
fn a_modal_dialog_lets_focus_into_the_stack_and_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let dialog = app.view.read_with(app.cx, |this, _| this.dialog.clone());
    app.cx.update(|window, cx| dialog.open(window, cx));
    app.cx.run_until_parked();
    app.add(toast("a"));
    app.key("f6");
    assert!(app.inside());
    app.key("escape");
    assert!(!app.toasts.is_open("a"));
    assert!(dialog.is_open());
    assert!(!app.inside());
    let inner = app.view.read_with(app.cx, |this, _| this.inner.clone());
    assert!(app.cx.update(|window, _| inner.is_focused(window)));
}

#[gpui::test]
fn toasts_rise_and_fade_unless_motion_is_reduced(cx: &mut TestAppContext) {
    for reduce in [false, true] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let mut app = App::with(cx, |this| this.motion = MOTION);
        app.add(toast("a").timeout(0.));
        let rest = 400. - INSET;
        let start = app.rect("a").bottom();
        assert_eq!(start > px(rest + 30.), !reduce, "{start:?}");
        app.frames(5);
        let part = app.rect("a").bottom();
        assert!(part <= start);
        app.frames(60);
        assert!(near(app.rect("a").bottom(), rest));

        // Adding another moves this one from where it is.
        app.add(toast("b").timeout(0.));
        app.frames(5);
        let width = app.rect("a").size.width;
        assert_eq!(width > px(181.), !reduce, "{width:?}");
        app.frames(60);
        assert!(near(app.rect("a").size.width, 180.));
    }
}

#[gpui::test]
fn each_message_is_announced_with_its_priority(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(Toast::new("Saved").description("3 files").id("a"));
    app.add(Toast::new("Offline").priority(Priority::High).id("b"));
    let heard = app.heard();
    for part in [
        "\"label\":\"Notifications\"",
        "\"role\":\"Group\"",
        "\"label\":\"Saved\"",
        "\"description\":\"3files\"",
        "\"label\":\"Saved.3files\"",
        "\"role\":\"Status\"",
        "\"role\":\"Alert\"",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn the_window_below_stays_usable_and_the_stack_fits_a_narrow_one(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.add(toast("a"));
    let at = point(px(15.), px(15.));
    app.cx.simulate_click(at, Modifiers::default());
    assert!(app.on_field());
    app.cx.simulate_resize(size(px(150.), px(300.)));
    app.cx.run_until_parked();
    let a = app.rect("a");
    assert_eq!((a.left(), a.right()), (px(INSET), px(150. - INSET)));
}
