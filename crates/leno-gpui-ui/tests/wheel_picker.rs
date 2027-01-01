#![cfg(test)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    Bounds, Context, Entity, Modifiers, MouseButton, Pixels, Point, Render, ScrollDelta,
    ScrollEvent, ScrollSource, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    WheelGroup, WheelPicker, theme,
    theme::Density,
    wheel_picker::{Change, Model},
};

const ROW: f32 = 28.;
type Log = Rc<RefCell<Vec<(Change, usize)>>>;

struct Alarm {
    hour: Model,
    minute: Model,
    half: Model,
    motion: f32,
    density: Density,
    rows: u16,
    rtl: bool,
    alone: bool,
    refuse: Option<usize>,
    /// Scrolls that the wheels left to the page.
    passed: Rc<Cell<usize>>,
    log: Log,
}

impl Render for Alarm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false)
            .with_motion_scale(self.motion)
            .with_density(self.density);
        let wheel = |name: &'static str| WheelPicker::new(style, name).rows(self.rows);
        let (live, done) = (self.log.clone(), self.log.clone());
        let (refuse, model) = (self.refuse, self.hour.clone());
        let hour = wheel("Hour")
            .on_change(move |&index, _, cx| {
                live.borrow_mut().push((Change::Live, index));
                if refuse == Some(index) {
                    model.set_selected(6, cx);
                }
            })
            .on_commit(move |&index, _, _| done.borrow_mut().push((Change::Commit, index)));
        let picker = if self.alone {
            hour.build(&self.hour, window, cx)
        } else {
            WheelGroup::new(style, "Alarm")
                .rtl(self.rtl)
                .wheel(hour, &self.hour)
                .wheel(wheel("Minute"), &self.minute)
                .wheel(wheel("Half"), &self.half)
                .build("alarm", window, cx)
        };
        div()
            .size_full()
            .p(px(40.))
            .on_scroll({
                let passed = self.passed.clone();
                move |_, _, _| passed.set(passed.get() + 1)
            })
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(div().w(px(200.)).child(picker))
    }
}

struct App<'a> {
    view: Entity<Alarm>,
    hour: Model,
    minute: Model,
    half: Model,
    passed: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, setup: impl FnOnce(&mut Alarm, &gpui::App)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let hours = (1..=12).map(|hour| format!("{hour:02}"));
            let minutes = (0..60).map(|minute| format!("{minute:02}"));
            let mut alarm = Alarm {
                hour: Model::new("hour", hours, 6, cx),
                minute: Model::new("minute", minutes, 30, cx),
                half: Model::new("half", ["AM", "PM"], 0, cx),
                motion: 0.,
                density: Density::Regular,
                rows: 5,
                rtl: false,
                alone: false,
                refuse: None,
                log: Rc::default(),
                passed: Rc::default(),
            };
            alarm.minute.set_looping(true);
            setup(&mut alarm, cx);
            alarm
        });
        cx.simulate_resize(size(px(400.), px(300.)));
        cx.run_until_parked();
        let (hour, minute, half) = view.read_with(cx, |v, _| {
            (v.hour.clone(), v.minute.clone(), v.half.clone())
        });
        let passed = view.read_with(cx, |v, _| v.passed.clone());
        Self {
            view,
            hour,
            minute,
            half,
            passed,
            cx,
        }
    }

    fn rect(&mut self, key: impl Into<String>) -> Bounds<Pixels> {
        let key = key.into();
        let bounds = self.cx.debug_bounds(key.clone().leak());
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn at(&self) -> usize {
        self.hour.selected().unwrap()
    }

    fn log(&self) -> Vec<(Change, usize)> {
        self.view.read_with(self.cx, |v, _| v.log.take())
    }

    fn commits(&self) -> Vec<usize> {
        let log = self.log().into_iter();
        log.filter(|(change, _)| *change == Change::Commit)
            .map(|(_, index)| index)
            .collect()
    }

    fn frame(&mut self, ms: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.cx.update(Window::simulate_next_frame);
        self.cx.run_until_parked();
    }

    fn settle(&mut self) {
        for _ in 0..40 {
            self.frame(50);
        }
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// Tab into the page, which has no focus yet.
    fn enter(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    fn centered(&mut self, wheel: &str, index: usize) -> bool {
        let row = self.rect(format!("{wheel}-option-{index}"));
        let middle = self.rect(wheel).center().y;
        (row.center().y - middle).abs() < px(0.51)
    }

    fn pull(&mut self, wheel: &str, by: f32) -> Point<Pixels> {
        let from = self.rect(wheel).center();
        let (left, none) = (MouseButton::Left, Modifiers::default());
        self.cx.simulate_mouse_down(from, left, none);
        for step in 1_u8..=5 {
            self.frame(10);
            let to = from + point(px(0.), px(by * f32::from(step) / 5.));
            self.cx.simulate_mouse_move(to, left, none);
        }
        from + point(px(0.), px(by))
    }

    fn drop(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Drag and let go without speed.
    fn drag(&mut self, wheel: &str, by: f32) {
        let to = self.pull(wheel, by);
        self.frame(200);
        self.drop(to);
    }

    fn scroll(&mut self, delta: ScrollDelta) {
        let position = self.rect("hour").center();
        self.cx.simulate_event(ScrollEvent {
            position,
            delta,
            source: ScrollSource::Pointer,
            touch_phase: TouchPhase::Moved,
            ..ScrollEvent::default()
        });
        self.cx.run_until_parked();
    }

    fn focused(&mut self) -> &'static str {
        let wheels = [
            ("hour", self.hour.clone()),
            ("minute", self.minute.clone()),
            ("half", self.half.clone()),
        ];
        self.cx.update(|window, _| {
            let found = wheels
                .iter()
                .find(|(_, model)| model.focus_handle().is_focused(window));
            found.map_or("", |(name, _)| *name)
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
fn the_selected_option_is_drawn_at_the_center(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let group = app.rect("alarm");
    assert_eq!(group.size, size(px(200.), px(ROW * 5.)));
    assert!(app.centered("hour", 6) && app.centered("minute", 30));
    assert!(app.centered("half", 0));
    let wheel = app.rect("hour");
    assert!(wheel.left() == group.left() && wheel.size.width < group.size.width / 3.);
    let next = app.rect("hour-option-7");
    assert_eq!(next.size.height, px(ROW));
    assert_eq!(next.top(), group.top() + px(ROW * 3.));
}

#[gpui::test]
fn a_wheel_works_alone_and_follows_the_density(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, _| {
        alarm.alone = true;
        alarm.rows = 2;
        alarm.density = Density::Compact;
    });
    assert_eq!(app.rect("hour").size, size(px(200.), px(24. * 3.)));
    assert!(app.centered("hour", 6));
    assert!(app.cx.debug_bounds("alarm").is_none());
}

#[gpui::test]
fn a_drag_turns_the_wheel_and_commits_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let to = app.pull("hour", -ROW * 2.);
    assert!(app.hour.is_dragging());
    assert!(app.centered("hour", 8), "it stays under the pointer");
    assert_eq!(app.log(), [(Change::Live, 7), (Change::Live, 8)]);
    app.frame(200);
    app.drop(to);
    assert_eq!(app.log(), [(Change::Commit, 8)]);
    assert_eq!(app.focused(), "hour");
    app.drag("hour", -400.);
    assert_eq!(app.at(), 11, "it stops at the last option");
    assert!(app.centered("hour", 11));
}

#[gpui::test]
fn a_flick_goes_on_and_a_press_catches_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, cx| {
        alarm.motion = 1.;
        alarm.hour = Model::new("hour", (0..60).map(|n| n.to_string()), 0, cx);
    });
    let to = app.pull("hour", -ROW * 2.);
    app.drop(to);
    let landing = app.at();
    assert!(landing > 4, "{landing}");
    assert!(!app.commits().contains(&landing), "it still turns");
    app.frame(100);
    let from = app.pull("hour", 0.);
    app.frame(300);
    app.drop(from);
    let caught = app.at();
    assert!(caught > 1 && caught < landing, "{caught} {landing}");
    app.settle();
    assert!(app.centered("hour", caught));
    assert_eq!(app.commits(), [caught]);
}

#[gpui::test]
fn a_click_picks_a_visible_row(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let center = app.rect("hour").center();
    let below = center + point(px(0.), px(ROW * 2.));
    app.cx.simulate_click(below, Modifiers::default());
    assert_eq!(app.at(), 8);
    app.cx.simulate_click(center, Modifiers::default());
    assert_eq!(app.commits(), [8], "the center is chosen already");
}

#[gpui::test]
fn keys_turn_it_and_typing_finds_an_option(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    app.enter();
    assert_eq!(app.focused(), "hour");
    for (key, to) in [
        ("down", 7),
        ("up", 6),
        ("pagedown", 10),
        ("pageup", 6),
        ("end", 11),
        ("home", 0),
        ("9", 8),
    ] {
        app.keys(key);
        assert_eq!(app.at(), to, "{key}");
    }
    assert!(app.centered("hour", 8));
    app.frame(2_000);
    app.keys("1 2");
    assert_eq!(app.at(), 11);
    app.keys("x");
    assert_eq!(app.at(), 11);
}

#[gpui::test]
fn arrows_move_between_wheels(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    for (rtl, next, back) in [(false, "right", "left"), (true, "left", "right")] {
        app.view.update(app.cx, |alarm, cx| {
            alarm.rtl = rtl;
            cx.notify();
        });
        let hour = app.hour.clone();
        app.cx
            .update(|window, cx| hour.focus_handle().focus(window, cx));
        app.cx.run_until_parked();
        assert_eq!(app.rect("hour").left() > app.rect("half").left(), rtl);
        app.keys(back);
        assert_eq!(app.focused(), "hour");
        for _ in 0..3 {
            app.keys(next);
        }
        assert_eq!(app.focused(), "half");
        app.keys(back);
        assert_eq!(app.focused(), "minute");
        app.keys("tab");
        assert_eq!(app.focused(), "half");
    }
}

#[gpui::test]
fn a_looping_wheel_goes_around_both_ways(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, _| alarm.motion = 1.);
    app.enter();
    app.keys("tab end");
    for (key, to) in [
        ("down", 0),
        ("down", 1),
        ("up", 0),
        ("up", 59),
        ("up", 58),
        ("home", 0),
    ] {
        app.keys(key);
        assert_eq!(app.minute.selected(), Some(to));
        app.settle();
        assert!(app.centered("minute", to));
    }
    let middle = app.rect("minute").center().y;
    let above = app.rect("minute-option-59").center().y;
    assert_eq!(above, middle - px(ROW));
}

#[gpui::test]
fn a_mouse_wheel_steps_and_a_trackpad_scrolls(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    app.scroll(ScrollDelta::Lines(point(0., -1.)));
    assert_eq!(app.at(), 7);
    app.scroll(ScrollDelta::Lines(point(0., 0.5)));
    assert_eq!(app.at(), 7);
    app.scroll(ScrollDelta::Lines(point(0., 0.5)));
    assert_eq!(app.at(), 6);
    app.log();
    app.scroll(ScrollDelta::Pixels(point(px(0.), px(-ROW * 1.3))));
    assert_eq!(app.at(), 7);
    assert!(!app.centered("hour", 7), "it follows the fingers");
    assert_eq!(app.commits(), [0; 0]);
    app.settle();
    assert!(app.centered("hour", 7));
    assert_eq!(app.commits(), [7]);
}

#[gpui::test]
fn a_finger_turns_it_and_taps_a_row(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, _| alarm.motion = 1.);
    let start = app.rect("hour").center();
    let touch = |app: &mut App, phase, by: f32| {
        app.frame(50);
        app.cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: start + point(px(0.), px(by)),
            predicted_position: None,
            force: None,
        });
        app.cx.run_until_parked();
    };
    touch(&mut app, TouchPhase::Started, 0.);
    touch(&mut app, TouchPhase::Moved, ROW * 0.6);
    touch(&mut app, TouchPhase::Moved, ROW);
    assert_eq!(app.at(), 5);
    app.frame(300);
    touch(&mut app, TouchPhase::Ended, ROW);
    app.settle();
    assert_eq!(app.commits(), [5]);

    touch(&mut app, TouchPhase::Started, 0.);
    touch(&mut app, TouchPhase::Moved, ROW * 2.);
    touch(&mut app, TouchPhase::Cancelled, ROW * 2.);
    app.settle();
    assert_eq!(app.at(), 5);

    touch(&mut app, TouchPhase::Started, ROW * 2.);
    touch(&mut app, TouchPhase::Ended, ROW * 2.);
    app.settle();
    assert_eq!(app.commits(), [7]);
    assert!(app.centered("hour", 7));
}

#[gpui::test]
fn escape_puts_a_drag_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let to = app.pull("hour", -ROW * 3.);
    assert_eq!(app.at(), 9);
    app.keys("escape");
    assert_eq!(app.log().last(), Some(&(Change::Live, 6)));
    app.drop(to);
    assert_eq!(app.at(), 6);
    assert!(app.centered("hour", 6));
    assert_eq!(app.log(), [(Change::Live, 0); 0]);
}

#[gpui::test]
fn disabled_options_are_skipped_and_a_disabled_wheel_stays(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, cx| {
        alarm.hour.set_disabled_options([7, 8], cx);
        alarm.half.set_disabled(true, cx);
    });
    app.enter();
    app.keys("down");
    assert_eq!(app.at(), 9);
    app.drag("hour", ROW);
    assert_ne!(app.at(), 8);
    app.keys("right right");
    assert_eq!(app.focused(), "minute");
    app.drag("half", -ROW);
    assert_eq!(app.half.selected(), Some(0));
}

#[gpui::test]
fn the_app_can_refuse_an_option(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, _| alarm.refuse = Some(7));
    app.enter();
    app.keys("down");
    assert_eq!(app.log(), [(Change::Live, 7)]);
    assert_eq!(app.at(), 6);
    assert!(app.centered("hour", 6));
}

#[gpui::test]
fn options_can_go_away_during_a_drag(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let to = app.pull("hour", -ROW * 4.);
    let hour = app.hour.clone();
    let moved = app
        .cx
        .update(|_, cx| hour.set_labels(["01", "02", "03"], cx));
    assert_eq!(moved, Some(2));
    app.frame(200);
    app.drop(to);
    assert_eq!(app.at(), 2);
    assert!(app.centered("hour", 2));
    assert_eq!(app.focused(), "hour");
    app.cx.update(|window, cx| {
        hour.set_labels([""; 0], cx);
        window.refresh();
    });
    app.keys("down");
    assert_eq!(hour.selected(), None);
}

#[gpui::test]
fn each_wheel_is_announced_with_its_name_and_value(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    app.enter();
    app.keys("down");
    let heard = app.heard();
    for part in [
        "\"label\":\"Alarm\"",
        "\"label\":\"Hour\"",
        "\"label\":\"Half\"",
        "\"value\":\"08\"",
        "\"value\":\"AM\"",
        "\"numeric_value\":8.0",
        "\"max_numeric_value\":12.0",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn the_app_can_refuse_an_option_that_a_trackpad_scrolls_to(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, _| alarm.refuse = Some(7));
    app.scroll(ScrollDelta::Pixels(point(px(0.), px(-ROW))));
    app.settle();
    assert_eq!(app.at(), 6);
    assert!(app.centered("hour", 6));
    assert_eq!(app.commits(), [0; 0]);
}

#[gpui::test]
fn escape_ends_a_scroll_where_it_began(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    app.enter();
    app.scroll(ScrollDelta::Pixels(point(px(0.), px(-ROW * 2.))));
    assert_eq!(app.at(), 8);
    app.keys("escape");
    app.settle();
    assert_eq!(app.at(), 6);
    assert_eq!(app.commits(), [0; 0]);
}

#[gpui::test]
fn a_scroll_across_the_wheel_is_left_to_the_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_, _| {});
    let passed = |app: &App| app.passed.get();
    app.scroll(ScrollDelta::Pixels(point(px(-60.), px(-ROW))));
    app.scroll(ScrollDelta::Lines(point(-1., 0.)));
    assert_eq!((app.at(), passed(&app)), (6, 2));
    app.scroll(ScrollDelta::Pixels(point(px(-3.), px(-ROW))));
    assert_eq!((app.at(), passed(&app)), (7, 2));
}

#[gpui::test]
fn a_wheel_without_options_takes_no_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |alarm, cx| {
        alarm.minute.set_labels([""; 0], cx);
    });
    app.enter();
    app.keys("right");
    assert_eq!(app.focused(), "half");
    app.drag("minute", ROW);
    assert_eq!(app.focused(), "half");
    assert_eq!(app.minute.selected(), None);
    assert!(app.heard().contains("Disabled"));
}
