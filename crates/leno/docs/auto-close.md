# AutoClose

Pause a notice’s dismissal timer during hover, focus or other holds.

## Schedule one wake

Keep one `AutoClose` per notice. After each input, replace the scheduled wake with the absolute monotonic deadline from `wake_at()`, or cancel it on `None`.

```rust
use leno::Ms;
use leno::behavior::auto_close::{AutoClose, Effect, Input};

let mut notice = AutoClose::new();
notice.on(Input::Start { after: Ms(3000) }, Ms(500));
assert_eq!(notice.wake_at(), Some(Ms(3500)));
assert!(notice.on(Input::Wake, Ms(3499)).is_empty());
assert_eq!(notice.on(Input::Wake, Ms(3500)), [Effect::Close]);
assert!(notice.on(Input::Wake, Ms(3501)).is_empty());
```

Route `Effect::Close` to the notice owner. If it needs an exit transition, send `Hide` to a `Presence` model and let the renderer finish the animation before removing it.

## Pause for more than one reason

Hover and focus can overlap on an Undo button. Only the last release restarts the timer.

```rust
use leno::Ms;
use leno::behavior::auto_close::{AutoClose, Hold, Input};

let mut timer = AutoClose::new();
timer.on(Input::Start { after: Ms(2000) }, Ms(0));
timer.on(Input::Hold(Hold::Hover, true), Ms(750));
timer.on(Input::Hold(Hold::Focus, true), Ms(850));
timer.on(Input::Hold(Hold::Hover, false), Ms(1000));
assert!(timer.is_on() && timer.held());
assert_eq!(timer.wake_at(), None);

timer.on(Input::Hold(Hold::Focus, false), Ms(4000));
assert_eq!(timer.wake_at(), Some(Ms(5250)));
```

## Restart or cancel

A hold received at or past an undelivered deadline preserves the full interval. Starting while held also reserves the full interval. `Stop` cancels the countdown and leaves hold flags intact. Clear stale flags or create a new timer before reusing the model for another notice.

| Operation | Result |
| --- | --- |
| `Start { after }` | Replace the countdown, even if one is running. |
| `Hold(reason, on)` | Set one of `Hover`, `Focus`, `Window` or `Aside`. Repeated values do not stack. |
| `Stop` | Cancel without asking to close. |
| `Wake` | Emit `Close` once if a running timer is due. |
| `is_on()`, `held()` | Distinguish a paused countdown from a stopped one. |
