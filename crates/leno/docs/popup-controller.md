# PopupController

Coordinate popup visibility, focus, layer ownership and exit animations.

## Separate requests from confirmation

Set `Options::open` for host-controlled visibility. `latest()` includes pending requests when several gestures arrive in one tick.

```rust
use leno::{Ms, Reason};
use leno::behavior::popup_controller::{Input, Options, PopupController};

let mut menu = PopupController::<u8>::new(Options {
    open: Some(false),
    ..Options::default()
});
menu.on(Input::Toggle(Reason::TriggerPress), Ms(10));
assert!(menu.latest());
assert!(!menu.is_open());

menu.on(Input::Sync(true), Ms(11));
assert!(menu.is_open());
menu.on(Input::Toggle(Reason::TriggerPress), Ms(12));
menu.on(Input::EndTick, Ms(12));
assert!(menu.latest());
```

Forward `Effect::Requested` to the owner and confirm visibility with `Sync`. `EndTick` clears pending overrides. Wait for an explicit focus effect before moving focus.

## Cancel a delayed open

Forward Escape and explicit close even when `is_open()` is false to cancel pending hover or focus delays. Refresh the timer after each input. Canceled wakes are harmless.

```rust
use leno::Ms;
use leno::behavior::popup_controller::{
    Input, Interaction, Options, PopupController, Preset, Source, Trigger,
};

let mut card = PopupController::<u8>::new(Options {
    preset: Preset::HoverCard,
    ..Options::default()
});
card.register(Trigger { key: 4, payload: None, disabled: false });
card.on(Input::Interact(Interaction::FocusTrigger(4, Source::Keyboard)), Ms(0));
let deadline = card.wake_at().unwrap();
card.on(Input::Interact(Interaction::Escape), Ms(20));
assert_eq!(card.wake_at(), None);
card.on(Input::Wake, deadline);
assert!(!card.is_open());
```

## Place against measured bounds

Measure the trigger, surface and viewport in one coordinate space. Here a collision near the bottom flips the panel above its anchor.

```rust
use leno::Side;
use leno::behavior::popup_controller::geometry::Position;

let anchor = [24., 320., 90., 32.];
let placement = Position::default().place(
    anchor, [180., 112.], [0., 0., 400., 360.],
);
assert_eq!(placement.side, Side::Top);
assert_eq!(placement.rect, [24., 204., 180., 112.]);
```

Use the resolved side and origin when animating. Recompute on resize, scroll or `Effect::Reposition`. The controller’s `place` method also considers its preset and any explicit anchor.

## Finish the right exit

Release the layer when requested but retain the closing surface for its exit transition. Report completion with the original token and part, including late events from replaced transitions.

| Signal | Action |
| --- | --- |
| `Effect::Layer`, `ReleaseLayer` | Update host stacking and input routing. |
| `Effect::Animate`, `Cancel` | Start or interrupt the matching transition. |
| `wake_at` | Schedule the next wake, replacing a stale deadline. |
| `Effect::Settled` | Resolve the close result for that session. |
| `Effect::Complete` | Observe completed entry or exit. |

Test reopening during exit, dismissal before a delayed hover opens, and focus return after the original trigger is removed. The Popup guide covers sharing payloads between multiple triggers.
