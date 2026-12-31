# The host contract

The host translates events into inputs, applies effects, measures layout and renders the model.

## Inputs and effects

Keep models in app state. Process each input once and apply its effects before rendering. Events within one frame must see earlier changes.

| Operation | What comes back |
| --- | --- |
| `Disclosure::on` | A flag indicating a state change |
| `Popup::ask_open` | An optional proposal that still needs approval |
| `Selection::toggle` | The selection changes in place |
| `RovingFocus::keydown` | An optional move that can request focus or reveal |
| `AutoClose::on` | Effects for the host to perform in order |

## Own the clock

Use one monotonic clock in milliseconds. After each input, schedule the reported deadline, replace any changed wake or cancel it if the deadline disappears.

This test advances a hover-paused timer without sleeping.

```rust
use leno::Ms;
use leno::behavior::auto_close::{AutoClose, Effect, Hold, Input};

let mut timer = AutoClose::new();
timer.on(Input::Start { after: Ms(500) }, Ms(0));
assert_eq!(timer.wake_at(), Some(Ms(500)));

timer.on(Input::Hold(Hold::Hover, true), Ms(200));
assert_eq!(timer.wake_at(), None);
timer.on(Input::Hold(Hold::Hover, false), Ms(900));
assert_eq!(timer.wake_at(), Some(Ms(1200)));
assert_eq!(timer.on(Input::Wake, Ms(1200)), [Effect::Close]);
```

## Keep identity stable

Keep logical keys stable across filtering, sorting and rendering. Track live handles separately. Reveal virtual rows before binding and focusing them. Cancel pending focus requests if focus moves elsewhere.

## Measure in one space

Use one coordinate space for pointer positions, trigger bounds and clipping rectangles. `Point` is `[x, y]` and `Rect` is `[x, y, width, height]`. Remeasure after scrolling, zooming or resizing. Convert device scale at the renderer boundary.

## Connect accessibility

The host gives elements roles, names, relationships and keyboard affordances. Derive attributes such as expanded and checked from the same state that draws the control. Announce committed changes once. Test keyboard focus, pointer cancellation, disabled controls and input method composition through the real adapter.
