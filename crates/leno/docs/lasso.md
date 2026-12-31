# Lasso

Preview a rectangular selection of canvas objects and commit it on release with host approval.

## Capture after movement

Start on empty space. Measure the surface origin, pointer and eligible item rectangles in one coordinate space. Each rectangle stores left, top, width and height.

```rust
use leno::behavior::lasso::{Effect, Input, Lasso};

let mut box_select = Lasso::default();
let cards = [
    ("A", [20., 35., 10., 10.]),
    ("B", [70., 35., 10., 10.]),
];
let origin = [10., 20.];
box_select.begin(7, origin, [50., 60.], cards, &["B"], true);
let drag = Input::Move { pointer: 7, at: [12., 24.] };
assert_eq!(box_select.on(drag), Effect::Capture(7));
assert_eq!(box_select.draft().unwrap().rect, [2., 4., 38., 36.]);
assert_eq!(box_select.on(Input::Up(7)), Effect::Select(vec!["B", "A"]));
```

Enable additive selection with the last argument to merge hits with the original keys without duplicates. The draft stays local to the surface in every drag direction. Edge contact alone does not select an item.

## Cancel or reject

Ignore a second pointer when `begin` returns false. On `Capture`, keep receiving movement outside the surface. Preserve clicks below the movement threshold.

```rust
use leno::behavior::lasso::{Effect, Input, Lasso};

let mut drag = Lasso::default();
let items = [(1, [5., 5., 20., 20.])];
drag.begin(3, [0.; 2], [0.; 2], items, &[], false);
drag.on(Input::Move { pointer: 3, at: [40.; 2] });
assert_eq!(drag.on(Input::Escape), Effect::Cancelled);
assert_eq!(drag.on(Input::Up(3)), Effect::Pass);
assert!(drag.draft().is_none());
```

The rectangles are a snapshot. If a viewport pans during the gesture, keep input in that snapshot’s space or cancel before taking fresh measurements.

## API reference

| API | Purpose |
| --- | --- |
| `begin` | Record the pointer, item geometry and starting selection. |
| `draft`, `touches` | Paint temporary bounds and key membership. |
| `on_if` | Approve the final keys or return `Rejected`. |
| `Effect::Select` | Replace the host selection, including an empty result. |
| `Effect::Click` | Let the host handle a release below threshold. |
