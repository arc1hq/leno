# Viewport

Pan and zoom a canvas while keeping object positions in world coordinates.

## Keep a point under the cursor

Measure the surface in screen units, accounting for toolbars, gutters and scrolling ancestors. Anchored zoom keeps the same world point under the supplied screen position.

```rust
use leno::behavior::viewport::{Input, Viewport};

let mut view = Viewport::new([40., 20., 640., 360.]);
assert!(view.set_limits(0.5, 4.0));
let cursor = [140., 100.];
let pin = view.to_canvas(cursor);
view.on(Input::ZoomTo { zoom: 2., at: Some(cursor) });
assert_eq!(view.to_screen(pin), cursor);
assert_eq!(view.visible(), [50., 40., 320., 180.]);
```

Use `visible()` to cull offscreen objects. Pass screen rectangles to `Lasso` or `Connect`. Convert measured rectangles back to world space with `rect_of`.

## Fit the drawing

Fit uses world bounds and screen padding. Reserve extra space for a floating inspector with asymmetric padding. Cap the zoom so a single small item stays readable.

```rust
use leno::behavior::viewport::{Fit, Input, Padding, Viewport};

let mut view = Viewport::new([0., 0., 500., 300.]);
let fit = Fit { padding: Padding::all(50.), max_zoom: 3. };
view.on(Input::Fit([0., 0., 200., 100.], fit));
assert_eq!(view.transform().zoom, 2.);
assert_eq!(view.to_screen([100., 50.]), [250., 150.]);
```

## Route gestures

Send `Input::Magnify` for a pinch that the system recognized, such as on a trackpad, and pointers for one that it did not. `Input::Arrow` pans by a step or by most of the surface.

Keep pointer IDs stable through release or cancellation. Report presses on objects so item drags can take priority. After a pinch, forward the remaining finger. Preserve wheel units and indicate zoom intent.

For keyboard zoom, use `Change::announce_percent` to announce the resulting percentage. Leave `Effect::Pass` to the surrounding view. Recompute surface bounds after a layout change, including a move without a resize.

## API reference

| API | Use |
| --- | --- |
| `set_limits` | Supply finite positive limits in ascending order. Invalid input returns false. |
| `set_surface` | Rebase gesture tracking against current screen bounds. |
| `Input::Reveal` | Bring a world rectangle into view with padding. |
| `held` | Tell whether a pointer holds the view, even before it moved. |
| `on_if` | Check a proposed transform before accepting it. |
| `transform` | Read the zoom and translated offset for drawing. |
