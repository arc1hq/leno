# Snap points

Let a drawer rest at several heights, and decide where a drag, a flick or a key takes it.

## Measure the stops

Write snap points as a share of the available space, a size in points, or the size of the content. Measure them again when the window, the keyboard area or the content changes.

```rust
use leno::behavior::snap_points::{Room, SnapPoint, Stops};

let points = [SnapPoint::Points(120.0), SnapPoint::Fraction(0.5), SnapPoint::Content];
let stops = Stops::measure(&points, Room { available: 800.0, content: 640.0, limit: 740.0 });
let sizes: Vec<_> = stops.iter().map(|stop| stop.extent).collect();
assert_eq!(sizes, [120.0, 400.0, 640.0]);
assert_eq!(stops.find(SnapPoint::Fraction(0.5)), Some(1));
```

No stop is larger than `limit`. Make it a little less than the available space to keep some of the page in view, and no more than `content` if the panel should not outgrow its content. Snap points that come out at the same size share one stop, so there are no dead stops. Keep the chosen `SnapPoint` in the app rather than its index, and look it up with `find` after each measurement. If it is gone, go to the `nearest` stop.

`shade` says how dark the backdrop is at a size. Pass it the largest stop that leaves the page usable, and the page stays clear up to there.

## Follow a drag

Start a `SnapDrag` with the size that shows right now, also in the middle of an animation. It takes the same inputs as `Swipe`. Draw `extent` while `taking`, and settle on release.

```rust
use leno::{Ms, Side};
use leno::behavior::snap_points::{Landing, Room, SnapDrag, SnapPoint, Stops};
use leno::behavior::swipe::Input;

let points = [SnapPoint::Points(300.0), SnapPoint::Points(600.0)];
let stops = Stops::measure(&points, Room { available: 800.0, content: 800.0, limit: 800.0 });
let mut drag = SnapDrag::new(Side::Bottom, stops, 300.0);
drag.on(Input::Down { now: Ms(0) });
drag.on(Input::Move { dx: 0.0, dy: -60.0, now: Ms(50) });
assert_eq!(drag.extent(), 360.0);

let release = drag.on(Input::Up { now: Ms(50) }).unwrap();
assert_eq!(release.landing, Landing::Stop(1));
assert!(release.speed > 0.0);
```

Start the spring from `extent` with `speed`, which is in points per second and positive while the panel grows. Past the largest stop the panel resists and stretches by at most `BAND`.

| Landing | What to do |
| --- | --- |
| `Stop` | Settle there and tell the app which snap point it is. |
| `Close` | Ask the app to close. If it refuses, settle on the stop from before. |
| `Refused` | Only with `closable(false)`. Settle on the smallest stop, and say why the panel stays if that helps. |
| `Stay` | A press, a cancel or a drag across. Go on to where the panel was heading. |

If the trackpad loses its last event, send `Input::Wake` at `wake_at`. With `Fling { skips: false, .. }` a flick moves by one stop only.

## Step with keys

Make the handle a button. A press cycles through the stops, and arrows move by one. An arrow away from the edge makes the panel larger. Escape closes it.

```rust
use leno::Side;
use leno::behavior::roving::{Arrow, Key};
use leno::behavior::snap_points::{Room, SnapPoint, Step, Stops};

let points = [SnapPoint::Fraction(0.5), SnapPoint::Fraction(1.0)];
let stops = Stops::measure(&points, Room { available: 800.0, content: 800.0, limit: 800.0 });
let step = Step::from_key(Key::Arrow(Arrow::Up), Side::Bottom).unwrap();
assert_eq!(stops.step(0, step), Some(1));
assert_eq!(stops.step(1, Step::Cycle), Some(0));
```

Name the handle after the panel and give the current size as its value. With reduced motion, jump to the stop. `Swipe` alone is enough for a panel that is only open or closed.
