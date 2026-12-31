# Drag

Track a pointer drag from activation through capture, frame updates and click suppression.

## Separate a click from a drag

For a row that opens on click and reorders on drag, use a positive threshold. Movement along either axis can cross it.

```rust
use leno::behavior::drag::{Drag, Effect, Options, Sample};

let options = Options {
    threshold: 5.0,
    cancel_on_escape: true,
    ..Options::default()
};
let (mut drag, initial) = Drag::begin(7, [10.0, 20.0], options);
assert!(initial.is_empty());
assert!(drag.update(7, [13.0, 24.0], None).is_empty());
assert!(drag.update(8, [99.0, 40.0], None).is_empty());

let start = drag.update(7, [15.0, 22.0], None);
assert_eq!(start, [Effect::Start, Effect::Capture, Effect::Frame]);
assert!(drag.update(7, [18.0, 24.0], None).is_empty());
assert_eq!(drag.frame(), Some(Effect::Move(Sample {
    at: [18.0, 24.0], movement: [8.0, 4.0], locked: false,
})));
assert_eq!(drag.frame(), None);
```

Keep receiving moves before capture. On `Frame`, schedule one call to `frame`. Each sample contains the latest position and the sum of deltas since the last sample. Apply it once.

## Keep the grab point

Measure the dragged item when the user presses it. `Preview` preserves the offset between the pointer and the top left of the item.

```rust
use leno::behavior::drag::Preview;

let card = Preview::new([40.0, 10.0, 120.0, 60.0], [55.0, 15.0]);
assert_eq!(card.at([100.0, 30.0]), [85.0, 25.0, 120.0, 60.0]);
```

Draw the preview above other content and exclude it from hit testing and accessibility. Pass the underlying target to `AutoScroll` or `Transfer`. Keep a keyboard action for moving the same item.

## Finish exactly once

| Call | Host action |
| --- | --- |
| `begin` | Filter eligible presses first. The default threshold of zero starts immediately. |
| `update` | Honor capture and optional mouse lock. Pass a locked delta only while the host has lock. |
| `end` | Apply any pending sample before handling release and the final position. |
| `cancel` or `escape` | Discard the draft on a canceled end. Escape requires an active drag and opt-in. |
| `stop` | Release resources and silently discard pending motion when tearing down. |

A release below the activation threshold can emit `End`. Commit only if the drag started. Click suppression has its own three-unit threshold. Apply `SuppressClick` only to the associated pointer interaction.
