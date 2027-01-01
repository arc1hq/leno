#![cfg(test)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    Bounds, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Keystroke, LongPressEvent,
    Modifiers, MouseButton, Pixels, Point, Render, ScrollDelta, ScrollEvent, SharedString,
    TestAppContext, TouchPhase, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui::scroll_area::Orientation;
use leno_gpui_ui::{
    WeekView, theme,
    week_view::{Change, Day, Event, Model, Moment, Slot, Tone},
};

const NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

struct Plan {
    model: Model,
    after: FocusHandle,
    events: Vec<(String, Slot, bool)>,
    days: i32,
    width: f32,
    disabled: bool,
    fixed: bool,
    rtl: bool,
    /// Why every change is refused.
    refusal: Option<&'static str>,
    changes: Rc<RefCell<Vec<Change>>>,
    opened: Rc<RefCell<Vec<String>>>,
    added: Rc<Cell<usize>>,
}

impl Plan {
    fn take(&mut self, change: &Change) -> Result<(), SharedString> {
        self.changes.borrow_mut().push(change.clone());
        if let Some(reason) = self.refusal {
            return Err(reason.into());
        }
        match change {
            Change::Add(slot) => {
                self.added.set(self.added.get() + 1);
                let key = format!("added-{}", self.added.get());
                self.events.push((key, *slot, false));
            }
            Change::Move(key, slot) => {
                if let Some(event) = self.events.iter_mut().find(|(k, ..)| k == key) {
                    event.1 = *slot;
                }
            }
            Change::Remove(key) => self.events.retain(|(k, ..)| k != key),
        }
        Ok(())
    }
}

impl Render for Plan {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let days = (0..self.days).zip(NAMES);
        let days = days.map(|(day, name)| Day::new(day, &name[..3]).name(name));
        let events = self.events.iter().map(|(key, slot, locked)| {
            Event::new(key.clone(), key.clone(), *slot)
                .tone(Tone::Info)
                .locked(*locked)
        });
        let (view, opened) = (cx.entity(), self.opened.clone());
        let mut week = WeekView::new(theme(false), "week", "Team")
            .days(days)
            .events(events.collect::<Vec<_>>())
            .working_hours(540, 1020)
            .now(Moment::new(2, 600))
            .disabled(self.disabled)
            .rtl(self.rtl)
            .on_open(move |key, _, _| opened.borrow_mut().push(key.to_owned()));
        if !self.fixed {
            week = week.on_change(move |change, _, cx| {
                view.update(cx, |plan, cx| {
                    cx.notify();
                    plan.take(change)
                })
            });
        }
        let week = week.build(&self.model.clone(), window, cx);
        div()
            .size_full()
            .child(div().w(px(self.width)).h(px(500.)).child(week))
            .child(div().id("after").track_focus(&self.after).size(px(20.)))
    }
}

type View = Entity<Plan>;

fn slot(day: i32, from: u16, to: u16) -> Slot {
    Slot::new(Moment::new(day, from), Moment::new(day, to))
}

/// Five days of 100 pixels, and 48 pixels for an hour.
fn open<'a>(
    cx: &'a mut TestAppContext,
    events: &[(&str, Slot)],
) -> (View, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Plan {
        model: Model::new(cx),
        after: cx.focus_handle().tab_stop(true),
        events: events
            .iter()
            .map(|(key, slot)| ((*key).to_owned(), *slot, false))
            .collect(),
        days: 5,
        width: 564.,
        disabled: false,
        fixed: false,
        rtl: false,
        refusal: None,
        changes: Rc::default(),
        opened: Rc::default(),
        added: Rc::default(),
    });
    cx.simulate_resize(size(px(700.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Plan)) {
    view.update(cx, |plan, cx| {
        change(plan);
        cx.notify();
    });
    cx.run_until_parked();
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = view.read(cx).model.focus_handle(cx);
        handle.focus(window, cx);
    });
    cx.run_until_parked();
}

fn has_focus(view: &View, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).is_focused(window))
}

fn active(view: &View, cx: &VisualTestContext) -> Option<SharedString> {
    view.read_with(cx, |plan, _| plan.model.active())
}

fn slot_of(view: &View, cx: &VisualTestContext, key: &str) -> Option<Slot> {
    view.read_with(cx, |plan, _| {
        let event = plan.events.iter().find(|(k, ..)| k == key);
        event.map(|(_, slot, _)| *slot)
    })
}

fn changes(view: &View, cx: &VisualTestContext) -> Vec<Change> {
    view.read_with(cx, |plan, _| plan.changes.take())
}

fn opened(view: &View, cx: &VisualTestContext) -> Vec<String> {
    view.read_with(cx, |plan, _| plan.opened.take())
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(String::leak(name.to_owned()))
}

fn scrolled(view: &View, cx: &VisualTestContext) -> [f32; 2] {
    view.read_with(cx, |plan, _| {
        let area = plan.model.area();
        [Orientation::Horizontal, Orientation::Vertical].map(|o| area.offset(o))
    })
}

/// The point at a time in the middle of a column.
fn at(cx: &mut VisualTestContext, column: f32, minute: f32) -> Point<Pixels> {
    let hours = bounds(cx, "week-hours").unwrap();
    hours.origin + point(px(column * 100. + 50.), px(minute * 0.8))
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        // The app around a view decides about Tab.
        match key {
            "tab" => cx.update(Window::focus_next),
            "shift-tab" => cx.update(Window::focus_prev),
            _ => cx.simulate_keystrokes(key),
        }
        // A Mac takes a fast second press for a repeat of a held key.
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    }
}

fn tree(cx: &mut VisualTestContext) -> String {
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    tree.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[gpui::test]
fn it_opens_at_the_first_working_hour_and_shows_every_event(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        &[
            ("standup", slot(0, 540, 555)),
            (
                "deploy",
                Slot::new(Moment::new(1, 1380), Moment::new(2, 60)),
            ),
            ("fair", Slot::days(0, 2)),
        ],
    );
    let hours = bounds(cx, "week-hours").unwrap();
    assert!((hours.size.width - px(500.)).abs() < px(0.5));
    assert_eq!(hours.size.height, px(1152.));
    // Nine o'clock lies just below the top of the view.
    assert!((scrolled(&view, cx)[1] - 420.).abs() < 0.5);
    let standup = bounds(cx, "week-event-standup-0").unwrap();
    assert_eq!(standup.size.height, px(20.));
    let whole = bounds(cx, "week-event-fair-0").unwrap();
    assert!((whole.size.width - px(300.)).abs() < px(0.5));
    assert_eq!(whole.size.height, px(20.));
    let first = bounds(cx, "week-event-deploy-0").unwrap();
    let second = bounds(cx, "week-event-deploy-1").unwrap();
    assert_eq!(first.bottom(), hours.bottom());
    assert_eq!(second.top(), hours.top());
    assert!((second.left() - first.left() - px(100.)).abs() < px(0.5));
    let now = bounds(cx, "week-now").unwrap();
    assert!((now.left() - hours.left() - px(200.)).abs() < px(0.5));
}

#[gpui::test]
fn a_drag_on_empty_time_adds_an_event_and_a_click_adds_an_hour(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[]);
    let from = at(cx, 1., 600.);
    down(cx, from);
    let to = at(cx, 1., 640.);
    drag(cx, to);
    assert!(bounds(cx, "week-event-new-0").is_some());
    up(cx, to);
    assert_eq!(changes(&view, cx), [Change::Add(slot(1, 600, 645))]);
    assert_eq!(active(&view, cx).as_deref(), Some("added-1"));
    assert!(has_focus(&view, cx));

    let click = at(cx, 3., 605.);
    down(cx, click);
    up(cx, click);
    assert_eq!(changes(&view, cx), [Change::Add(slot(3, 600, 660))]);

    let row = bounds(cx, "week-all-day").unwrap();
    let from = row.origin + point(px(150.), px(10.));
    down(cx, from);
    drag(cx, from + point(px(200.), px(0.)));
    up(cx, from + point(px(200.), px(0.)));
    assert_eq!(changes(&view, cx), [Change::Add(Slot::days(1, 3))]);
}

#[gpui::test]
fn a_drag_moves_an_event_across_days_and_its_ends_resize_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 720))]);
    let from = at(cx, 0., 660.);
    down(cx, from);
    let to = at(cx, 2., 692.);
    drag(cx, to);
    let moving = bounds(cx, "week-event-review-0").unwrap();
    let hours = bounds(cx, "week-hours").unwrap();
    assert!((moving.left() - hours.left() - px(200.)).abs() < px(0.5));
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(0, 600, 720)));
    up(cx, to);
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(2, 630, 750)));

    let top = at(cx, 2., 632.);
    down(cx, top);
    let to = at(cx, 2., 572.);
    drag(cx, to);
    up(cx, to);
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(2, 570, 750)));
    let bottom = at(cx, 2., 748.);
    down(cx, bottom);
    let to = at(cx, 2., 778.);
    drag(cx, to);
    up(cx, to);
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(2, 570, 780)));
    assert_eq!(changes(&view, cx).len(), 3);
    assert_eq!(opened(&view, cx), [""; 0]);
}

#[gpui::test]
fn either_piece_of_a_night_moves_the_whole_event(cx: &mut TestAppContext) {
    let night = Slot::new(Moment::new(1, 1380), Moment::new(2, 60));
    let (view, cx) = open(cx, &[("deploy", night)]);
    let area = view.read_with(cx, |plan, _| plan.model.area().clone());
    area.set_offset(Orientation::Vertical, 0.);
    set(&view, cx, |_| {});
    let from = at(cx, 2., 30.);
    down(cx, from);
    let to = at(cx, 3., 90.);
    drag(cx, to);
    up(cx, to);
    let later = Slot::new(Moment::new(3, 0), Moment::new(3, 120));
    assert_eq!(slot_of(&view, cx, "deploy"), Some(later));
}

#[gpui::test]
fn a_click_opens_an_event_and_a_drag_does_not(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 720))]);
    let middle = at(cx, 0., 660.);
    down(cx, middle);
    up(cx, middle);
    assert_eq!(opened(&view, cx), ["review"]);
    assert_eq!(changes(&view, cx), []);
    assert_eq!(active(&view, cx).as_deref(), Some("review"));
}

#[gpui::test]
fn escape_puts_back_a_drag_and_the_rest_of_it_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 720))]);
    let from = at(cx, 0., 660.);
    down(cx, from);
    let to = at(cx, 2., 660.);
    drag(cx, to);
    keys(cx, "escape");
    drag(cx, to);
    up(cx, to);
    assert_eq!(changes(&view, cx), []);
    assert_eq!(opened(&view, cx), [""; 0]);
    let back = bounds(cx, "week-event-review-0").unwrap();
    assert!((back.left() - bounds(cx, "week-hours").unwrap().left()).abs() < px(0.5));
    assert!(has_focus(&view, cx));
}

#[gpui::test]
fn a_drag_near_an_edge_scrolls_while_the_pointer_rests(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    let from = at(cx, 0., 630.);
    down(cx, from);
    let before = scrolled(&view, cx)[1];
    let edge = point(from.x, px(498.));
    drag(cx, edge);
    for _ in 0..30 {
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
    let after = scrolled(&view, cx)[1];
    assert!(after > before + 200., "{before} {after}");
    let hours = bounds(cx, "week-hours").unwrap();
    let under = (edge.y - hours.top()).as_f32() / 0.8;
    up(cx, edge);
    let start = f32::from(slot_of(&view, cx, "review").unwrap().start.minute);
    assert!((start + 30. - under).abs() <= 15., "{start} {under}");
}

#[gpui::test]
fn an_event_that_goes_away_ends_its_drag(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        &[
            ("review", slot(0, 600, 720)),
            ("lunch", slot(0, 750, 780)),
            ("retro", slot(4, 600, 660)),
        ],
    );
    let from = at(cx, 0., 660.);
    down(cx, from);
    let to = at(cx, 2., 660.);
    drag(cx, to);
    set(&view, cx, |plan| plan.events.retain(|e| e.0 != "review"));
    drag(cx, from);
    up(cx, from);
    assert_eq!(changes(&view, cx), []);
    assert!(has_focus(&view, cx));
    assert!(active(&view, cx).is_some_and(|key| key != "review"));
    keys(cx, "enter");
    assert_eq!(opened(&view, cx).len(), 1);
}

#[gpui::test]
fn one_tab_stop_leads_to_an_event_in_view_and_the_arrows_go_by_place(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        &[
            ("early", slot(0, 60, 120)),
            ("review", slot(0, 600, 660)),
            ("lunch", slot(0, 720, 780)),
            ("retro", slot(1, 630, 690)),
            ("fair", Slot::days(1, 2)),
        ],
    );
    cx.simulate_keystrokes("tab");
    keys(cx, "tab");
    assert!(has_focus(&view, cx));
    assert_eq!(active(&view, cx).as_deref(), Some("review"));
    for (key, to) in [
        ("down", "lunch"),
        ("right", "retro"),
        ("up", "fair"),
        ("down", "retro"),
        ("left", "review"),
        ("home", "fair"),
        ("end", "retro"),
    ] {
        keys(cx, key);
        assert_eq!(active(&view, cx).as_deref(), Some(to), "{key}");
    }
    keys(cx, "left up");
    assert_eq!(active(&view, cx).as_deref(), Some("early"));
    assert!(scrolled(&view, cx)[1] <= 48.);
    keys(cx, "enter");
    assert_eq!(opened(&view, cx), ["early"]);
    keys(cx, "tab");
    assert!(!has_focus(&view, cx));
}

#[gpui::test]
fn the_keyboard_moves_and_resizes_an_event(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    focus(&view, cx);
    keys(cx, "space right down shift-down shift-down");
    assert_eq!(changes(&view, cx), []);
    keys(cx, "enter");
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(1, 615, 705)));
    assert_eq!(opened(&view, cx), [""; 0]);

    keys(cx, "space left escape");
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(1, 615, 705)));
    assert_eq!(changes(&view, cx).len(), 1);
    // Leaving the grid puts the event back too.
    keys(cx, "space left tab");
    assert!(!has_focus(&view, cx));
    keys(cx, "shift-tab enter");
    assert_eq!(opened(&view, cx), ["review"]);
    assert_eq!(changes(&view, cx), []);
}

#[gpui::test]
fn a_held_key_picks_up_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    focus(&view, cx);
    cx.simulate_keystrokes("space");
    for _ in 0..3 {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("space").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
    }
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    keys(cx, "right space");
    assert_eq!(changes(&view, cx).len(), 1);
}

#[gpui::test]
fn the_keyboard_adds_an_event_at_a_chosen_time(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[]);
    focus(&view, cx);
    keys(cx, "enter");
    // It starts today, at the first working hour.
    assert!(bounds(cx, "week-event-new-0").is_some());
    keys(cx, "left down down shift-up enter");
    assert_eq!(changes(&view, cx), [Change::Add(slot(1, 570, 615))]);
    assert_eq!(active(&view, cx).as_deref(), Some("added-1"));

    // The next one follows the active event.
    keys(cx, "n enter");
    assert_eq!(changes(&view, cx), [Change::Add(slot(1, 615, 675))]);
    keys(cx, "n down escape");
    assert_eq!(changes(&view, cx), []);
    assert!(bounds(cx, "week-event-new-0").is_none());

    let model = view.read_with(cx, |plan, _| plan.model.clone());
    cx.update(|window, cx| {
        window.blur(cx);
        model.add(None, window, cx);
    });
    cx.run_until_parked();
    assert!(has_focus(&view, cx));
    keys(cx, "enter");
    assert_eq!(changes(&view, cx).len(), 1);
}

#[gpui::test]
fn delete_removes_an_event_and_goes_to_its_neighbor(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        &[
            ("review", slot(0, 600, 660)),
            ("lunch", slot(0, 720, 780)),
            ("retro", slot(4, 600, 660)),
        ],
    );
    focus(&view, cx);
    keys(cx, "delete");
    assert_eq!(changes(&view, cx), [Change::Remove("review".into())]);
    assert_eq!(active(&view, cx).as_deref(), Some("lunch"));
    assert!(has_focus(&view, cx));
    keys(cx, "backspace");
    assert_eq!(active(&view, cx).as_deref(), Some("retro"));
    keys(cx, "backspace");
    assert_eq!(active(&view, cx), None);
    assert!(has_focus(&view, cx));
}

#[gpui::test]
fn a_refused_drag_goes_back_and_the_keyboard_tries_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    cx.simulate_accessibility_activation();
    set(&view, cx, |plan| {
        plan.refusal = Some("Ada is busy then.");
    });
    let from = at(cx, 0., 630.);
    down(cx, from);
    let to = at(cx, 2., 630.);
    drag(cx, to);
    up(cx, to);
    assert_eq!(changes(&view, cx).len(), 1);
    let left = bounds(cx, "week-hours").unwrap().left();
    let review = bounds(cx, "week-event-review-0").unwrap();
    assert!((review.left() - left).abs() < px(0.5));
    assert!(tree(cx).contains("Ada is busy then."));

    keys(cx, "space right enter");
    let review = bounds(cx, "week-event-review-0").unwrap();
    assert!((review.left() - left - px(100.)).abs() < px(0.5));
    set(&view, cx, |plan| plan.refusal = None);
    keys(cx, "right enter");
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(2, 600, 660)));
}

#[gpui::test]
fn a_locked_event_opens_and_does_not_move(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    cx.simulate_accessibility_activation();
    set(&view, cx, |plan| plan.events[0].2 = true);
    let from = at(cx, 0., 630.);
    down(cx, from);
    let to = at(cx, 2., 630.);
    drag(cx, to);
    up(cx, to);
    assert_eq!(opened(&view, cx), [""; 0]);
    keys(cx, "space right delete");
    assert_eq!(changes(&view, cx), []);
    let said = tree(cx);
    assert!(said.contains("is locked."), "{said}");
    assert!(said.contains("\"Locked\""), "{said}");
    down(cx, from);
    up(cx, from);
    assert_eq!(opened(&view, cx), ["review"]);
}

#[gpui::test]
fn without_a_handler_people_can_only_open_events(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    set(&view, cx, |plan| plan.fixed = true);
    let empty = at(cx, 2., 630.);
    down(cx, empty);
    up(cx, empty);
    keys(cx, "n");
    assert!(bounds(cx, "week-event-new-0").is_none());
    let event = at(cx, 0., 630.);
    down(cx, event);
    up(cx, event);
    assert_eq!(opened(&view, cx), ["review"]);
}

#[gpui::test]
fn a_disabled_week_takes_no_focus_and_no_press(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    cx.simulate_accessibility_activation();
    let from = at(cx, 0., 630.);
    down(cx, from);
    let to = at(cx, 2., 630.);
    drag(cx, to);
    // It can become disabled in the middle of a drag.
    set(&view, cx, |plan| plan.disabled = true);
    up(cx, to);
    assert!(!has_focus(&view, cx));
    down(cx, from);
    up(cx, from);
    keys(cx, "tab");
    assert!(!has_focus(&view, cx));
    assert_eq!(opened(&view, cx), [""; 0]);
    assert_eq!(changes(&view, cx), []);
    assert!(tree(cx).contains("\"Disabled\""));
}

#[gpui::test]
fn assistive_technology_gets_one_option_for_each_event(cx: &mut TestAppContext) {
    let night = Slot::new(Moment::new(1, 1380), Moment::new(2, 60));
    let (view, cx) = open(cx, &[("deploy", night), ("fair", Slot::days(0, 1))]);
    cx.simulate_accessibility_activation();
    focus(&view, cx);
    let said = tree(cx);
    for part in [
        "\"Team\"",
        "ListBox",
        "\"event\"",
        "\"deploy, Tuesday 23:00 to Wednesday 01:00\"",
        "\"fair, Monday to Tuesday",
        "Space picks it up",
    ] {
        assert!(said.contains(part), "missing {part}: {said}");
    }
    assert_eq!(said.matches("\"deploy, ").count(), 1);
    keys(cx, "space right");
    let said = tree(cx);
    assert!(
        said.contains("\"fair, Tuesday to Wednesday, all day.\""),
        "{said}"
    );
}

#[gpui::test]
fn a_long_press_moves_an_event_and_a_tap_opens_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 660))]);
    let from = at(cx, 0., 630.);
    let to = at(cx, 1., 690.);
    for (phase, position) in [
        (TouchPhase::Started, from),
        (TouchPhase::Moved, to),
        (TouchPhase::Ended, to),
    ] {
        cx.simulate_event(LongPressEvent {
            phase,
            start_position: from,
            position,
        });
        cx.run_until_parked();
    }
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(1, 660, 720)));
    for (phase, position) in [
        (TouchPhase::Started, to),
        (TouchPhase::Moved, from),
        (TouchPhase::Cancelled, from),
    ] {
        cx.simulate_event(LongPressEvent {
            phase,
            start_position: to,
            position,
        });
        cx.run_until_parked();
    }
    assert_eq!(slot_of(&view, cx, "review"), Some(slot(1, 660, 720)));
    assert_eq!(opened(&view, cx), [""; 0]);
}

#[gpui::test]
fn narrow_days_scroll_sideways_with_their_headings(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("retro", slot(4, 600, 660))]);
    set(&view, cx, |plan| plan.width = 364.);
    set(&view, cx, |_| {});
    let hours = bounds(cx, "week-hours").unwrap();
    assert_eq!(hours.size.width, px(480.));
    let over = at(cx, 0., 700.);
    cx.simulate_event(ScrollEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(-60.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    set(&view, cx, |_| {});
    assert!(scrolled(&view, cx)[0] > 0.);
    let day = bounds(cx, "week-day-1").unwrap();
    let hours = bounds(cx, "week-hours").unwrap();
    let row = bounds(cx, "week-all-day").unwrap();
    assert!((day.left() - hours.left() - px(96.)).abs() < px(0.5));
    assert!((row.left() - hours.left()).abs() < px(0.5));
    focus(&view, cx);
    keys(cx, "end");
    set(&view, cx, |_| {});
    assert!((scrolled(&view, cx)[0] - 180.).abs() < 0.5);
}

#[gpui::test]
fn days_run_from_right_to_left(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        &[("review", slot(0, 600, 660)), ("retro", slot(1, 600, 660))],
    );
    set(&view, cx, |plan| plan.rtl = true);
    let hours = bounds(cx, "week-hours").unwrap();
    let review = bounds(cx, "week-event-review-0").unwrap();
    assert!((hours.right() - review.right()).abs() < px(0.5));
    let heading = bounds(cx, "week-day-0").unwrap();
    assert!((heading.left() - review.left()).abs() < px(0.5));
    let now = bounds(cx, "week-now").unwrap();
    assert!((now.left() - hours.left() - px(200.)).abs() < px(0.5));
    focus(&view, cx);
    keys(cx, "left");
    assert_eq!(active(&view, cx).as_deref(), Some("retro"));
    keys(cx, "space left enter");
    assert_eq!(slot_of(&view, cx, "retro"), Some(slot(2, 600, 660)));
}

/// The point on a whole day.
fn whole(cx: &mut VisualTestContext, day: f32) -> Point<Pixels> {
    let row = bounds(cx, "week-all-day").unwrap();
    point(row.left() + px(day * 100. + 50.), row.top() + px(10.))
}

#[gpui::test]
fn a_drag_moves_an_event_between_whole_days_and_hours(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("review", slot(0, 600, 720))]);
    let (hours, days) = (at(cx, 0., 660.), whole(cx, 2.));
    down(cx, hours);
    drag(cx, days);
    let row = bounds(cx, "week-all-day").unwrap();
    let review = bounds(cx, "week-event-review-0").unwrap();
    assert!(
        row.contains(&review.center()),
        "it shows where it will land"
    );
    up(cx, days);
    assert_eq!(slot_of(&view, cx, "review"), Some(Slot::days(2, 2)));
    assert_eq!(active(&view, cx).as_deref(), Some("review"));
    assert!(has_focus(&view, cx));

    changes(&view, cx);
    let hours = at(cx, 1., 660.);
    down(cx, days);
    drag(cx, hours);
    keys(cx, "escape");
    up(cx, hours);
    assert_eq!(changes(&view, cx), []);
    set(&view, cx, |plan| plan.refusal = Some("Ada is busy then."));
    down(cx, days);
    drag(cx, hours);
    up(cx, hours);
    assert_eq!(changes(&view, cx).len(), 1);
    let review = bounds(cx, "week-event-review-0").unwrap();
    assert!(row.contains(&review.center()), "a refusal puts it back");

    set(&view, cx, |plan| plan.refusal = None);
    down(cx, days);
    drag(cx, hours);
    up(cx, hours);
    let after = slot_of(&view, cx, "review").unwrap();
    assert!(!after.all_day);
    assert_eq!((after.start.day, after.end.day), (1, 1));
    assert_eq!(opened(&view, cx), [""; 0]);
}

#[gpui::test]
fn the_keyboard_moves_an_event_between_whole_days_and_hours(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, &[("fair", Slot::days(0, 1))]);
    focus(&view, cx);
    keys(cx, "space down right enter");
    let fair = slot_of(&view, cx, "fair").unwrap();
    assert!(!fair.all_day, "{fair:?}");
    assert_eq!((fair.start.day, fair.start.minute), (1, 540));
    assert_eq!(active(&view, cx).as_deref(), Some("fair"));
    keys(cx, "space down escape");
    assert_eq!(slot_of(&view, cx, "fair"), Some(fair));
    set(&view, cx, |plan| plan.events[0].1 = slot(1, 0, 60));
    keys(cx, "space up enter");
    assert_eq!(slot_of(&view, cx, "fair"), Some(Slot::days(1, 1)));
}

#[gpui::test]
fn a_title_stays_in_view_and_a_lock_follows_it(cx: &mut TestAppContext) {
    let night = Slot::new(Moment::new(1, 1380), Moment::new(2, 900));
    let (view, cx) = open(cx, &[("deploy", night), ("fair", Slot::days(0, 2))]);
    set(&view, cx, |_| {});
    let edge = bounds(cx, "week-all-day").unwrap().bottom();
    let title = bounds(cx, "week-title-deploy-1").unwrap();
    assert!(
        title.top() >= edge && title.top() < edge + px(20.),
        "{title:?}"
    );
    assert!(bounds(cx, "week-lock-deploy-1").is_none());
    set(&view, cx, |plan| {
        plan.events[0].2 = true;
        plan.width = 364.;
    });
    assert!(bounds(cx, "week-lock-deploy-1").is_some());

    let over = at(cx, 0., 700.);
    cx.simulate_event(ScrollEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(-120.), px(0.))),
        ..Default::default()
    });
    set(&view, cx, |_| {});
    let hidden = scrolled(&view, cx)[0];
    assert!(hidden > 100., "{hidden}");
    let row = bounds(cx, "week-all-day").unwrap();
    let title = bounds(cx, "week-title-fair-0").unwrap();
    let text = f32::from(title.right() - row.left());
    assert!(text > hidden + 20., "{text} {hidden}");
}
