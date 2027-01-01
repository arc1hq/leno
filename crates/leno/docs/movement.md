# Movement

Move selected objects together with a temporary drag offset and commit positions on release.

## Drag on a zoomed surface

At double zoom, dragging a pin from `[12, 8]` by 22 screen units moves it 11 canvas units. The drop snaps to a four-unit grid.

```rust
use leno::behavior::movement::{Item, Movement, Reason};

let pins = [Item::new("note", [12.0, 8.0])];
let mut drag = Movement::default();
drag.grid.scale = 2.0;
drag.grid.step = 4.0;

assert!(drag.begin([100.0, 60.0], &pins));
assert!(!drag.update([102.0, 60.0]));
assert!(drag.update([122.0, 60.0]));
assert_eq!(drag.offset(&"note"), Some([11.0, 0.0]));

let drop = drag.finish(&pins).unwrap();
assert_eq!(drop.reason, Reason::Drag);
assert_eq!(drop.positions, [("note", [24.0, 8.0])]);
assert_eq!(pins[0].position, [12.0, 8.0]);
```

Measure the origin, pointer updates and three-unit drag threshold in screen coordinates. Set `grid.scale` to the zoom factor and store positions in canvas units. Converting pointer coordinates too would apply zoom twice.

## Nudge selected items

Alt plus an arrow proposes a one-step move on the focused item. Add Shift for a large step. Offer the same operation through a menu.

```rust
use leno::behavior::movement::{Arrow, Item, Key, KeyEvent, Movement};

let mut first = Item::new(1, [18.0, 0.0]);
first.bounds = Some([0.0, 0.0, 20.0, 20.0]);
let items = [first, Item::new(2, [5.0, 0.0])];
let mut key = KeyEvent::new(Key::Arrow(Arrow::Right));
let movement = Movement::default();
assert!(movement.key(&items, key).is_none());
key.modifiers.alt = true;
key.modifiers.shift = true;
let change = movement.key(&items, key).unwrap();
assert_eq!(change.positions, [(1, [20.0, 0.0]), (2, [15.0, 0.0])]);
```

Bounds constrain the position of each item independently. For a top-left origin, subtract the item's size from the allowed travel.

## Keep a group rigid and line it up

`together` turns an offset into one that every item can move by, so the group keeps its shape at a boundary. `align` finds the edges and centers near a rectangle and the guides to draw. `land` does both. Return it from `snap`, then end with `release`, which keeps the offset people saw.

```rust
use leno::behavior::movement::{land, Item, Movement};

let items = [Item::new("photo", [10.0, 10.0]), Item::new("caption", [10.0, 80.0])];
let held = [[10.0, 10.0, 60.0, 60.0], [10.0, 80.0, 60.0, 20.0]];
let others = [[100.0, 200.0, 50.0, 50.0]];
let mut drag = Movement::default();
drag.begin([0.0, 0.0], &items);
drag.snap([88.0, 0.0], |_, offset| {
    land(&items, held, others, offset, Default::default(), 4.0)
});
assert_eq!(drag.draft().unwrap().guides.len(), 1);
let change = drag.release(&items).unwrap();
assert_eq!(change.positions, [("photo", [100.0, 10.0]), ("caption", [100.0, 80.0])]);
```

For arrow keys that move a draft until Enter or Escape, call `begin`, then `push` for each arrow, then `release` or `cancel`.

## Coordinate the host

| Operation | When to use it |
| --- | --- |
| `begin` | Pass selected items with stable keys. Disabled items stay put. |
| `snap` | Replace `update` to adjust the live offset and return alignment guides. |
| `draft`, `offset` | Paint the temporary translation and guides without changing stored positions. |
| `finish` | Supply fresh items. Missing or disabled keys are skipped. A no-op has no proposal. |
| `release` | Like `finish`, but every item moves by exactly the offset on screen. |
| `push` | Move the draft with arrow keys. |
| `cancel` | Clear the draft on Escape, lost capture or teardown. |
| `move_by`, `move_to` | Request a programmatic move using the default unit grid. |

Use `Change::message` to announce an accepted move. For a multi-selection it reports the count and the first resulting position. If the host declines the proposal, redraw from the original positions.
