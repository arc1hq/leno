#![cfg(test)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    Bounds, Context, Entity, Focusable, KeyDownEvent, Keystroke, LongPressEvent, Modifiers,
    MouseButton, Pixels, Point, Render, TestAppContext, TouchPhase, VisualTestContext, Window, div,
    point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Board,
    board::{Card, Change, Model},
    theme,
};

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Save,
    Refuse,
    Ignore,
}

struct Work {
    model: Model,
    columns: Vec<(&'static str, Vec<String>)>,
    fixed: Vec<&'static str>,
    answer: Answer,
    /// The most cards that "done" takes.
    limit: usize,
    rtl: bool,
    disabled: bool,
    motion: f32,
    size: (f32, f32),
    opened: Rc<RefCell<Vec<String>>>,
    moves: Rc<RefCell<Vec<Change>>>,
    /// Presses on the button inside a card.
    inner: Rc<Cell<usize>>,
}

impl Render for Work {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut board = Board::new(theme(false).with_motion_scale(self.motion), "work", "Work")
            .rtl(self.rtl)
            .disabled(self.disabled);
        for (column, cards) in &self.columns {
            let cards = cards.iter().map(|card| {
                let fixed = self.fixed.contains(&card.as_str());
                Card::new(card.clone(), format!("Card {card}")).disabled(fixed)
            });
            board = board.column(
                *column,
                format!("Column {column}"),
                cards.collect::<Vec<_>>(),
            );
        }
        let done = self.columns.last().map_or(0, |(_, cards)| cards.len());
        let inner = self.inner.clone();
        let (limit, opened, view) = (self.limit, self.opened.clone(), cx.entity());
        let board = board
            .accepts(move |_, column| column != "done" || done < limit)
            .on_open(move |card, _, _| opened.borrow_mut().push(card.to_owned()))
            .on_move(move |change, window, cx| {
                view.update(cx, |work, cx| {
                    work.moves.borrow_mut().push(change.clone());
                    match work.answer {
                        Answer::Save => work.save(change),
                        Answer::Refuse => work.model.clone().refuse(window, cx),
                        Answer::Ignore => {}
                    }
                });
            })
            .build(
                &self.model.clone(),
                move |card, _, _| {
                    let (name, pressed) = (format!("inner-{card}"), inner.clone());
                    let button = div().id("inner").size(px(16.)).focusable();
                    let button = button
                        .debug_selector(move || name)
                        .on_click(move |_, _, _| pressed.set(pressed.get() + 1));
                    div().h(px(16.)).flex().child(button).child(card.to_owned())
                },
                window,
                cx,
            );
        let (width, height) = self.size;
        div()
            .size_full()
            .child(div().w(px(width)).h(px(height)).child(board))
    }
}

impl Work {
    fn save(&mut self, change: &Change) {
        for (column, cards) in &mut self.columns {
            let next = change.value.iter().find(|(key, _)| key == column);
            *cards = next.map_or_else(Vec::new, |(_, keys)| {
                keys.iter().map(ToString::to_string).collect()
            });
        }
    }
}

type View = Entity<Work>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Work {
        model: Model::new(cx),
        columns: vec![
            ("todo", ["a", "b", "c"].map(Into::into).into()),
            ("doing", ["d", "e"].map(Into::into).into()),
            ("done", Vec::new()),
        ],
        fixed: Vec::new(),
        answer: Answer::Save,
        limit: 9,
        rtl: false,
        disabled: false,
        motion: 0.,
        size: (800., 400.),
        opened: Rc::default(),
        moves: Rc::default(),
        inner: Rc::default(),
    });
    cx.simulate_resize(size(px(900.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Work)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn model(view: &View, cx: &VisualTestContext) -> Model {
    view.read_with(cx, |v, _| v.model.clone())
}

fn current(view: &View, cx: &VisualTestContext) -> Option<String> {
    model(view, cx).current().map(|key| key.to_string())
}

/// The saved cards, such as "abc de -".
fn saved(view: &View, cx: &VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        let lists = v.columns.iter().map(|(_, cards)| match cards.concat() {
            cards if cards.is_empty() => "-".into(),
            cards => cards,
        });
        lists.collect::<Vec<_>>().join(" ")
    })
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(String::leak(name.to_owned()))
}

fn card(cx: &mut VisualTestContext, key: &str) -> Bounds<Pixels> {
    bounds(cx, &format!("work-card-{key}")).unwrap()
}

fn column(cx: &mut VisualTestContext, key: &str) -> Bounds<Pixels> {
    bounds(cx, &format!("work-column-{key}")).unwrap()
}

fn down(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    down(cx, at, modifiers);
    up(cx, at, modifiers);
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("f13");
    let model = model(view, cx);
    cx.update(|window, cx| model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn pass(cx: &mut VisualTestContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    platform: false,
    function: false,
};

#[gpui::test]
fn columns_hold_their_cards_and_an_empty_one_says_so(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (todo, doing) = (column(cx, "todo"), column(cx, "doing"));
    assert_eq!(todo.size.width, px(256.));
    assert_eq!(doing.left() - todo.right(), px(8.));
    assert_eq!(todo.size.height, doing.size.height, "columns are as tall");
    let (a, b) = (card(cx, "a"), card(cx, "b"));
    assert_eq!((a.left(), a.top()), (todo.left() + px(4.), px(32.)));
    assert_eq!((a.size.width, a.size.height), (px(248.), px(40.)));
    assert_eq!(b.top() - a.bottom(), px(4.));
    assert!(bounds(cx, "work").unwrap().size.height < px(400.));
    set(&view, cx, |v| v.rtl = true);
    assert!(column(cx, "todo").left() > column(cx, "doing").left());
}

#[gpui::test]
fn a_dragged_card_leaves_a_gap_where_it_will_land(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (a, e) = (card(cx, "a"), card(cx, "e"));
    let grip = a.origin + point(px(10.), px(10.));
    down(cx, grip, Modifiers::default());
    drag(cx, grip + point(px(2.), px(0.)));
    assert!(bounds(cx, "preview").is_none(), "a shaky click is no drag");
    let to = e.origin + point(px(30.), px(5.));
    drag(cx, to);
    let preview = bounds(cx, "preview").unwrap();
    assert_eq!(preview.origin, to - point(px(10.), px(10.)));
    assert_eq!(preview.size, a.size);
    assert_eq!(card(cx, "a").origin, e.origin, "the gap is above the card");
    assert_eq!(card(cx, "b").top(), a.top(), "the others close up");
    assert_eq!(saved(&view, cx), "abc de -");
    up(cx, to, Modifiers::default());
    assert!(bounds(cx, "preview").is_none());
    assert_eq!(saved(&view, cx), "bc dae -");
    assert_eq!(current(&view, cx).as_deref(), Some("a"));
    view.read_with(cx, |v, _| {
        assert!(v.opened.borrow().is_empty(), "a drag opens nothing");
        let moves = v.moves.borrow();
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].place.from, "todo");
        assert_eq!(
            (moves[0].place.to.as_ref(), moves[0].place.index),
            ("doing", 1)
        );
    });
}

#[gpui::test]
fn an_empty_column_takes_a_drop_and_escape_puts_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (from, to) = (card(cx, "b").center(), column(cx, "done").center());
    down(cx, from, Modifiers::default());
    drag(cx, to);
    assert!(card(cx, "b").left() > column(cx, "done").left());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(card(cx, "b").center(), from);
    drag(cx, to + point(px(4.), px(4.)));
    up(cx, to, Modifiers::default());
    assert_eq!(saved(&view, cx), "abc de -");
    down(cx, from, Modifiers::default());
    drag(cx, to);
    up(cx, to, Modifiers::default());
    assert_eq!(saved(&view, cx), "ac de b");
}

#[gpui::test]
fn the_keyboard_moves_a_card_and_stays_on_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    assert_eq!(current(&view, cx).as_deref(), Some("a"));
    cx.simulate_keystrokes("down right");
    assert_eq!(current(&view, cx).as_deref(), Some("e"));
    cx.simulate_keystrokes("enter");
    view.read_with(cx, |v, _| assert_eq!(*v.opened.borrow(), ["e"]));
    cx.simulate_keystrokes("space up left");
    assert!(card(cx, "e").left() < column(cx, "todo").right());
    cx.simulate_keystrokes("escape");
    assert_eq!(card(cx, "e").left(), card(cx, "d").left());
    cx.simulate_keystrokes("space right space");
    cx.run_until_parked();
    assert_eq!(saved(&view, cx), "abc d e");
    assert_eq!(current(&view, cx).as_deref(), Some("e"));
    cx.simulate_keystrokes("left");
    assert_eq!(current(&view, cx).as_deref(), Some("d"));
    set(&view, cx, |v| v.rtl = true);
    cx.simulate_keystrokes("left");
    assert_eq!(current(&view, cx).as_deref(), Some("e"));
}

#[gpui::test]
fn a_held_key_picks_a_card_up_once_and_leaving_puts_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    cx.simulate_keystrokes("space");
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("space").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.simulate_keystrokes("down");
    assert!(
        card(cx, "a").top() > card(cx, "b").top(),
        "it is still held"
    );
    cx.update(Window::blur);
    cx.run_until_parked();
    assert!(card(cx, "a").top() < card(cx, "b").top());
    assert_eq!(saved(&view, cx), "abc de -");
}

#[gpui::test]
fn a_click_opens_and_selected_cards_move_together(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (a, c) = (card(cx, "a").center(), card(cx, "c").center());
    click(cx, a, Modifiers::default());
    view.read_with(cx, |v, _| assert_eq!(*v.opened.borrow(), ["a"]));
    click(cx, a, SHIFT);
    click(cx, c, SHIFT);
    assert_eq!(model(&view, cx).selected(), ["a", "c"]);
    let to = column(cx, "done").center();
    down(cx, c, Modifiers::default());
    drag(cx, to);
    assert!(
        bounds(cx, "badge-label").is_some(),
        "the preview counts them"
    );
    up(cx, to, Modifiers::default());
    assert_eq!(saved(&view, cx), "b de ac");
    cx.simulate_keystrokes("escape");
    assert_eq!(model(&view, cx).selected(), [""; 0]);
    cx.simulate_keystrokes("shift-space up shift-space space left space");
    cx.run_until_parked();
    assert_eq!(saved(&view, cx), "b acde -");
}

#[gpui::test]
fn a_button_inside_a_card_keeps_its_presses(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let inner = bounds(cx, "inner-a").unwrap().center();
    click(cx, inner, Modifiers::default());
    view.read_with(cx, |v, _| {
        assert_eq!(v.inner.get(), 1);
        assert_eq!(*v.opened.borrow(), [""; 0]);
    });
    let to = column(cx, "done").center();
    down(cx, inner, Modifiers::default());
    drag(cx, to);
    assert!(bounds(cx, "preview").is_none(), "nor does it drag the card");
    up(cx, to, Modifiers::default());
    assert_eq!(saved(&view, cx), "abc de -");
    // The next press on the card is its own again.
    let a = card(cx, "a").center();
    click(cx, a, Modifiers::default());
    view.read_with(cx, |v, _| assert_eq!(*v.opened.borrow(), ["a"]));
}

#[gpui::test]
fn a_selected_card_that_is_disabled_during_a_drag_stays(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.read_with(cx, |v, _| v.model.select(["a", "c"]));
    let (from, to) = (card(cx, "c").center(), column(cx, "done").center());
    down(cx, from, Modifiers::default());
    drag(cx, to);
    set(&view, cx, |v| v.fixed = vec!["a"]);
    up(cx, to, Modifiers::default());
    assert_eq!(saved(&view, cx), "ab de c");
}

#[gpui::test]
fn a_full_column_refuses_a_card_but_keeps_its_own(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.limit = 1;
        v.columns[2].1 = vec!["f".into()];
    });
    let (a, f) = (card(cx, "a").center(), card(cx, "f").center());
    down(cx, a, Modifiers::default());
    drag(cx, f);
    up(cx, f, Modifiers::default());
    assert_eq!(saved(&view, cx), "abc de f");
    focus(&view, cx);
    cx.simulate_keystrokes("right space right space");
    assert_eq!(saved(&view, cx), "abc de f", "the keyboard stays too");
    down(cx, f, Modifiers::default());
    drag(cx, a);
    drag(cx, f);
    up(cx, f, Modifiers::default());
    assert_eq!(saved(&view, cx), "abc de f");
}

#[gpui::test]
fn the_host_may_refuse_a_move_or_answer_late(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.answer = Answer::Refuse);
    focus(&view, cx);
    let home = card(cx, "a");
    cx.simulate_keystrokes("space right space");
    cx.run_until_parked();
    assert_eq!(card(cx, "a"), home);
    set(&view, cx, |v| v.answer = Answer::Ignore);
    cx.simulate_keystrokes("space right space");
    cx.run_until_parked();
    assert_ne!(card(cx, "a"), home, "it waits where it was dropped");
    pass(cx, 900);
    assert_ne!(card(cx, "a"), home);
    pass(cx, 200);
    assert_eq!(card(cx, "a"), home);
    cx.simulate_keystrokes("space right space");
    pass(cx, 500);
    set(&view, cx, |v| {
        let change = v.moves.borrow().last().cloned();
        v.save(&change.unwrap());
    });
    pass(cx, 2000);
    assert_eq!(saved(&view, cx), "bc ade -");
    assert_ne!(card(cx, "a"), home);
}

#[gpui::test]
fn disabled_and_removed_cards_give_the_focus_to_a_neighbor(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.fixed = vec!["b"]);
    let (b, done) = (card(cx, "b").center(), column(cx, "done").center());
    click(cx, b, Modifiers::default());
    down(cx, b, Modifiers::default());
    drag(cx, done);
    up(cx, b, Modifiers::default());
    assert_eq!(saved(&view, cx), "abc de -");
    view.read_with(cx, |v, _| assert!(v.opened.borrow().is_empty()));
    focus(&view, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(current(&view, cx).as_deref(), Some("c"), "b is skipped");
    cx.simulate_keystrokes("space right");
    set(&view, cx, |v| v.columns[0].1 = vec!["a".into(), "b".into()]);
    cx.simulate_keystrokes("space");
    view.read_with(cx, |v, _| assert!(v.moves.borrow().is_empty()));
    assert!(current(&view, cx).is_some());

    let d = card(cx, "d").center();
    down(cx, d, Modifiers::default());
    drag(cx, d + point(px(0.), px(50.)));
    assert!(bounds(cx, "preview").is_some());
    set(&view, cx, |v| v.columns[1].1 = vec!["e".into()]);
    assert!(bounds(cx, "preview").is_none());
    up(cx, d, Modifiers::default());
    assert_eq!(saved(&view, cx), "ab e -");

    set(&view, cx, |v| v.disabled = true);
    let a = card(cx, "a").center();
    down(cx, a, Modifiers::default());
    drag(cx, d);
    up(cx, d, Modifiers::default());
    assert_eq!(saved(&view, cx), "ab e -");
}

#[gpui::test]
fn a_long_column_scrolls_while_a_card_is_held_near_its_end(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.size = (560., 200.);
        v.columns[0].1 = (0..30).map(|n| format!("n{n}")).collect();
    });
    let todo = column(cx, "todo");
    assert_eq!(todo.size.height, px(200.));
    assert_eq!(column(cx, "doing").size.height, px(200.));
    let d = card(cx, "d").center();
    down(cx, d, Modifiers::default());
    let end = point(todo.center().x, todo.bottom() - px(2.));
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    for _ in 0..200 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    up(cx, end, Modifiers::default());
    view.read_with(cx, |v, _| {
        let at = v.columns[0].1.iter().position(|card| card == "d");
        assert!(at.is_some_and(|at| at >= 29), "{at:?}");
    });
    focus(&view, cx);
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert!(card(cx, "n0").top() >= todo.top() + px(32.), "keys scroll");
}

#[gpui::test]
fn a_narrow_board_scrolls_sideways(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.size = (300., 300.));
    let a = card(cx, "a").center();
    assert!(column(cx, "done").left() > px(300.));
    focus(&view, cx);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert!(card(cx, "d").right() <= px(300.));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    down(cx, a, Modifiers::default());
    let edge = point(px(298.), a.y);
    cx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::default());
    for _ in 0..80 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    up(cx, edge, Modifiers::default());
    assert_eq!(saved(&view, cx), "bc de a");
}

#[gpui::test]
fn a_finger_rests_on_a_card_to_pick_it_up(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let (from, to) = (card(cx, "a").center(), column(cx, "done").center());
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
    assert_eq!(saved(&view, cx), "bc de a");
}

#[gpui::test]
fn cards_slide_apart_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    focus(&view, cx);
    let (a, b) = (card(cx, "a").top(), card(cx, "b").top());
    cx.simulate_keystrokes("space down");
    assert!(card(cx, "b").top() > a, "b is on its way up");
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!((card(cx, "b").top(), card(cx, "a").top()), (a, b));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_keystrokes("up");
    assert_eq!((card(cx, "a").top(), card(cx, "b").top()), (a, b));
}

fn tree(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| window.debug_a11y_tree_json().unwrap_or_default())
}

#[gpui::test]
fn the_board_says_what_it_is_and_what_happened(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.fixed = vec!["c"]);
    focus(&view, cx);
    cx.simulate_accessibility_activation();
    set(&view, cx, |_| {});
    let parts = tree(cx);
    for part in [
        "\"board\"",
        "\"Work\"",
        "\"List\"",
        "\"Column todo\"",
        "\"ListItem\"",
        "\"Card b\"",
        "\"size_of_set\": 3",
        "\"Disabled\"",
    ] {
        assert!(parts.contains(part), "{part} is missing");
    }
    assert!(!parts.contains("\"selected\": true"));
    cx.simulate_keystrokes("shift-space");
    set(&view, cx, |_| {});
    assert!(tree(cx).contains("\"selected\": true"));
    cx.simulate_keystrokes("escape");
    for (key, words) in [
        ("space", "Card a"),
        ("right", "Column doing"),
        ("space", "Column doing"),
    ] {
        cx.simulate_keystrokes(key);
        set(&view, cx, |_| {});
        let parts = tree(cx);
        let said = parts.lines().filter(|line| line.contains("\"value\""));
        let said = said.collect::<String>();
        assert!(said.contains(words), "{key}: {said} in {parts}");
    }
}

#[gpui::test]
fn a_narrow_board_from_right_to_left_starts_at_its_first_column(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.rtl = true;
        v.size.0 = 400.;
    });
    let (todo, done) = (column(cx, "todo"), column(cx, "done"));
    assert_eq!(todo.right(), px(400.));
    assert!(done.left() < px(0.));
    view.update(cx, |v, cx| {
        let area = v.model.area();
        area.set_offset(leno_gpui::scroll_area::Orientation::Horizontal, 0.);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        column(cx, "done").left(),
        px(0.),
        "the last column can be reached"
    );
}

#[gpui::test]
fn a_wide_board_from_right_to_left_packs_its_columns_at_the_right(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.rtl = true);
    let (todo, doing) = (column(cx, "todo"), column(cx, "doing"));
    assert_eq!(todo.right(), px(800.));
    assert_eq!(todo.left() - doing.right(), px(8.));
}
