use crate::support::{click_at, close, focused, held, node, press, rect, space};
use leno_rune::spans::piece_key;
use leno_rune_ui::week_view::{Change, Day, Event, Model, Moment, Slot, Tone};
use leno_rune_ui::{WeekView, theme};
use rune::{
    Cx, Direction, El, Env, Key, KeyEvent, Mods, PhysicalKeyCode, Runtime, TouchPhase, col, el,
    rune_a11y::{Action, Role},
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

struct App {
    model: Model,
    events: Vec<(String, Slot, bool)>,
    days: i32,
    width: f32,
    disabled: bool,
    fixed: bool,
    dir: Direction,
    /// Why every change is refused.
    refusal: Option<&'static str>,
    changes: Vec<Change>,
    opened: Vec<String>,
    added: usize,
}

impl App {
    fn take(&mut self, change: &Change) -> Result<(), String> {
        self.changes.push(change.clone());
        if let Some(reason) = self.refusal {
            return Err(reason.into());
        }
        match change {
            Change::Add(slot) => {
                self.added += 1;
                self.events
                    .push((format!("added-{}", self.added), *slot, false));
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

fn view(s: &App, _: &mut Cx<App>) -> El {
    let days = (0..s.days).zip(NAMES);
    let days = days.map(|(day, name)| Day::new(day, &name[..3]).name(name));
    let events = s.events.iter().map(|(key, slot, locked)| {
        Event::new(key.as_str(), key.as_str(), *slot)
            .tone(Tone::Info)
            .locked(*locked)
    });
    let week = WeekView::new(theme(false), "week", "Team")
        .days(days)
        .events(events)
        .working_hours(540, 1020)
        .now(Moment::new(2, 600))
        .disabled(s.disabled)
        .on_open(|s: &mut App, key, _| s.opened.push(key.to_owned()));
    let week = if s.fixed {
        week
    } else {
        week.on_change(|s: &mut App, change, _| s.take(change))
    };
    col()
        .dir(s.dir)
        .child(el().key("before").size(20.0, 20.0).focusable(true))
        .child(
            col()
                .w(s.width)
                .h(500.0)
                .child(week.build(&s.model, |s: &mut App| &mut s.model)),
        )
        .child(el().key("after").size(20.0, 20.0).focusable(true))
}

fn slot(day: i32, from: u16, to: u16) -> Slot {
    Slot::new(Moment::new(day, from), Moment::new(day, to))
}

fn night() -> Slot {
    Slot::new(Moment::new(1, 1380), Moment::new(2, 60))
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..4 {
        rt.frame(0.0);
    }
}

/// Five days of 100 points, and 48 points for an hour.
fn open(events: &[(&str, Slot)]) -> Runtime<App> {
    open_with(events, |_| {})
}

fn open_with(events: &[(&str, Slot)], change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        model: Model::new(),
        events: events
            .iter()
            .map(|(key, slot)| ((*key).to_owned(), *slot, false))
            .collect(),
        days: 5,
        width: 564.0,
        disabled: false,
        fixed: false,
        dir: Direction::Ltr,
        refusal: None,
        changes: Vec::new(),
        opened: Vec::new(),
        added: 0,
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (700.0, 600.0), Env::default());
    settle(&mut rt);
    rt
}

fn focus(rt: &mut Runtime<App>) {
    while focused(rt) != "week" {
        press(rt, Key::Tab);
    }
    settle(rt);
}

fn keys(rt: &mut Runtime<App>, keys: &str) {
    for name in keys.split(' ') {
        let (shift, name) = match name.strip_prefix("shift-") {
            Some(name) => (true, name),
            None => (false, name),
        };
        let key = match name {
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "home" => Key::Home,
            "end" => Key::End,
            "enter" => Key::Enter,
            "escape" => Key::Escape,
            "delete" => Key::Delete,
            "backspace" => Key::Backspace,
            "tab" => Key::Tab,
            "space" => space(),
            text => Key::Text(text.into()),
        };
        let mods = Mods {
            shift,
            ..Mods::default()
        };
        rt.key(KeyEvent { key, mods });
        settle(rt);
    }
}

fn active(rt: &Runtime<App>) -> Option<String> {
    rt.state.model.active()
}

fn slot_of(rt: &Runtime<App>, key: &str) -> Option<Slot> {
    let event = rt.state.events.iter().find(|(k, ..)| k == key);
    event.map(|(_, slot, _)| *slot)
}

fn changes(rt: &mut Runtime<App>) -> Vec<Change> {
    std::mem::take(&mut rt.state.changes)
}

fn opened(rt: &mut Runtime<App>) -> Vec<String> {
    std::mem::take(&mut rt.state.opened)
}

fn set(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    settle(rt);
}

fn piece(rt: &Runtime<App>, key: &str, index: usize) -> [f32; 4] {
    rect(rt, &piece_key("week", key, index))
}

fn placing(rt: &Runtime<App>) -> bool {
    rt.presented("week-span-new-0").is_some()
}

fn said(rt: &mut Runtime<App>) -> String {
    let said = rt.take_announcements().into_iter().map(|(text, _)| text);
    said.collect::<Vec<_>>().join(" | ")
}

/// The point at a time in the middle of a column.
fn at(rt: &Runtime<App>, column: f32, minute: f32) -> (f32, f32) {
    let [x, y, ..] = rect(rt, "week-hours");
    (x + column * 100.0 + 50.0, y + minute * 0.8)
}

fn down(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    settle(rt);
}

fn drag(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    settle(rt);
}

fn up(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_up(x, y);
    settle(rt);
}

fn swipe(rt: &mut Runtime<App>, from: (f32, f32), to: (f32, f32)) {
    down(rt, from);
    drag(rt, to);
    up(rt, to);
}

#[test]
fn it_opens_at_the_first_working_hour_and_shows_every_event() {
    let rt = open(&[
        ("standup", slot(0, 540, 555)),
        ("deploy", night()),
        ("fair", Slot::days(0, 2)),
    ]);
    let [left, top, width, height] = rect(&rt, "week-hours");
    assert!(close(width, 500.0), "{width}");
    assert!(close(height, 1152.0), "{height}");
    // Nine o'clock lies just below the top of the view.
    let offset = rt.state.model.area().offset()[1];
    assert!(close(offset, 420.0), "{offset}");
    assert!(close(piece(&rt, "standup", 0)[3], 20.0));
    let [.., wide, high] = piece(&rt, "fair", 0);
    assert!(close(wide, 300.0) && close(high, 20.0), "{wide} {high}");
    let [x, y, _, h] = piece(&rt, "deploy", 0);
    let second = piece(&rt, "deploy", 1);
    assert!(close(y + h, top + height));
    assert!(close(second[1], top));
    assert!(close(second[0] - x, 100.0));
    assert!(close(rect(&rt, "week-now")[0] - left, 200.0));
}

#[test]
fn a_drag_on_empty_time_adds_an_event_and_a_click_adds_an_hour() {
    let mut rt = open(&[]);
    let (from, to) = (at(&rt, 1.0, 600.0), at(&rt, 1.0, 640.0));
    down(&mut rt, from);
    drag(&mut rt, to);
    assert!(placing(&rt));
    up(&mut rt, to);
    assert_eq!(changes(&mut rt), [Change::Add(slot(1, 600, 645))]);
    assert_eq!(active(&rt).as_deref(), Some("added-1"));
    assert_eq!(focused(&rt), "week");

    let click = at(&rt, 3.0, 605.0);
    click_at(&mut rt, click);
    assert_eq!(changes(&mut rt), [Change::Add(slot(3, 600, 660))]);

    let [x, y, ..] = rect(&rt, "week-all-day");
    swipe(&mut rt, (x + 150.0, y + 10.0), (x + 350.0, y + 10.0));
    assert_eq!(changes(&mut rt), [Change::Add(Slot::days(1, 3))]);
}

#[test]
fn a_drag_moves_an_event_across_days_and_its_ends_resize_it() {
    let mut rt = open(&[("review", slot(0, 600, 720))]);
    let (from, to) = (at(&rt, 0.0, 660.0), at(&rt, 2.0, 692.0));
    down(&mut rt, from);
    drag(&mut rt, to);
    let moved = piece(&rt, "review", 0)[0] - rect(&rt, "week-hours")[0];
    assert!(close(moved, 200.0), "{moved}");
    assert_eq!(slot_of(&rt, "review"), Some(slot(0, 600, 720)));
    up(&mut rt, to);
    assert_eq!(slot_of(&rt, "review"), Some(slot(2, 630, 750)));

    let (from, to) = (at(&rt, 2.0, 632.0), at(&rt, 2.0, 572.0));
    swipe(&mut rt, from, to);
    assert_eq!(slot_of(&rt, "review"), Some(slot(2, 570, 750)));
    let (from, to) = (at(&rt, 2.0, 748.0), at(&rt, 2.0, 778.0));
    swipe(&mut rt, from, to);
    assert_eq!(slot_of(&rt, "review"), Some(slot(2, 570, 780)));
    assert_eq!(changes(&mut rt).len(), 3);
    assert_eq!(opened(&mut rt), [""; 0]);
}

#[test]
fn either_piece_of_a_night_moves_the_whole_event() {
    let mut rt = open(&[("deploy", night())]);
    rt.wheel(300.0, 300.0, 2000.0);
    settle(&mut rt);
    let (from, to) = (at(&rt, 2.0, 30.0), at(&rt, 3.0, 90.0));
    swipe(&mut rt, from, to);
    let later = Slot::new(Moment::new(3, 0), Moment::new(3, 120));
    assert_eq!(slot_of(&rt, "deploy"), Some(later));
}

#[test]
fn a_click_opens_an_event_and_escape_puts_back_a_drag() {
    let mut rt = open(&[("review", slot(0, 600, 720))]);
    let (from, to) = (at(&rt, 0.0, 660.0), at(&rt, 2.0, 660.0));
    click_at(&mut rt, from);
    assert_eq!(opened(&mut rt), ["review"]);
    assert_eq!(active(&rt).as_deref(), Some("review"));

    down(&mut rt, from);
    drag(&mut rt, to);
    keys(&mut rt, "escape");
    drag(&mut rt, to);
    up(&mut rt, to);
    assert_eq!(changes(&mut rt), []);
    assert_eq!(opened(&mut rt), [""; 0]);
    assert!(close(
        piece(&rt, "review", 0)[0],
        rect(&rt, "week-hours")[0]
    ));
    assert_eq!(focused(&rt), "week");
}

#[test]
fn a_drag_near_an_edge_scrolls_while_the_pointer_rests() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    let from = at(&rt, 0.0, 630.0);
    down(&mut rt, from);
    let before = rt.state.model.area().offset()[1];
    let edge = (from.0, 518.0);
    rt.pointer_move(edge.0, edge.1);
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
    let after = rt.state.model.area().offset()[1];
    assert!(after > before + 200.0, "{before} {after}");
    let under = (edge.1 - rect(&rt, "week-hours")[1]) / 0.8;
    up(&mut rt, edge);
    let start = slot_of(&rt, "review").map_or(0.0, |slot| f32::from(slot.start.minute));
    assert!((start + 30.0 - under).abs() <= 15.0, "{start} {under}");
}

#[test]
fn an_event_that_goes_away_ends_its_drag() {
    let mut rt = open(&[
        ("review", slot(0, 600, 720)),
        ("lunch", slot(0, 750, 780)),
        ("retro", slot(4, 600, 660)),
    ]);
    let (from, to) = (at(&rt, 0.0, 660.0), at(&rt, 2.0, 660.0));
    down(&mut rt, from);
    drag(&mut rt, to);
    set(&mut rt, |s| s.events.retain(|e| e.0 != "review"));
    drag(&mut rt, from);
    up(&mut rt, from);
    assert_eq!(changes(&mut rt), []);
    assert_eq!(focused(&rt), "week");
    assert!(active(&rt).is_some_and(|key| key != "review"));
    keys(&mut rt, "enter");
    assert_eq!(opened(&mut rt).len(), 1);
}

#[test]
fn one_tab_stop_leads_to_an_event_in_view_and_the_arrows_go_by_place() {
    let mut rt = open(&[
        ("early", slot(0, 60, 120)),
        ("review", slot(0, 600, 660)),
        ("lunch", slot(0, 720, 780)),
        ("retro", slot(1, 630, 690)),
        ("fair", Slot::days(1, 2)),
    ]);
    keys(&mut rt, "tab tab");
    assert_eq!(focused(&rt), "week");
    assert_eq!(active(&rt).as_deref(), Some("review"));
    for (key, to) in [
        ("down", "lunch"),
        ("right", "retro"),
        ("up", "fair"),
        ("down", "retro"),
        ("left", "review"),
        ("home", "fair"),
        ("end", "retro"),
    ] {
        keys(&mut rt, key);
        assert_eq!(active(&rt).as_deref(), Some(to), "{key}");
    }
    keys(&mut rt, "left up");
    assert_eq!(active(&rt).as_deref(), Some("early"));
    assert!(rt.state.model.area().offset()[1] <= 48.0);
    keys(&mut rt, "enter");
    assert_eq!(opened(&mut rt), ["early"]);
    keys(&mut rt, "tab");
    assert_eq!(focused(&rt), "after");
}

#[test]
fn the_keyboard_moves_and_resizes_an_event() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    focus(&mut rt);
    keys(&mut rt, "space right down shift-down shift-down");
    assert_eq!(changes(&mut rt), []);
    keys(&mut rt, "enter");
    assert_eq!(slot_of(&rt, "review"), Some(slot(1, 615, 705)));
    assert_eq!(opened(&mut rt), [""; 0]);

    keys(&mut rt, "space left escape");
    assert_eq!(slot_of(&rt, "review"), Some(slot(1, 615, 705)));
    assert_eq!(changes(&mut rt).len(), 1);
    // Leaving the grid puts the event back too.
    keys(&mut rt, "space left tab");
    assert_eq!(focused(&rt), "after");
    keys(&mut rt, "shift-tab enter");
    assert_eq!(opened(&mut rt), ["review"]);
    assert_eq!(changes(&mut rt), []);
}

#[test]
fn a_held_key_picks_up_once() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    focus(&mut rt);
    keys(&mut rt, "space");
    for _ in 0..3 {
        held(&mut rt, PhysicalKeyCode::Space, space());
    }
    keys(&mut rt, "right space");
    assert_eq!(changes(&mut rt).len(), 1);
}

#[test]
fn the_keyboard_adds_an_event_at_a_chosen_time() {
    let mut rt = open(&[]);
    focus(&mut rt);
    keys(&mut rt, "enter");
    // It starts today, at the first working hour.
    assert!(placing(&rt));
    keys(&mut rt, "left down down shift-up enter");
    assert_eq!(changes(&mut rt), [Change::Add(slot(1, 570, 615))]);
    assert_eq!(active(&rt).as_deref(), Some("added-1"));

    // The next one follows the active event.
    keys(&mut rt, "n enter");
    assert_eq!(changes(&mut rt), [Change::Add(slot(1, 615, 675))]);
    keys(&mut rt, "n down escape");
    assert_eq!(changes(&mut rt), []);
    assert!(!placing(&rt));

    // A button can start it too, and another can go to an event.
    keys(&mut rt, "tab");
    rt.update(|s, tx| s.model.add(Some(("days".into(), 0.0)), tx));
    settle(&mut rt);
    assert_eq!(focused(&rt), "week");
    assert!(placing(&rt));
    keys(&mut rt, "enter");
    assert_eq!(changes(&mut rt), [Change::Add(Slot::days(0, 0))]);
    rt.update(|s, tx| s.model.show("added-1", tx));
    settle(&mut rt);
    assert_eq!(active(&rt).as_deref(), Some("added-1"));
}

#[test]
fn delete_removes_an_event_and_goes_to_its_neighbor() {
    let mut rt = open(&[
        ("review", slot(0, 600, 660)),
        ("lunch", slot(0, 720, 780)),
        ("retro", slot(4, 600, 660)),
    ]);
    focus(&mut rt);
    keys(&mut rt, "delete");
    assert_eq!(changes(&mut rt), [Change::Remove("review".into())]);
    assert_eq!(active(&rt).as_deref(), Some("lunch"));
    assert_eq!(focused(&rt), "week");
    keys(&mut rt, "backspace");
    assert_eq!(active(&rt).as_deref(), Some("retro"));
    keys(&mut rt, "backspace");
    assert_eq!(active(&rt).as_deref(), None);
    assert_eq!(focused(&rt), "week");
}

#[test]
fn a_refused_drag_goes_back_and_the_keyboard_tries_again() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    set(&mut rt, |s| s.refusal = Some("Ada is busy then."));
    let (from, to) = (at(&rt, 0.0, 630.0), at(&rt, 2.0, 630.0));
    swipe(&mut rt, from, to);
    assert_eq!(changes(&mut rt).len(), 1);
    let left = rect(&rt, "week-hours")[0];
    assert!(close(piece(&rt, "review", 0)[0], left));
    let heard = said(&mut rt);
    assert!(heard.contains("Ada is busy then."), "{heard}");

    keys(&mut rt, "space right enter");
    assert!(close(piece(&rt, "review", 0)[0], left + 100.0));
    set(&mut rt, |s| s.refusal = None);
    keys(&mut rt, "right enter");
    assert_eq!(slot_of(&rt, "review"), Some(slot(2, 600, 660)));
}

#[test]
fn a_locked_event_opens_and_does_not_move() {
    let mut rt = open_with(&[("review", slot(0, 600, 660))], |s| {
        for event in &mut s.events {
            event.2 = true;
        }
    });
    let (from, to) = (at(&rt, 0.0, 630.0), at(&rt, 2.0, 630.0));
    swipe(&mut rt, from, to);
    assert_eq!(opened(&mut rt), [""; 0]);
    keys(&mut rt, "space right delete");
    assert_eq!(changes(&mut rt), []);
    let heard = said(&mut rt);
    assert!(heard.contains("is locked."), "{heard}");
    let event = node(&rt, "week-span-review-0");
    assert_eq!(event.description(), Some("Locked"));
    click_at(&mut rt, from);
    assert_eq!(opened(&mut rt), ["review"]);
}

#[test]
fn without_a_handler_people_can_only_open_events() {
    let mut rt = open_with(&[("review", slot(0, 600, 660))], |s| s.fixed = true);
    let empty = at(&rt, 2.0, 630.0);
    click_at(&mut rt, empty);
    keys(&mut rt, "n");
    assert!(!placing(&rt));
    let event = at(&rt, 0.0, 630.0);
    click_at(&mut rt, event);
    assert_eq!(opened(&mut rt), ["review"]);
}

#[test]
fn a_disabled_week_takes_no_focus_and_no_press() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    let (from, to) = (at(&rt, 0.0, 630.0), at(&rt, 2.0, 630.0));
    down(&mut rt, from);
    drag(&mut rt, to);
    // It can become disabled in the middle of a drag.
    set(&mut rt, |s| s.disabled = true);
    up(&mut rt, to);
    assert_ne!(focused(&rt), "week");
    click_at(&mut rt, from);
    for _ in 0..3 {
        keys(&mut rt, "tab");
        assert_ne!(focused(&rt), "week");
    }
    assert_eq!(opened(&mut rt), [""; 0]);
    assert_eq!(changes(&mut rt), []);
    assert!(close(
        piece(&rt, "review", 0)[0],
        rect(&rt, "week-hours")[0]
    ));
    assert!(node(&rt, "week").is_disabled());
}

#[test]
fn assistive_technology_gets_one_option_for_each_event() {
    let mut rt = open(&[("deploy", night()), ("fair", Slot::days(0, 1))]);
    focus(&mut rt);
    let grid = node(&rt, "week");
    assert_eq!(grid.role(), Role::ListBox);
    assert_eq!(grid.label(), Some("Team"));
    assert!(
        grid.description()
            .is_some_and(|hint| hint.contains("Space picks it up"))
    );
    assert!(grid.active_descendant().is_some());
    let event = node(&rt, "week-span-deploy-0");
    assert_eq!(event.role(), Role::ListBoxOption);
    assert_eq!(event.role_description(), Some("event"));
    assert_eq!(
        event.label(),
        Some("deploy, Tuesday 23:00 to Wednesday 01:00")
    );
    let tree = rt.accessibility_tree();
    let options = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::ListBoxOption);
    assert_eq!(options.count(), 2);

    keys(&mut rt, "space right");
    let heard = said(&mut rt);
    assert!(
        heard.contains("fair, Tuesday to Wednesday, all day."),
        "{heard}"
    );
    keys(&mut rt, "escape");
    assert!(rt.accessibility_action("week-span-deploy-0", Action::Click, None));
    settle(&mut rt);
    assert_eq!(opened(&mut rt), ["deploy"]);
    assert_eq!(active(&rt).as_deref(), Some("deploy"));
}

#[test]
fn a_long_press_moves_an_event_and_a_tap_opens_it() {
    let mut rt = open(&[("review", slot(0, 600, 660))]);
    let (from, to) = (at(&rt, 0.0, 630.0), at(&rt, 1.0, 690.0));
    rt.touch(1, TouchPhase::Started, from.0, from.1, 0.0);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    rt.touch(1, TouchPhase::Moved, to.0, to.1, 1.1);
    settle(&mut rt);
    rt.touch(1, TouchPhase::Ended, to.0, to.1, 1.2);
    settle(&mut rt);
    assert_eq!(slot_of(&rt, "review"), Some(slot(1, 660, 720)));
    assert_eq!(opened(&mut rt), [""; 0]);

    rt.touch(2, TouchPhase::Started, to.0, to.1, 3.0);
    rt.touch(2, TouchPhase::Ended, to.0, to.1, 3.05);
    settle(&mut rt);
    assert_eq!(opened(&mut rt), ["review"]);
    assert_eq!(changes(&mut rt).len(), 1);
}

#[test]
fn a_finger_scrolls_and_changes_nothing() {
    let mut rt = open_with(&[("review", slot(0, 600, 660))], |s| s.width = 364.0);
    let (x, y) = at(&rt, 0.0, 630.0);
    let before = rt.state.model.area().offset();
    for (touch, by) in [(1, (0.0, -60.0)), (2, (-60.0, 0.0))] {
        let time = f64::from(u8::try_from(touch).unwrap_or(0));
        rt.touch(touch, TouchPhase::Started, x + 60.0, y, time);
        for step in 1_u8..=6 {
            let part = f32::from(step) / 6.0;
            let (to_x, to_y) = (x + 60.0 + by.0 * part, y + by.1 * part);
            let time = time + f64::from(step) * 0.03;
            rt.touch(touch, TouchPhase::Moved, to_x, to_y, time);
            rt.frame(0.03);
        }
        rt.touch(
            touch,
            TouchPhase::Ended,
            x + 60.0 + by.0,
            y + by.1,
            time + 0.5,
        );
        settle(&mut rt);
    }
    let after = rt.state.model.area().offset();
    assert!(after[1] > before[1] + 30.0, "{before:?} {after:?}");
    assert!(after[0] > before[0] + 30.0, "{before:?} {after:?}");
    assert_eq!(changes(&mut rt), []);
    assert_eq!(opened(&mut rt), [""; 0]);
}

#[test]
fn narrow_days_scroll_sideways_with_their_headings() {
    let mut rt = open_with(&[("retro", slot(4, 600, 660))], |s| s.width = 364.0);
    assert!(close(rect(&rt, "week-hours")[2], 480.0));
    rt.wheel_xy(200.0, 300.0, -60.0, 0.0);
    settle(&mut rt);
    assert!(rt.state.model.area().offset()[0] > 0.0);
    let hours = rect(&rt, "week-hours");
    assert!(close(rect(&rt, "week-day-1")[0] - hours[0], 96.0));
    assert!(close(rect(&rt, "week-all-day")[0], hours[0]));
    focus(&mut rt);
    keys(&mut rt, "end");
    let offset = rt.state.model.area().offset()[0];
    assert!(close(offset, 180.0), "{offset}");
    let hours = rect(&rt, "week-hours");
    assert!(close(rect(&rt, "week-day-1")[0] - hours[0], 96.0));
}

#[test]
fn days_run_from_right_to_left() {
    let mut rt = open_with(
        &[("review", slot(0, 600, 660)), ("retro", slot(1, 600, 660))],
        |s| s.dir = Direction::Rtl,
    );
    let hours = rect(&rt, "week-hours");
    let review = piece(&rt, "review", 0);
    assert!(close(hours[0] + hours[2], review[0] + review[2]));
    assert!(close(rect(&rt, "week-day-0")[0], review[0]));
    assert!(close(rect(&rt, "week-now")[0] - hours[0], 200.0));
    focus(&mut rt);
    keys(&mut rt, "left");
    assert_eq!(active(&rt).as_deref(), Some("retro"));
    keys(&mut rt, "space left enter");
    assert_eq!(slot_of(&rt, "retro"), Some(slot(2, 600, 660)));
    // The third column from the left is the third day from the right.
    let (from, to) = (at(&rt, 2.0, 630.0), at(&rt, 1.0, 630.0));
    swipe(&mut rt, from, to);
    assert_eq!(slot_of(&rt, "retro"), Some(slot(3, 600, 660)));
}

/// The point on a whole day.
fn whole(rt: &Runtime<App>, day: f32) -> (f32, f32) {
    let [x, y, ..] = rect(rt, "week-all-day");
    (x + day * 100.0 + 50.0, y + 10.0)
}

fn on_whole_days(rt: &Runtime<App>, key: &str) -> bool {
    let [_, y, _, h] = rect(rt, "week-all-day");
    let [_, top, _, height] = piece(rt, key, 0);
    top >= y - 0.5 && top + height <= y + h + 0.5
}

#[test]
fn a_drag_moves_an_event_between_whole_days_and_hours() {
    let mut rt = open(&[("review", slot(0, 600, 720))]);
    let (hours, days) = (at(&rt, 0.0, 660.0), whole(&rt, 2.0));
    down(&mut rt, hours);
    drag(&mut rt, days);
    assert!(on_whole_days(&rt, "review"), "it shows where it will land");
    up(&mut rt, days);
    assert_eq!(slot_of(&rt, "review"), Some(Slot::days(2, 2)));
    assert_eq!(active(&rt).as_deref(), Some("review"));
    assert_eq!(focused(&rt), "week");

    changes(&mut rt);
    let hours = at(&rt, 1.0, 660.0);
    down(&mut rt, days);
    drag(&mut rt, hours);
    keys(&mut rt, "escape");
    up(&mut rt, hours);
    assert_eq!(changes(&mut rt), []);
    set(&mut rt, |s| s.refusal = Some("Ada is busy then."));
    down(&mut rt, days);
    drag(&mut rt, hours);
    assert!(!on_whole_days(&rt, "review"));
    up(&mut rt, hours);
    assert_eq!(changes(&mut rt).len(), 1);
    assert!(on_whole_days(&rt, "review"), "a refusal puts it back");

    set(&mut rt, |s| s.refusal = None);
    down(&mut rt, days);
    drag(&mut rt, hours);
    up(&mut rt, hours);
    let after = slot_of(&rt, "review");
    assert!(after.is_some_and(|s| !s.all_day && (s.start.day, s.end.day) == (1, 1)));
    assert_eq!(opened(&mut rt), [""; 0]);
}

#[test]
fn the_keyboard_moves_an_event_between_whole_days_and_hours() {
    let mut rt = open(&[("fair", Slot::days(0, 1))]);
    focus(&mut rt);
    keys(&mut rt, "space down right enter");
    let fair = slot_of(&rt, "fair");
    assert!(
        fair.is_some_and(|s| !s.all_day && s.start == Moment::new(1, 540)),
        "{fair:?}"
    );
    assert_eq!(active(&rt).as_deref(), Some("fair"));
    keys(&mut rt, "space down escape");
    assert_eq!(slot_of(&rt, "fair"), fair);
    set(&mut rt, |s| s.events[0].1 = slot(1, 0, 60));
    keys(&mut rt, "space up enter");
    assert_eq!(slot_of(&rt, "fair"), Some(Slot::days(1, 1)));
}

#[test]
fn a_title_stays_in_view_and_a_lock_follows_it() {
    let night = Slot::new(Moment::new(1, 1380), Moment::new(2, 900));
    let events = [("deploy", night), ("fair", Slot::days(0, 2))];
    let mut rt = open_with(&events, |s| s.width = 364.0);
    let [_, y, _, h] = rect(&rt, "week-all-day");
    let top = rect(&rt, "week-title-deploy-1")[1];
    assert!(top >= y + h && top < y + h + 20.0, "{top} {y} {h}");
    assert!(rt.presented("week-lock-deploy-1").is_none());
    set(&mut rt, |s| s.events[0].2 = true);
    assert!(rt.presented("week-lock-deploy-1").is_some());

    rt.wheel_xy(200.0, 300.0, -120.0, 0.0);
    settle(&mut rt);
    let hidden = rt.state.model.area().offset()[0];
    assert!(hidden > 100.0, "{hidden}");
    let title = rect(&rt, "week-title-fair-0")[0] - rect(&rt, "week-all-day")[0];
    assert!(title >= hidden, "{title} {hidden}");
}

#[test]
fn a_sideways_swipe_glides_on() {
    let mut rt = open_with(&[("review", slot(0, 600, 660))], |s| s.width = 300.0);
    let (x, y) = at(&rt, 1.0, 630.0);
    rt.touch(1, TouchPhase::Started, x, y, 1.0);
    for step in 1_u8..=4 {
        let time = 1.0 + f64::from(step) * 0.016;
        let to = x - f32::from(step) * 12.0;
        rt.touch(1, TouchPhase::Moved, to, y, time);
        rt.frame(0.016);
    }
    rt.touch(1, TouchPhase::Ended, x - 48.0, y, 1.07);
    let lifted = rt.state.model.area().offset()[0];
    for _ in 0..30 {
        rt.frame(0.016);
    }
    let after = rt.state.model.area().offset()[0];
    assert!(after > lifted + 20.0, "{lifted} {after}");
}
