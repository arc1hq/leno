# Resize

Constrain a draft rectangle while drawing, moving or resizing it.

## Keep the opposite edge fixed

Use `[x, y, width, height]` in editor coordinates. Dragging the west handle fixes the right edge, even at minimum width.

```rust
use leno::behavior::resize::{Handle, Key, KeyEvent, Resize};

let mut editor = Resize::default();
editor.limits.min = [60.0, 30.0];
let box_at_rest = [20.0, 10.0, 140.0, 70.0];
let key = KeyEvent::new(Key::Home);
let change = editor.key("cover", box_at_rest, Handle::West, key).unwrap();

assert_eq!(change.rect, [100.0, 10.0, 60.0, 70.0]);
assert_eq!(change.rect[0] + change.rect[2], 160.0);
```

Name each focusable handle and use `Handle::cursor`. Arrows move on valid axes. Shift increases the step. Single edges also accept Page Up, Page Down, Home and End. An unbounded maximum has no finite destination.

## Draw a new box

Pass `draw` the storage-space origin and the screen-space press point. This example draws up and left and holds Shift to keep a square. At double zoom, 80 screen units become 40 drawing units.

```rust
use leno::behavior::resize::{Handle, Resize};

let mut editor = Resize::default();
editor.grid.scale = 2.0;
editor.limits.bounds = Some([0.0, 0.0, 200.0, 200.0]);

assert!(editor.draw(3, [75.0, 60.0], [150.0, 120.0]));
assert!(!editor.update([149.0, 119.0], false));
assert!(editor.update([70.0, 80.0], true));
assert_eq!(editor.shown(&3, None), Some([35.0, 20.0, 40.0, 40.0]));

let change = editor.finish().unwrap();
assert_eq!(change.handle, Handle::NorthWest);
assert_eq!(change.rect, [35.0, 20.0, 40.0, 40.0]);
assert!(editor.finish().is_none());
```

For an existing box, Shift uses its starting ratio. Set `limits.aspect` to enforce a particular width divided by height. Pulling a single edge adjusts the other dimension around its center.

## Fit, snap and save

| Method | Responsibility |
| --- | --- |
| `begin`, `draw` | Start an existing handle or a new box. Skip unavailable targets. |
| `update`, `snap` | Supply the latest screen position and Shift state. A custom snap callback receives the fitted box and can return alignment guides. |
| `shown`, `draft` | Render the temporary box and any guides. |
| `finish` | Round the moving dimensions to the grid and fit the result within the limits. A move snaps the position while preserving size. |
| `Handle::area`, `Handle::point`, `Handle::label` | Place a handle on the box and name it. |
| `settle` | Show the draft on a coarse grid, where `finish` would leave it. |
| `push` | Resize the draft with arrow keys until `finish` or `cancel`. |
| `cancel` | Discard the draft on Escape or lost capture. |
| `resize_by`, `resize_to` | The first uses handle geometry and limits. The second accepts an explicit finite rectangle and bypasses the disabled flag and limits. |

Apply each proposal once. Announce accepted dimensions with `Change::message`. Test boxes smaller than a grid step, fixed edges between lines and moves against boundaries.
