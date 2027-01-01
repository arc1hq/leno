# Board

Columns of cards that people open, select and move by pointer or keyboard.

A `Board` keeps the current card, the selection and the move in progress. The host keeps the lists. It passes them to `sync` before every draw, draws `lists`, and acts on the events that each call returns.

## Move a card with the keyboard

Space picks the current card up and drops it. In between, the arrows move it. Use card keys that are unique across the board.

```rust
use leno::Ms;
use leno::behavior::reorder::Key;
use leno::pattern::board::{Board, Event, transfer_message};

let mut saved = vec![("To do", vec!["write", "test"]), ("Done", vec![])];
let mut board = Board::new();
board.sync(saved.clone(), vec![], Ms(0));
assert_eq!(board.focus(), [Event::Show("write")]);

board.key(Key::Space, Ms(10));
board.key(Key::Right, Ms(20));
assert_eq!(board.lists()[1].1, ["write"]);

let (_, events) = board.key(Key::Space, Ms(30));
for event in events {
    match event {
        Event::Move(change) => saved = change.value,
        Event::Say(message) => {
            let text = transfer_message(&message, "Write", message.place.to);
            assert_eq!(text, "Dropped Write in Done, position 1 of 1.");
        }
        Event::Show(_) | Event::Open(_) => {}
    }
}
board.sync(saved, vec![], Ms(40));
assert_eq!(board.current(), Some(&"write"));
```

The current card stays current in its new column, so point an active descendant at it and focus follows. Left and Right skip columns that refuse the card. `key` also returns how to treat the key press. Pass `KeyEvent::rtl` in a layout that reads from the right.

## Refuse a move, or save it later

A dropped card stays where it was dropped until `sync` has the answer. Without one it goes back after a second, when `wake_at` is due. `refuse` puts it back at once.

```rust
use leno::Ms;
use leno::pattern::board::{Board, Event};

let lists = vec![("Draft", vec![1, 2]), ("Live", vec![])];
let mut board = Board::new();
board.accept(|card, list| *card != 2 || *list != "Live");
board.sync(lists.clone(), vec![], Ms(0));

board.grab(&2);
assert!(!board.takes(&"Live"));
board.release(true, Ms(10));

board.grab(&1);
board.drag([150.0, 10.0], |list| {
    Some([if *list == "Draft" { 0.0 } else { 100.0 }, 0.0, 90.0, 200.0])
}, |_| None);
let events = board.release(false, Ms(20));
assert!(matches!(events.last(), Some(Event::Move(change)) if change.key == 1));
assert!(board.lists()[0].1 == [2]);

let events = board.refuse();
assert!(matches!(&events[..], [Event::Say(_)]));
assert_eq!(board.lists(), lists);
```

## Connect a board

| Method | When to call it |
| --- | --- |
| `sync` | Before every draw, with the saved lists and the disabled cards. |
| `focus`, `blur` | Keyboard focus reached or left the board. Leaving puts back a card that the keyboard holds. |
| `press` | A card was clicked. It opens, or joins the selection. |
| `grab`, `drag`, `release` | A pointer pressed a card and moved past the drag threshold, then moved on, then let go. |
| `toggle` | Add the current card to the selection, or take it out. |
| `wake` | The clock reached `wake_at`. |

Selected cards move together when one of them is picked up. Draw the held cards of `lists` as the gap where they would land, and the card itself under the pointer. Run an `AutoScroll` for the columns and the board while `dragging` is true.
