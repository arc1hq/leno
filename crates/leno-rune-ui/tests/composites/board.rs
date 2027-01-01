use crate::support::{center, chord, close, held, node, point, press, rect, space};
use leno_rune::transfer::{card_key, column_key, list_key};
use leno_rune_ui::board::{Card, Change, Model};
use leno_rune_ui::{Board, Theme, theme};
use rune::{
    Cx, Direction, El, Env, Key, Mods, PhysicalInput, PhysicalKeyCode, Runtime, TouchPhase, col,
    el, rune_a11y::Role,
};

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Save,
    Refuse,
    Ignore,
}

struct App {
    style: Theme,
    dir: Direction,
    model: Model,
    columns: Vec<(&'static str, Vec<String>)>,
    fixed: Vec<&'static str>,
    answer: Answer,
    /// The most cards that "done" takes.
    limit: usize,
    disabled: bool,
    size: (f32, f32),
    opened: Vec<String>,
    moves: Vec<Change>,
    /// Presses on the button inside a card.
    inner: usize,
}

impl App {
    fn save(&mut self, change: &Change) {
        for (column, cards) in &mut self.columns {
            let next = change.value.iter().find(|(key, _)| key == column);
            *cards = next.map_or_else(Vec::new, |(_, keys)| keys.clone());
        }
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let mut board = Board::new(s.style, "b", "Work").disabled(s.disabled);
    for (column, cards) in &s.columns {
        let cards = cards.iter().map(|card| {
            let fixed = s.fixed.contains(&card.as_str());
            Card::new(card.clone(), format!("Card {card}")).disabled(fixed)
        });
        board = board.column(*column, format!("Column {column}"), cards);
    }
    let done = s.columns.last().map_or(0, |(_, cards)| cards.len());
    let limit = s.limit;
    let board = board
        .accepts(move |_, column| column != "done" || done < limit)
        .on_open(|s: &mut App, card, _| s.opened.push(card.to_owned()))
        .on_move(|s: &mut App, change, _| {
            s.moves.push(change.clone());
            match s.answer {
                Answer::Save => s.save(change),
                Answer::Refuse => s.model.refuse(),
                Answer::Ignore => {}
            }
        })
        .build(&s.model, |card| {
            let inner = el().key(format!("inner-{card}")).size(16.0, 16.0);
            inner.on_press(|s: &mut App| s.inner += 1)
        });
    let (width, height) = s.size;
    col()
        .dir(s.dir)
        .child(col().w(width).h(height).child(board))
        .child(el().key("after").size(20.0, 20.0).focusable(true))
}

fn open(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        dir: Direction::Ltr,
        model: Model::new(),
        columns: vec![
            ("todo", ["a", "b", "c"].map(Into::into).into()),
            ("doing", ["d", "e"].map(Into::into).into()),
            ("done", Vec::new()),
        ],
        fixed: Vec::new(),
        answer: Answer::Save,
        limit: 9,
        disabled: false,
        size: (800.0, 400.0),
        opened: Vec::new(),
        moves: Vec::new(),
        inner: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (900.0, 600.0), Env::default());
    rt.poll = Some(|s, _, tx| s.model.poll(tx));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..3 {
        rt.frame(0.0);
    }
}

fn set(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    settle(rt);
}

fn card(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    rect(rt, &card_key("b", key))
}

fn column(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    rect(rt, &column_key("b", key))
}

fn middle([x, y, w, h]: [f32; 4]) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

fn lifted(rt: &Runtime<App>) -> bool {
    rt.presented("b-preview").is_some()
}

fn says(rt: &Runtime<App>, words: &str) -> bool {
    let elements = rt.elements();
    elements.iter().any(|e| e.text.as_deref() == Some(words))
}

fn current(rt: &Runtime<App>) -> String {
    rt.state.model.current().unwrap_or_default()
}

/// The saved cards, such as "abc de -".
fn saved(rt: &Runtime<App>) -> String {
    let lists = rt.state.columns.iter().map(|(_, cards)| {
        if cards.is_empty() {
            "-".into()
        } else {
            cards.concat()
        }
    });
    lists.collect::<Vec<_>>().join(" ")
}

fn down(rt: &mut Runtime<App>, at: (f32, f32)) {
    point(rt, at);
    rt.pointer_down(at.0, at.1);
    rt.frame(0.0);
}

fn drag(rt: &mut Runtime<App>, at: (f32, f32)) {
    point(rt, at);
    settle(rt);
}

fn up(rt: &mut Runtime<App>, at: (f32, f32)) {
    rt.pointer_up(at.0, at.1);
    settle(rt);
}

fn carry(rt: &mut Runtime<App>, from: (f32, f32), to: (f32, f32)) {
    down(rt, from);
    drag(rt, to);
    up(rt, to);
}

fn click(rt: &mut Runtime<App>, at: (f32, f32), mods: Mods) {
    rt.pointer_move(at.0, at.1);
    rt.physical_input(PhysicalInput::Modifiers(mods));
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.physical_input(PhysicalInput::Modifiers(Mods::default()));
    settle(rt);
}

fn focus(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("b", true));
    settle(rt);
}

fn keys(rt: &mut Runtime<App>, keys: &[Key]) {
    for key in keys {
        press(rt, key.clone());
    }
    settle(rt);
}

#[test]
fn columns_hold_their_cards_and_an_empty_one_says_so() {
    let mut rt = open(|_| {});
    let (todo, doing) = (column(&rt, "todo"), column(&rt, "doing"));
    assert!(close(todo[2], 256.0));
    assert!(close(doing[0] - todo[0], 264.0));
    assert!(close(todo[3], doing[3]), "columns are as tall");
    let (a, b) = (card(&rt, "a"), card(&rt, "b"));
    assert!(close(a[0], todo[0] + 4.0) && close(a[1], 32.0), "{a:?}");
    assert!(close(a[2], 248.0) && close(a[3], 40.0), "{a:?}");
    assert!(close(b[1] - a[1], 44.0));
    assert!(rect(&rt, "b")[3] < 300.0);
    assert!(says(&rt, "No cards"));
    set(&mut rt, |s| s.dir = Direction::Rtl);
    assert!(column(&rt, "todo")[0] > column(&rt, "doing")[0]);
}

#[test]
fn a_dragged_card_leaves_a_gap_where_it_will_land() {
    let mut rt = open(|_| {});
    let (a, e) = (card(&rt, "a"), card(&rt, "e"));
    let grip = (a[0] + 10.0, a[1] + 10.0);
    down(&mut rt, grip);
    drag(&mut rt, (grip.0 + 2.0, grip.1));
    assert!(!lifted(&rt), "a shaky click is no drag");
    let to = (e[0] + 30.0, e[1] + 5.0);
    drag(&mut rt, to);
    let preview = rect(&rt, "b-preview");
    let want = [to.0 - 10.0, to.1 - 10.0, a[2], a[3]];
    assert!(
        preview.iter().zip(want).all(|(a, b)| close(*a, b)),
        "{preview:?}"
    );
    assert_eq!(card(&rt, "a")[..2], e[..2], "the gap is above the card");
    assert!(close(card(&rt, "b")[1], a[1]), "the others close up");
    assert_eq!(saved(&rt), "abc de -");
    up(&mut rt, to);
    assert!(!lifted(&rt));
    assert_eq!(saved(&rt), "bc dae -");
    assert_eq!(current(&rt), "a");
    assert_eq!(rt.state.opened, [""; 0], "a drag opens nothing");
    let [change] = &rt.state.moves[..] else {
        panic!("one move");
    };
    let place = &change.place;
    assert_eq!(
        (place.from.as_str(), place.to.as_str(), place.index),
        ("todo", "doing", 1)
    );
}

#[test]
fn an_empty_column_takes_a_drop_and_escape_puts_it_back() {
    let mut rt = open(|_| {});
    let (from, to) = (middle(card(&rt, "b")), middle(column(&rt, "done")));
    down(&mut rt, from);
    drag(&mut rt, to);
    assert!(card(&rt, "b")[0] > column(&rt, "done")[0]);
    keys(&mut rt, &[Key::Escape]);
    assert_eq!(middle(card(&rt, "b")), from);
    drag(&mut rt, (to.0 + 4.0, to.1 + 4.0));
    up(&mut rt, to);
    assert_eq!(saved(&rt), "abc de -");
    carry(&mut rt, from, to);
    assert_eq!(saved(&rt), "ac de b");
}

#[test]
fn the_keyboard_moves_a_card_and_stays_on_it() {
    let mut rt = open(|_| {});
    focus(&mut rt);
    assert_eq!(current(&rt), "a");
    keys(&mut rt, &[Key::Down, Key::Right]);
    assert_eq!(current(&rt), "e");
    keys(&mut rt, &[Key::Enter]);
    assert_eq!(rt.state.opened, ["e"]);
    keys(&mut rt, &[space(), Key::Up, Key::Left]);
    assert!(card(&rt, "e")[0] < column(&rt, "doing")[0]);
    keys(&mut rt, &[Key::Escape]);
    assert!(close(card(&rt, "e")[0], card(&rt, "d")[0]));
    keys(&mut rt, &[space(), Key::Right, space()]);
    assert_eq!(saved(&rt), "abc d e");
    assert_eq!(current(&rt), "e");
    keys(&mut rt, &[Key::Left]);
    assert_eq!(current(&rt), "d");
    set(&mut rt, |s| s.dir = Direction::Rtl);
    keys(&mut rt, &[Key::Left]);
    assert_eq!(current(&rt), "e");
}

#[test]
fn a_held_key_picks_a_card_up_once_and_leaving_puts_it_back() {
    let mut rt = open(|_| {});
    focus(&mut rt);
    keys(&mut rt, &[space()]);
    held(&mut rt, PhysicalKeyCode::Space, space());
    keys(&mut rt, &[Key::Down]);
    assert!(card(&rt, "a")[1] > card(&rt, "b")[1], "it is still held");
    keys(&mut rt, &[Key::Tab]);
    assert!(card(&rt, "a")[1] < card(&rt, "b")[1]);
    assert_eq!(saved(&rt), "abc de -");
}

#[test]
fn a_click_opens_and_selected_cards_move_together() {
    let mut rt = open(|_| {});
    let (a, c) = (middle(card(&rt, "a")), middle(card(&rt, "c")));
    click(&mut rt, a, Mods::default());
    assert_eq!(rt.state.opened, ["a"]);
    click(&mut rt, a, Mods::SHIFT);
    click(&mut rt, c, Mods::SHIFT);
    assert_eq!(rt.state.model.selected(), ["a", "c"]);
    let to = middle(column(&rt, "done"));
    down(&mut rt, c);
    drag(&mut rt, to);
    assert!(says(&rt, "2"), "the preview counts them");
    up(&mut rt, to);
    assert_eq!(saved(&rt), "b de ac");
    keys(&mut rt, &[Key::Escape]);
    assert_eq!(rt.state.model.selected(), [""; 0]);
    chord(&mut rt, space(), Mods::SHIFT);
    keys(&mut rt, &[Key::Up]);
    chord(&mut rt, space(), Mods::SHIFT);
    keys(&mut rt, &[space(), Key::Left, space()]);
    assert_eq!(saved(&rt), "b acde -");
}

#[test]
fn a_button_inside_a_card_keeps_its_presses() {
    let mut rt = open(|_| {});
    let inner = center(&rt, "inner-a");
    click(&mut rt, inner, Mods::default());
    assert_eq!(rt.state.inner, 1);
    assert_eq!(rt.state.opened, [""; 0]);
}

#[test]
fn a_full_column_refuses_a_card_but_keeps_its_own() {
    let mut rt = open(|s| {
        s.limit = 1;
        s.columns[2].1 = vec!["f".into()];
    });
    let (a, f) = (middle(card(&rt, "a")), middle(card(&rt, "f")));
    carry(&mut rt, a, f);
    assert_eq!(saved(&rt), "abc de f");
    focus(&mut rt);
    keys(&mut rt, &[Key::Right, space(), Key::Right, space()]);
    assert_eq!(saved(&rt), "abc de f", "the keyboard stays too");
    down(&mut rt, f);
    drag(&mut rt, a);
    drag(&mut rt, f);
    up(&mut rt, f);
    assert_eq!(saved(&rt), "abc de f");
}

#[test]
fn the_host_may_refuse_a_move_or_answer_late() {
    let mut rt = open(|s| s.answer = Answer::Refuse);
    focus(&mut rt);
    let home = card(&rt, "a");
    let go = [space(), Key::Right, space()];
    rt.take_announcements();
    keys(&mut rt, &go);
    assert_eq!(card(&rt, "a"), home);
    let said = rt.take_announcements();
    assert!(
        said.last().is_some_and(|(words, _)| words.contains("back")),
        "{said:?}"
    );
    set(&mut rt, |s| s.answer = Answer::Ignore);
    keys(&mut rt, &go);
    assert_ne!(card(&rt, "a"), home, "it waits where it was dropped");
    rt.frame(0.9);
    settle(&mut rt);
    assert_ne!(card(&rt, "a"), home);
    rt.frame(0.2);
    settle(&mut rt);
    assert_eq!(card(&rt, "a"), home);
    keys(&mut rt, &go);
    rt.frame(0.5);
    set(&mut rt, |s| {
        let change = s.moves.last().cloned();
        s.save(&change.unwrap());
    });
    rt.frame(2.0);
    settle(&mut rt);
    assert_eq!(saved(&rt), "bc ade -");
    assert_ne!(card(&rt, "a"), home);
}

#[test]
fn disabled_and_removed_cards_give_the_focus_to_a_neighbor() {
    let mut rt = open(|s| s.fixed = vec!["b"]);
    let (b, done) = (middle(card(&rt, "b")), middle(column(&rt, "done")));
    click(&mut rt, b, Mods::default());
    carry(&mut rt, b, done);
    assert_eq!(saved(&rt), "abc de -");
    assert_eq!(rt.state.opened, [""; 0]);
    focus(&mut rt);
    keys(&mut rt, &[Key::Home, Key::Down]);
    assert_eq!(current(&rt), "c", "b is skipped");
    keys(&mut rt, &[space(), Key::Right]);
    set(&mut rt, |s| s.columns[0].1 = vec!["a".into(), "b".into()]);
    keys(&mut rt, &[space()]);
    assert_eq!(rt.state.moves, Vec::new());
    assert_ne!(current(&rt), "");

    let d = middle(card(&rt, "d"));
    down(&mut rt, d);
    drag(&mut rt, (d.0, d.1 + 50.0));
    assert!(lifted(&rt));
    set(&mut rt, |s| s.columns[1].1 = vec!["e".into()]);
    assert!(!lifted(&rt));
    up(&mut rt, d);
    assert_eq!(saved(&rt), "ab e -");

    set(&mut rt, |s| s.disabled = true);
    let a = middle(card(&rt, "a"));
    carry(&mut rt, a, d);
    assert_eq!(saved(&rt), "ab e -");
}

fn frames(rt: &mut Runtime<App>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

fn long(s: &mut App) {
    s.size = (560.0, 200.0);
    s.columns[0].1 = (0..30).map(|n| format!("n{n}")).collect();
}

#[test]
fn a_long_column_scrolls_while_a_card_is_held_near_its_end() {
    let mut rt = open(long);
    let todo = column(&rt, "todo");
    assert!(close(todo[3], 200.0), "{todo:?}");
    assert!(close(column(&rt, "doing")[3], 200.0));
    let d = middle(card(&rt, "d"));
    let end = (middle(todo).0, 198.0);
    down(&mut rt, d);
    drag(&mut rt, end);
    frames(&mut rt, 200);
    up(&mut rt, end);
    let at = rt.state.columns[0].1.iter().position(|card| card == "d");
    assert!(at.is_some_and(|at| at >= 29), "{at:?}");
    focus(&mut rt);
    keys(&mut rt, &[Key::Home]);
    assert!(card(&rt, "n0")[1] >= 31.5, "keys scroll");
}

#[test]
fn a_narrow_board_scrolls_sideways() {
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = open(|s| {
            s.size = (300.0, 300.0);
            s.dir = dir;
        });
        let [left, _, width, _] = rect(&rt, "b");
        let inside = |[x, _, w, _]: [f32; 4]| x >= left - 0.5 && x + w <= left + width + 0.5;
        assert!(!inside(column(&rt, "done")));
        let a = middle(card(&rt, "a"));
        focus(&mut rt);
        let (on, back, edge) = if dir == Direction::Ltr {
            (Key::Right, Key::Left, left + width - 2.0)
        } else {
            (Key::Left, Key::Right, left + 2.0)
        };
        keys(&mut rt, &[on]);
        assert!(inside(card(&rt, "d")));
        keys(&mut rt, &[back]);
        assert!(inside(card(&rt, "a")));
        down(&mut rt, a);
        drag(&mut rt, (edge, a.1));
        frames(&mut rt, 120);
        up(&mut rt, (edge, a.1));
        assert_eq!(saved(&rt), "bc de a");
    }
}

fn touch(rt: &mut Runtime<App>, phase: TouchPhase, at: (f32, f32), time: f64) {
    rt.touch(1, phase, at.0, at.1, time);
    settle(rt);
}

fn rest(rt: &mut Runtime<App>, at: (f32, f32)) {
    touch(rt, TouchPhase::Started, at, 0.0);
    frames(rt, 60);
}

#[test]
fn a_finger_rests_on_a_card_to_pick_it_up() {
    let mut rt = open(|_| {});
    let (from, to) = (middle(card(&rt, "a")), middle(column(&rt, "done")));
    rest(&mut rt, from);
    assert!(lifted(&rt));
    touch(&mut rt, TouchPhase::Moved, to, 1.1);
    touch(&mut rt, TouchPhase::Ended, to, 1.2);
    assert_eq!(saved(&rt), "bc de a");
    assert_eq!(rt.state.opened, [""; 0]);

    let mut rt = open(long);
    let (from, end) = (middle(card(&rt, "d")), (100.0, 198.0));
    rest(&mut rt, from);
    touch(&mut rt, TouchPhase::Moved, end, 1.1);
    frames(&mut rt, 200);
    touch(&mut rt, TouchPhase::Ended, end, 5.0);
    let at = rt.state.columns[0].1.iter().position(|card| card == "d");
    assert!(at.is_some_and(|at| at >= 29), "it scrolls: {at:?}");
}

#[test]
fn a_finger_that_moves_scrolls_and_a_tap_opens() {
    let mut rt = open(|s| {
        long(s);
        s.size = (300.0, 200.0);
    });
    let at = middle(card(&rt, "n1"));
    touch(&mut rt, TouchPhase::Started, at, 0.0);
    touch(&mut rt, TouchPhase::Ended, at, 0.05);
    assert_eq!(rt.state.opened, ["n1"]);

    touch(&mut rt, TouchPhase::Started, at, 1.0);
    for step in 1..=6_u8 {
        let y = at.1 - f32::from(step) * 10.0;
        touch(
            &mut rt,
            TouchPhase::Moved,
            (at.0, y),
            1.0 + f64::from(step) * 0.02,
        );
    }
    touch(&mut rt, TouchPhase::Ended, (at.0, at.1 - 60.0), 1.5);
    assert!(middle(card(&rt, "n1")).1 < at.1 - 40.0);

    let x = column(&rt, "todo")[0];
    touch(&mut rt, TouchPhase::Started, at, 3.0);
    for step in 1..=6_u8 {
        let x = at.0 - f32::from(step) * 10.0;
        touch(
            &mut rt,
            TouchPhase::Moved,
            (x, at.1),
            3.0 + f64::from(step) * 0.02,
        );
    }
    touch(&mut rt, TouchPhase::Ended, (at.0 - 60.0, at.1), 3.5);
    assert!(column(&rt, "todo")[0] < x - 40.0);
    assert_eq!(rt.state.opened, ["n1"], "a swipe opens nothing");
    assert_eq!(rt.state.moves, Vec::new());
}

#[test]
fn cards_slide_apart_unless_motion_is_reduced() {
    let mut rt = open(|s| s.style = theme(false));
    focus(&mut rt);
    let (a, b) = (card(&rt, "a")[1], card(&rt, "b")[1]);
    keys(&mut rt, &[space(), Key::Down]);
    let moved = card(&rt, "b")[1];
    assert!(moved > a + 1.0, "b is on its way up: {moved}");
    frames(&mut rt, 90);
    assert!(close(card(&rt, "b")[1], a) && close(card(&rt, "a")[1], b));
    set(&mut rt, |s| s.style = theme(false).with_motion_scale(0.0));
    keys(&mut rt, &[Key::Up]);
    assert!(close(card(&rt, "a")[1], a) && close(card(&rt, "b")[1], b));
}

#[test]
fn the_board_says_what_it_is_and_what_happened() {
    let mut rt = open(|s| s.fixed = vec!["c"]);
    focus(&mut rt);
    let root = node(&rt, "b");
    assert_eq!((root.role(), root.label()), (Role::Group, Some("Work")));
    assert_eq!(root.role_description(), Some("board"));
    let todo = node(&rt, &format!("{}-cards", list_key("b", "todo")));
    assert_eq!(
        (todo.role(), todo.label()),
        (Role::List, Some("Column todo"))
    );
    assert_eq!(todo.size_of_set(), Some(3));
    let b = node(&rt, &card_key("b", "b"));
    assert_eq!((b.role(), b.label()), (Role::ListItem, Some("Card b")));
    assert_eq!(b.position_in_set(), Some(1), "counted from zero");
    assert_eq!(b.is_selected(), Some(false));
    assert!(node(&rt, &card_key("b", "c")).is_disabled());
    chord(&mut rt, space(), Mods::SHIFT);
    settle(&mut rt);
    assert_eq!(node(&rt, &card_key("b", "a")).is_selected(), Some(true));
    keys(&mut rt, &[Key::Escape]);
    rt.take_announcements();
    let mut heard = Vec::new();
    for key in [space(), Key::Right, space()] {
        keys(&mut rt, &[key]);
        heard.extend(rt.take_announcements());
    }
    assert_eq!(heard.len(), 3, "{heard:?}");
    assert!(heard.iter().all(|(words, _)| words.contains("Card a")));
    assert!(heard[1].0.contains("Column doing"), "{heard:?}");
    let tree = rt.accessibility_tree();
    let active = node(&rt, "b").active_descendant();
    let found = tree.nodes.iter().find(|(id, _)| Some(*id) == active);
    let found = found.and_then(|(_, node)| node.author_id());
    assert_eq!(found, Some(card_key("b", "a").as_str()));
}

#[test]
fn a_sideways_swipe_glides_on() {
    let mut rt = open(|s| s.size = (300.0, 300.0));
    let at = middle(card(&rt, "a"));
    rt.touch(1, TouchPhase::Started, at.0, at.1, 1.0);
    for step in 1..=4_u8 {
        let time = 1.0 + f64::from(step) * 0.016;
        let to = at.0 - f32::from(step) * 12.0;
        rt.touch(1, TouchPhase::Moved, to, at.1, time);
        rt.frame(0.016);
    }
    rt.touch(1, TouchPhase::Ended, at.0 - 48.0, at.1, 1.07);
    let lifted = column(&rt, "todo")[0];
    for _ in 0..30 {
        rt.frame(0.016);
    }
    let after = column(&rt, "todo")[0];
    assert!(after < lifted - 20.0, "{lifted} {after}");
    assert_eq!(rt.state.opened, [""; 0]);
}

#[test]
fn a_selected_card_that_is_disabled_during_a_drag_stays() {
    let mut rt = open(|_| {});
    rt.state.model.select(["a", "c"]);
    let (from, to) = (middle(card(&rt, "c")), middle(column(&rt, "done")));
    down(&mut rt, from);
    drag(&mut rt, to);
    set(&mut rt, |s| s.fixed = vec!["a"]);
    up(&mut rt, to);
    assert_eq!(saved(&rt), "ab de c");
}
