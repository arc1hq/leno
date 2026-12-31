# Presence

Schedule delayed entry, minimum visibility and animated removal for transient views.

## Suppress brief appearances

Cancel pending entry if work finishes early. Schedule one wake per deadline without a frame loop.

```rust
use leno::Ms;
use leno::behavior::presence::{Effect, Input, Presence, Timing};

let mut spinner = Presence::new(Timing {
    delay: Ms(150),
    at_least: Ms(300),
    grace: Ms(80),
    exit: Ms(100),
    ..Timing::default()
});
spinner.on(Input::Show, Ms(0));
assert!(spinner.coming());
spinner.on(Input::Hide, Ms(90));
assert_eq!(spinner.wake_at(), None);
assert!(!spinner.mounted());

spinner.on(Input::Show, Ms(200));
assert_eq!(spinner.on(Input::Wake, Ms(350)), [Effect::Entered]);
spinner.on(Input::Hide, Ms(400));
assert_eq!(spinner.wake_at(), Some(Ms(650)));
assert_eq!(spinner.on(Input::Wake, Ms(650)), [Effect::Leaving]);
assert!(spinner.mounted() && !spinner.shown());
assert_eq!(spinner.on(Input::Wake, Ms(750)), [Effect::Gone]);
```

Exit starts on the wake for the later of two deadlines. Here minimum visibility ends at 350 + 300 ms and the grace period after `Hide` ends at 400 + 80 ms. The wake is due at 650 ms.

## Reverse an exit

On `Leaving`, remove the view from keyboard navigation and hit testing while drawing its exit. If a new `Show` arrives during exit, resume from the current visual state. Unmount only on `Gone`.

```rust
use leno::Ms;
use leno::behavior::presence::{Effect, Input, Presence, Timing};

let mut panel = Presence::new(Timing {
    exit: Ms(120),
    ..Timing::default()
});
panel.on(Input::Show, Ms(0));
assert_eq!(panel.on(Input::Hide, Ms(40)), [Effect::Leaving]);
assert_eq!(panel.on(Input::Show, Ms(75)), [Effect::Entered]);
assert!(panel.on(Input::Wake, Ms(160)).is_empty());
assert!(panel.shown());
```

## Match the renderer

Match `exit` to the host animation duration. For reduced motion, a zero exit emits `Leaving` then `Gone` in the same call after any minimum or grace period.

| API | Meaning |
| --- | --- |
| `Show`, `ShowNow` | Request entry or bypass the opening delay. |
| `Hide` | Cancel a pending entry or schedule departure. |
| `Timing::linger` | Optional automatic hide countdown while shown. |
| `Hold(reason, on)` | Pause or resume the internal `AutoClose` countdown. An explicit hide still works. |
| `shown()`, `mounted()` | A leaving view stays mounted after it stops being shown. |
| `retime` | Change timing for future decisions. Existing deadlines keep their scheduled times. |
