use super::{Board, Event, Lists, Message, transfer_message};
use crate::Ms;
use crate::behavior::reorder::{Handling, Key, KeyEvent, Phase};

type Id = &'static str;

fn lists() -> Lists<u8, Id> {
    vec![
        ("todo", vec![1, 2, 3]),
        ("doing", vec![4]),
        ("empty", vec![]),
        ("done", vec![5, 6]),
    ]
}

fn board() -> Board<u8, Id> {
    let mut board = Board::new();
    assert_eq!(board.sync(lists(), Vec::new(), Ms(0)), Vec::new());
    board
}

fn press(board: &mut Board<u8, Id>, key: Key) -> Vec<Event<u8, Id>> {
    board.key(key, Ms(0)).1
}

fn at(board: &Board<u8, Id>) -> u8 {
    board.current().copied().unwrap_or_default()
}

fn said(events: &[Event<u8, Id>]) -> Vec<(Phase, String)> {
    let say = |message: &Message<u8, Id>| {
        let card = message.key.to_string();
        (
            message.phase,
            transfer_message(message, &card, message.place.to),
        )
    };
    let messages = events.iter().filter_map(|event| match event {
        Event::Say(message) => Some(say(message)),
        Event::Show(_) | Event::Open(_) | Event::Move(_) => None,
    });
    messages.collect()
}

fn moved(events: &[Event<u8, Id>]) -> Option<Lists<u8, Id>> {
    events.iter().find_map(|event| match event {
        Event::Move(change) => Some(change.value.clone()),
        Event::Show(_) | Event::Open(_) | Event::Say(_) => None,
    })
}

const COLUMN: f32 = 100.0;

/// Columns side by side, with cards of 40 that start at the top.
fn drag(board: &mut Board<u8, Id>, x: f32, y: f32) -> Vec<Event<u8, Id>> {
    let shown = board.lists().to_vec();
    let place = |name: &Id| shown.iter().position(|(list, _)| list == name);
    let left = |at: usize| (0..at).fold(0.0, |x, _| x + COLUMN);
    board.drag(
        [x, y],
        |name| Some([left(place(name)?), 0.0, 90.0, 300.0]),
        |key| {
            let (at, row) = super::find(&shown, key)?;
            let top = (0..row).fold(0.0, |y, _| y + 40.0);
            Some([left(at), top, 90.0, 40.0])
        },
    )
}

#[test]
fn arrows_visit_enabled_cards_and_stop_at_the_ends() {
    let mut board = Board::new();
    board.sync(lists(), vec![2, 5], Ms(0));
    assert_eq!(board.focus(), [Event::Show(1)]);
    assert_eq!(press(&mut board, Key::Up), [Event::Show(1)]);
    press(&mut board, Key::Down);
    assert_eq!(at(&board), 3, "passes the disabled card");
    press(&mut board, Key::Right);
    assert_eq!(at(&board), 4, "a shorter column has its last card");
    press(&mut board, Key::Right);
    assert_eq!(at(&board), 6, "passes the empty column and a disabled card");
    press(&mut board, Key::Right);
    assert_eq!(at(&board), 6);
    let back = KeyEvent {
        rtl: true,
        ..Key::Right.into()
    };
    board.key(back, Ms(0));
    assert_eq!(at(&board), 4);
    press(&mut board, Key::Left);
    press(&mut board, Key::End);
    assert_eq!(at(&board), 3);
    press(&mut board, Key::Home);
    assert_eq!(at(&board), 1);
    let chord = KeyEvent {
        modified: true,
        ..Key::Down.into()
    };
    assert_eq!(board.key(chord, Ms(0)), (Handling::Pass, vec![]));
}

#[test]
fn enter_opens_and_space_moves() {
    let mut board = board();
    board.focus();
    assert_eq!(press(&mut board, Key::Enter), [Event::Open(1)]);
    press(&mut board, Key::Space);
    assert_eq!(board.held(), Some((&[1][..], &1)));
    press(&mut board, Key::Down);
    assert_eq!(board.lists()[0].1, [2, 1, 3]);
    // Enter drops what is held, like Space.
    let drop = press(&mut board, Key::Enter);
    assert_eq!(said(&drop)[0].1, "Dropped 1 in todo, position 2 of 3.");
    let next = moved(&drop).unwrap_or_default();
    assert_eq!(board.sync(next, Vec::new(), Ms(5)), Vec::new());
    assert_eq!((at(&board), board.wake_at()), (1, None));
}

#[test]
fn escape_and_leaving_put_a_held_card_back() {
    let mut board = board();
    board.focus();
    for leave in [false, true] {
        press(&mut board, Key::Space);
        press(&mut board, Key::Right);
        assert_eq!(board.lists()[1].1, [1, 4]);
        let events = if leave {
            board.blur()
        } else {
            press(&mut board, Key::Escape)
        };
        assert_eq!(said(&events)[0].1, "Moved 1 back to todo, position 1 of 3.");
        assert_eq!(board.lists(), lists());
        assert_eq!(at(&board), 1);
    }
    press(&mut board, Key::Space);
    let (handling, events) = board.key(Key::Tab, Ms(0));
    assert!(!handling.prevent_default(), "focus moves on");
    assert_eq!(said(&events)[0].0, Phase::Cancel);
}

#[test]
fn selected_cards_move_together_and_stay_selected() {
    let mut board = board();
    board.press(&3, true);
    board.press(&4, true);
    board.press(&5, true);
    board.toggle();
    assert_eq!((board.selected(), at(&board)), (&[3, 4][..], 5));
    board.grab(&4);
    drag(&mut board, 250.0, 10.0);
    assert_eq!(board.lists()[2].1, [3, 4]);
    let events = board.release(false, Ms(1));
    assert_eq!(
        said(&events)[0].1,
        "Dropped 2 items in empty, position 2 of 2."
    );
    board.sync(moved(&events).unwrap_or_default(), Vec::new(), Ms(2));
    assert_eq!(board.selected(), [3, 4]);
    // A card outside the selection moves alone.
    board.grab(&1);
    assert_eq!(board.held(), Some((&[1][..], &1)));
    board.release(true, Ms(3));
    assert_eq!(press(&mut board, Key::Escape), []);
    assert_eq!(board.selected(), Vec::new());
    assert_eq!(board.key(Key::Escape, Ms(0)).0, Handling::Pass);
    board.press(&1, true);
    assert_eq!(board.press(&2, false), [Event::Open(2)]);
    assert_eq!(board.selected(), Vec::new());
}

#[test]
fn a_drag_follows_the_pointer_and_escape_puts_it_back() {
    let mut board = board();
    let grab = board.grab(&2);
    assert_eq!(said(&grab)[0].0, Phase::Grab);
    assert!(board.dragging() && board.is_held(&2));
    drag(&mut board, 350.0, 50.0);
    assert_eq!(board.lists()[3].1, [5, 2, 6]);
    assert!(
        drag(&mut board, 350.0, 55.0).is_empty(),
        "the gap is steady"
    );
    assert_eq!(board.key(Key::Down, Ms(0)), (Handling::Prevent, vec![]));
    let (_, events) = board.key(Key::Escape, Ms(0));
    assert_eq!(said(&events)[0].0, Phase::Cancel);
    assert_eq!(board.lists(), lists());
    assert_eq!(board.release(false, Ms(0)), Vec::new());
    assert_eq!(board.grab(&9), Vec::new());
}

#[test]
fn a_refused_or_unanswered_move_goes_back_and_says_so() {
    let mut board = board();
    board.focus();
    press(&mut board, Key::Space);
    press(&mut board, Key::Right);
    assert!(moved(&press(&mut board, Key::Space)).is_some());
    let back = "Moved 1 back to todo, position 1 of 3.";
    assert_eq!(said(&board.refuse())[0].1, back);
    assert_eq!(board.lists(), lists());
    assert_eq!(board.refuse(), Vec::new());

    press(&mut board, Key::Space);
    press(&mut board, Key::Right);
    board.key(Key::Space, Ms(10));
    assert_eq!(board.sync(lists(), Vec::new(), Ms(500)), Vec::new());
    assert_eq!(board.lists()[1].1, [1, 4], "waits for the host");
    assert_eq!(board.wake_at(), Some(Ms(1010)));
    assert_eq!(board.wake(Ms(900)), Vec::new());
    assert_eq!(said(&board.wake(Ms(1010)))[0].1, back);
    assert_eq!((board.lists(), at(&board)), (&lists()[..], 1));

    // The host may save something else instead.
    press(&mut board, Key::Space);
    press(&mut board, Key::Down);
    press(&mut board, Key::Space);
    let mut other = lists();
    other[3].1 = vec![6, 5];
    assert_eq!(said(&board.sync(other, Vec::new(), Ms(20)))[0].1, back);
}

#[test]
fn a_move_ends_when_its_card_goes_away_or_is_disabled() {
    let mut board = board();
    board.grab(&2);
    drag(&mut board, 350.0, 10.0);
    let mut without = lists();
    without[0].1 = vec![1, 3];
    assert_eq!(board.sync(without.clone(), Vec::new(), Ms(0)), Vec::new());
    assert!(board.held().is_none());
    assert_eq!(at(&board), 5, "the card at its place");

    board.grab(&3);
    drag(&mut board, 350.0, 10.0);
    let events = board.sync(without, vec![3], Ms(0));
    assert_eq!(said(&events)[0].0, Phase::Cancel);
    assert!(board.held().is_none());
}

#[test]
fn a_column_that_stops_taking_a_card_sends_it_back() {
    let full = std::rc::Rc::new(std::cell::Cell::new(false));
    let mut board = board();
    board.accept({
        let full = full.clone();
        move |_, list| *list != "done" || !full.get()
    });
    board.grab(&1);
    drag(&mut board, 350.0, 10.0);
    assert!(board.takes(&"done"));
    full.set(true);
    let events = board.sync(lists(), Vec::new(), Ms(0));
    assert_eq!(said(&events)[0].0, Phase::Cancel);
    board.grab(&1);
    assert!(!board.takes(&"done") && board.takes(&"todo"));
    assert_eq!(drag(&mut board, 350.0, 10.0), Vec::new());
}

#[test]
fn the_current_card_recovers_near_its_place() {
    let mut board = board();
    board.press(&2, false);
    let mut next = lists();
    next[0].1 = vec![1, 3];
    board.sync(next.clone(), Vec::new(), Ms(0));
    assert_eq!(at(&board), 3);
    next[0].1 = vec![1];
    board.sync(next.clone(), Vec::new(), Ms(0));
    assert_eq!(at(&board), 1);
    next[0].1 = vec![];
    board.sync(next, Vec::new(), Ms(0));
    assert_eq!(at(&board), 4);
    board.sync(Vec::new(), Vec::new(), Ms(0));
    assert_eq!(board.current(), None);
    assert_eq!(board.key(Key::Down, Ms(0)).0, Handling::Pass);
    board.select(vec![6]);
    board.sync(lists(), Vec::new(), Ms(0));
    assert_eq!(board.focus(), [Event::Show(6)], "starts from the selection");
}
