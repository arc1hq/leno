# Area

Map a pointer position to two values with independent ranges and steps.

## Map the surface to values

Measure the rectangle in pointer coordinates. In left-to-right layouts, values increase rightward on the first axis and upward on the second. Use `thumb` to place the snapped value on the surface.

```rust
use leno::behavior::area::{Area, Effect, Input, Reason};

let bounds = [40.0, 20.0, 200.0, 100.0];
let mut field = Area::default();
let start = field.on(Input::Down { at: [90.0, 45.0], bounds });
assert!(start.contains(&Effect::FocusThumb));
assert_eq!(field.value(), [0.25, 0.75]);
assert_eq!(field.thumb(bounds), [90.0, 45.0]);

field.on(Input::Move { at: [300.0, 120.0], bounds });
assert_eq!(field.on(Input::Up), [
    Effect::Commit([1.0, 0.0], Reason::Drag),
]);
assert!(field.on(Input::Up).is_empty());
```

Render a preview on `Changed` and persist on `Commit`. Capture the active pointer in the host so a release outside still reaches the model. A press on the current value can request focus and commit without a preceding change.

## Choose units and keys

The mixer uses −10 to 10 for pan and 0 to 100 for gain. The host can reject edits before the model changes.

```rust
use leno::behavior::area::{Area, Arrow, Input, Key, KeyEvent, Steps};

let mut mixer = Area::new(
    [0.0, 50.0],
    Steps::new(-10.0, 10.0, 1.0),
    Steps::new(0.0, 100.0, 5.0),
);
let up = Input::Key(KeyEvent::new(Key::Arrow(Arrow::Up)));
mixer.on(up);
assert_eq!(mixer.value(), [0.0, 55.0]);

let blocked = mixer.on_checked(up, |point, _| point[1] <= 55.0);
assert!(blocked.is_empty());
assert_eq!(mixer.value(), [0.0, 55.0]);
```

Arrow keys change one step. Shift multiplies that by ten. Home and End move along the first axis. Page Up and Page Down change the second by a tenth of its span, snapped to a step. Set `rtl` on the model to mirror the horizontal interaction and thumb.

## Keep other controls in sync

| API | Host behavior |
| --- | --- |
| `fractions` | Read normalized values for a gradient or meter. |
| `value_text` | Name both axes and announce percentages. Format domain units yourself if needed. |
| `Input::Set` | Sync an edit from another control. The model snaps the point without issuing a commit. |
| `Input::Cancel` | Put back the value from before the drag, for Escape or a lost pointer. Nothing is committed. |
| `Input::Disabled(true)` | Finish a live drag with its last accepted value and block user input. |
| `Input::Dispose` | Drop the gesture silently during teardown. |

Provide a focusable thumb and named numeric fields for precise entry. Derive both from the same accepted value.
