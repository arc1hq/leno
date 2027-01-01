# Undo

Keep earlier states of a text, a board or a drawing, and join small edits into one step.

Reach for this when people edit something of your own, such as a board or a drawing. Text fields already undo typing, but the rest is your app's data, so its history is yours to keep.

## Record edits

Record the state **after** each edit. Edits of one group join while they follow each other without a pause of 500 ms, so a run of typing is undone at once.

```rust
use leno::Ms;
use leno::util::undo::UndoStack;

let mut history = UndoStack::new(String::new());
history.record_in("type", "h".into(), Ms(0));
history.record_in("type", "hi".into(), Ms(120));
history.record("hi 👋".into());

assert_eq!(history.undo().unwrap(), "hi");
assert_eq!(history.undo().unwrap(), "");
assert!(!history.can_undo());
assert_eq!(history.redo().unwrap(), "hi");
```

A new edit drops the states that were undone. `seal` ends a group early. Call it when the caret jumps or a new word starts.

## Put the caret back

Store the selection in the state. Before an edit, write the present selection into `current_mut`, so that undo returns the caret to where the edit began.

```rust
use leno::util::undo::UndoStack;

let mut history = UndoStack::new(("one two".to_owned(), 0));
history.current_mut().1 = 7;
history.record(("one two three".to_owned(), 13));
assert_eq!(history.undo().unwrap(), &("one two".to_owned(), 7));
```

## Change the past

Some changes are not edits, such as an upload that finishes. `update` rewrites every state, so undo cannot bring the unfinished one back.

| API | Use |
| --- | --- |
| `record` | Add a step of its own. |
| `record_in` | Add to the group, or start one. |
| `seal` | End the group. |
| `update` | Rewrite every state without a step. |
| `reset` | Start over, such as after opening another document. |
| `limit`, `pause` | Keep another number of steps than 100, or wait longer. |

`TokenEditor` keeps such a history itself. The text fields of Rune and GPUI have their own, so do not add a second one to them.
