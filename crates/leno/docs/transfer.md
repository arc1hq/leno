# Transfer

Transfer items between ordered lists in a single draft that cancels across all lists.

## Transfer a group

Use keys unique across the board. A group may span columns. The drop records each original list and the destination of the grabbed item.

```rust
use leno::Ms;
use leno::behavior::reorder::Key;
use leno::behavior::transfer::Transfer;

let mut board = Transfer::new(vec![
    ("Inbox", vec![1, 2]),
    ("Active", vec![3]),
    ("Done", vec![]),
]);
board.options.group = vec![1, 3];
board.keydown(&3, Key::Space, Ms(0));
board.keydown(&3, Key::Right, Ms(20));
assert_eq!(board.lists()[2].1, [1, 3]);

let drop = board.keydown(&3, Key::Space, Ms(40));
let change = drop.proposal.unwrap();
assert_eq!(change.place.from, "Active");
assert_eq!(change.place.to, "Done");
assert_eq!(change.place.index, 1);
assert_eq!(change.place.moved[0].from, "Inbox");
board.sync(change.value, Ms(50));
```

Up and Down change the insertion position within a column. Left and Right move across columns and respect `KeyEvent::rtl`. Set `options.order` if the displayed order differs from the stored one. Apply the returned focus request after the card mounts in its destination.

## Check the destination

Disabled items cannot be picked up. Check incoming items against the destination policy. Horizontal keyboard navigation skips blocked columns. A held item may always return to the list it came from, so a policy can count what is saved. `takes` tells which lists to offer while something is held.

```rust
use leno::behavior::transfer::Transfer;

let mut board = Transfer::with_accepts(
    vec![("Draft", vec![7]), ("Reviewed", vec![])],
    |item, list| *item != 7 || *list != "Reviewed",
);
assert!(board.move_item(&7, &"Reviewed", 0).proposal.is_none());

let change = board.move_item(&7, &"Archive", 0).proposal.unwrap();
assert_eq!(change.value[2], ("Archive", vec![7]));
assert_eq!(board.lists().len(), 2);
```

A permitted destination can create a missing list. For a fixed board, restrict the predicate to known destinations. `move_item` returns a proposal without mutating the board. Validate permissions separately for programmatic moves.

## Connect a board

| Method | What to supply |
| --- | --- |
| `pointer_start` | Grabbed card key and whether it had focus. |
| `pointer_move` | Pointer position and separate measurement callbacks for columns and cards. |
| `move_to` | An explicit target list and insertion index during an active move. |
| `pointer_end` | Cancellation flag and current time. Save an accepted proposal once. |
| `sync`, `rebase` | Current owner data, or a request to recheck a changed policy. |

The closest measured column wins. Return `None` for unmounted cards and keep their keys in the data. Update measurements after `AutoScroll` changes the viewport. Use `transfer_message` to announce a move with the visible card and list names, and schedule `wake_at` while awaiting a controlled update.
