# Swipe

Use pointer or trackpad motion to decide whether a drawer or notice dismisses on release.

## Follow a drawer handle

Choose allowed physical directions. Set `extent` to the drawer’s travel distance. The threshold is half that distance with a ten-unit minimum.

```rust
use leno::Ms;
use leno::behavior::swipe::{Direction, Input, Release, Swipe};

let mut drawer = Swipe::new(&[Direction::Down]).extent(240.0);
drawer.on(Input::Down { now: Ms(0) });
drawer.on(Input::Move { dx: 2.0, dy: 60.0, now: Ms(300) });
assert_eq!(drawer.offset(), [0.0, 60.0]);
assert_eq!(drawer.progress(), 0.25);

drawer.on(Input::Move { dx: 4.0, dy: 180.0, now: Ms(600) });
assert_eq!(drawer.offset(), [0.0, 180.0]);
let release = drawer.on(Input::Up { now: Ms(900) });
assert!(matches!(release, Some(Release::Dismissed(Direction::Down, _))));
assert_eq!(drawer.offset(), [0.0; 2]);
```

For pointer moves, subtract the press origin from the current position to get **total displacement**. The first decisive motion locks the axis. Disallowed directions on that axis meet resistance. Cross-axis gestures stay with the surrounding scroller.

## Recover a missing trackpad end

Trackpad events use **incremental deltas**. Supply the phase from the host and schedule the fallback deadline in case the platform loses the final event.

```rust
use leno::Ms;
use leno::behavior::swipe::{Direction, Input, Release, Swipe, Wheel};

let mut toast = Swipe::new(&[Direction::Right]);
for (phase, dx, now) in [(Wheel::Began, 5.0, Ms(0)), (Wheel::Moved, 7.0, Ms(30))] {
    toast.on(Input::Wheel { dx, dy: 0.0, phase, now });
}
assert_eq!(toast.offset(), [12.0, 0.0]);
let now = toast.wake_at().unwrap();
assert_eq!(toast.on(Input::Wake { now }), Some(Release::Back));
assert_eq!(toast.wake_at(), None);
```

## Settle on release

| API | Meaning |
| --- | --- |
| `taking` | A swipe owns the active axis. |
| `offset`, `progress` | Transient translation and normalized progress. Set an extent to get progress. |
| `threshold` | Override the required distance. Set it after `extent` for a custom threshold. |
| `Release::Dismissed` | Ask the owner to close the surface. Use the returned travel and speed for the exit. |
| `Release::Back` | Return to rest. Canceling an active swipe also produces this result. |

A fast flick can dismiss before the threshold. Test immediate and delayed releases. Respect reduced motion and provide a separate close button. Use `SwipeActions` for trays that leave the row visible. For a drawer that rests at several heights, use `SnapDrag`, which takes the same inputs.
