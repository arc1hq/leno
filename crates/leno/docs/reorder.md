# Reorder

Reorder rows or groups in a list or grid and commit the final order once.

## Move a row with the keyboard

Use stable item keys. Space or Enter picks up the focused row. Arrow keys move it. Home and End reach the ends. A second Space or Enter drops it.

```rust
use leno::Ms;
use leno::behavior::reorder::{Key, Reorder, reorder_message};

let mut queue = Reorder::new(vec!["draft", "review", "publish"]);
let grab = queue.keydown(&"review", Key::Space, Ms(0));
assert!(queue.moving(&"review"));
assert!(!grab.refocus);
let step = queue.keydown(&"review", Key::Up, Ms(30));
assert!(step.refocus);
assert!(step.proposal.is_none());
assert_eq!(queue.order(), ["review", "draft", "publish"]);

let drop = queue.keydown(&"review", Key::Enter, Ms(60));
let text = reorder_message(&drop.message.unwrap(), "Review");
assert_eq!(text, "Dropped Review at position 1 of 3.");
let change = drop.proposal.unwrap();
assert_eq!(change.place.index, 0);
queue.sync(change.value, Ms(80));
assert_eq!(queue.wake_at(), None);
```

Honor `handling` flags. Tab can cancel while continuing focus navigation. On `refocus`, restore focus to the moved key. Announce the formatted `message` once per outcome.

## Gather several rows

Set `options.group` from the selection before pickup. The block preserves list order and excludes disabled or missing keys. Compute the insertion index after removing the block.

```rust
use leno::Ms;
use leno::behavior::reorder::Reorder;

let mut rows = Reorder::new(vec![1, 2, 3, 4]);
rows.options.group = vec![3, 1];
rows.grab(&1);
rows.move_to(2);
assert_eq!(rows.order(), [2, 4, 1, 3]);

let result = rows.release_with(Ms(12), |next| next.value[0] == 1);
assert!(result.proposal.is_none());
assert_eq!(rows.order(), [1, 2, 3, 4]);
```

For a grid, set `Orientation::Grid { columns }` to match the rendered columns. A downward move with no cell underneath stays put. Pass layout direction through `KeyEvent::rtl`.

## Connect a pointer

Start a `Drag` with `DRAG_OPTIONS`. Measure the original row into `Start`. When the drag starts, call `pointer_start` and pass each sample to `pointer_move` with current row rectangles, scroll travel and direction. Use `Start::translation` to compensate for the dragged row's new layout position. End with `pointer_end`, including the cancellation flag.

## Draw a move without a new layout

Keep the list laid out in the app's order while an item moves, and draw each item at an offset. The boxes then stay still, which keeps a drag steady. `carry` moves the dragged items to the pointer. `offsets` says how far to draw each item from its box: the dragged item follows the pointer and the others make room.

```rust
use leno::Ms;
use leno::behavior::reorder::{Grip, Reorder, sort_to};

let mut queue = Reorder::new(vec!["draft", "review", "publish"]);
let laid = [
    ("draft", [0.0, 0.0, 200.0, 30.0]),
    ("review", [0.0, 40.0, 200.0, 30.0]),
    ("publish", [0.0, 80.0, 200.0, 30.0]),
];
queue.pointer_start(&"draft", false);
// The pointer holds the item 10 pixels below its top left corner.
let grip = Grip { at: [10.0, 10.0], pointer: [10.0, 45.0] };
queue.carry(&laid, grip, false);
assert_eq!(queue.order(), ["review", "draft", "publish"]);
assert_eq!(queue.offsets(&laid, Some(grip), false), [[0.0, 35.0], [0.0, -40.0], [0.0, 0.0]]);

let drop = queue.release(Ms(0)).proposal.unwrap();
queue.settle();
let mut tasks = vec!["draft", "review", "publish"];
sort_to(&mut tasks, &drop.value, |task| task);
assert_eq!(tasks, ["review", "draft", "publish"]);
```

An item stays inside the list, and in a line it moves only along that line. Call `settle` after a drop when the app answers at once: a refused order then goes back with the next render. For a grid, `measure` counts the columns from the same boxes. While nothing is picked up, `neighbor` tells where an arrow key goes.

## Reconcile saved values

| Method | Purpose |
| --- | --- |
| `order` | Render the active draft, pending drop or owner order, in that priority. |
| `release_with` | Validate a drop synchronously before accepting a proposal. |
| `move_item` | Propose an imperative move. Apply application permissions here because this path bypasses the pickup check. |
| `sync` | Supply authoritative data after saving or when other edits arrive. |
| `wake_at`, `wake` | Schedule and deliver the deadline for a pending drop. |

The draft stays visible briefly after drop. Match save responses to their revisions because older requests may still complete during this interval.
