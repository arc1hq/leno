# GridFocus

Navigate a grid with one Tab stop, skipping disabled cells and deferring focus for unmounted targets.

## Mark the entry point

Use zero-based coordinates. Mark unavailable cells in `Grid`, including empty positions in a partial row. The first allowed cell starts as the Tab stop.

```rust
use leno::behavior::grid::{Arrow, Cell, Grid, GridFocus, Key, KeyEvent};

let grid = Grid::new(3, 4).disabled(&|cell| cell.col == 0 || cell.col == 2);
let mut focus = GridFocus::new();
let start = Cell::new(0, 1);
let end = Cell::new(0, 3);
focus.bind("a", start);
focus.bind("b", end);
assert_eq!(focus.tab_index(&grid, start), 0);
assert_eq!(focus.tab_index(&grid, end), -1);

focus.focus(&grid, start, None);
let right = KeyEvent::new(Key::Arrow(Arrow::Right));
let moved = focus.keydown(&grid, right, Some(&"a")).unwrap();
assert_eq!(moved.reveal, end);
assert_eq!(moved.focus, Some("b"));

let edge = focus.keydown(&grid, right, Some(&"b")).unwrap();
assert!(!edge.changed());
assert_eq!(edge.focus, None);
```

Consume every move from `keydown`, including arrows blocked at an edge. Pass `None` through to the host. Set `KeyEvent::rtl` for right-to-left text and map the platform’s primary shortcut modifier to `modifiers.command`.

## Reveal an unmounted cell

Supply full grid dimensions but bind only mounted cells. Reveal the position first. If a move has no focus target, `pending` distinguishes a deferred request from an already focused cell.

```rust
use leno::behavior::grid::{Cell, Grid, GridFocus};

let grid = Grid::new(1_000, 3);
let mut focus = GridFocus::new();
let first = Cell::new(0, 0);
let target = Cell::new(800, 0);
focus.bind(10, first);
focus.focus(&grid, first, None);

let request = focus.focus(&grid, target, Some(&10)).unwrap();
assert_eq!(request.reveal, target);
assert_eq!(request.focus, None);
assert_eq!(focus.pending(), Some(target));

focus.bind(20, target);
assert_eq!(focus.after_bind(Some(&10)), Some(20));
assert_eq!(focus.after_bind(Some(&20)), None);
```

Pass actual focus to `after_bind`. If focus moves while a row loads, call `interrupt` with the new target. The Tab stop follows that cell or returns to the previous mounted cell when focus leaves the grid. Run `next_task` on the next event-loop turn. Use `blur_settled` to distinguish a disconnected source during rendering from a later focus change.

## Share navigation with selection

Home and End target the current row. With the command modifier they reach the grid’s first and last allowed cells. Page Up and Page Down move by `page_size`, which defaults to ten rows. Set it to the visible row count. If the target is disabled, navigation searches farther in the same column, then back toward the starting row.

On `Move::shift`, extend a separate `cell_range` selection to `reveal`. For ordinary moves, `by_cell` limits repaints to the old and new cells. It returns true when a missing endpoint requires a full refresh.

## Respond to layout changes

Call `Grid::invalidate` when eligibility rules change. If the active cell disappears or becomes disabled, Tab and navigation use the first allowed cell. Clear the stored position with `set_active(None)` to cancel a pending move. Give an all-disabled grid a focusable container or another exit.

| API | Use |
| --- | --- |
| `Grid::destination` | Calculate a bounded position from a navigation command |
| `bind`, `unbind`, `set_place`, `set_connected` | Keep rendered handles in sync. The newest connected binding wins |
| `focus`, `focus_with` | Request a position directly or include the movement reason and Shift state |
| `keydown`, `Move::changed` | Handle navigation and distinguish movement from an edge key |
| `pending`, `after_bind` | Complete deferred focus when a row appears |
| `interrupt`, `destroy` | Cancel a delayed move or release the bindings |

For a flat `Collection` with a column count, `grid::step` moves Left and Right across row boundaries. `GridFocus` stops at row edges.
