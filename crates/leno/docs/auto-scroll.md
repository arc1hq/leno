# AutoScroll

Scroll nested containers during a drag when the pointer nears an edge.

## Scroll while the pointer rests

At 12 units from the bottom edge, a 24-unit band and speed of 12 produce a six-unit step. Only four units remain on the next frame.

```rust
use leno::behavior::auto_scroll::{AutoScroll, Inset, Scroller};

let mut list = Scroller {
    key: "inbox", parent: None,
    bounds: [0.0, 0.0, 180.0, 240.0],
    inset: Inset::default(),
    offset: [0.0, 90.0], limit: [0.0, 100.0],
};
let mut scroll = AutoScroll::default();
scroll.edge = 24.0;
scroll.speed = 12.0;
scroll.update([90.0, 228.0]);

let first = scroll.tick(Some(&"inbox"), std::slice::from_ref(&list));
assert_eq!(first[0].by, [0.0, 6.0]);
list.offset[1] += first[0].by[1];
let second = scroll.tick(Some(&"inbox"), &[list]);
assert_eq!(second[0].by, [0.0, 4.0]);
assert_eq!(second[0].since_start, [0.0, 10.0]);
```

Apply `by` to the scroller and remeasure before the next tick. For a drag anchor in content coordinates, use `since_start` as a cumulative offset. Adding it every frame double-counts earlier movement.

## Split motion across containers

A board can scroll horizontally while one column scrolls vertically. The nearest scroller that moves on an axis consumes that axis for this tick. Once it reaches its limit, the parent can take over on the next tick.

```rust
use leno::behavior::auto_scroll::{AutoScroll, Inset, Scroller};

let board = Scroller {
    key: 1, parent: None, bounds: [0.0, 0.0, 300.0, 300.0],
    inset: Inset::default(), offset: [0.0; 2], limit: [400.0, 0.0],
};
let column = Scroller {
    key: 2, parent: Some(1), limit: [0.0, 600.0], ..board.clone()
};
let mut scroll = AutoScroll::default();
scroll.update([300.0, 300.0]);
let steps = scroll.tick(Some(&2), &[column, board]);
assert_eq!((steps[0].key, steps[0].by), (2, [0.0, 18.0]));
assert_eq!((steps[1].key, steps[1].by), (1, [18.0, 0.0]));
```

## Integrate with a drag

| API | Host responsibility |
| --- | --- |
| `update` | Pass a pointer position in the same space as the scroller bounds. |
| `Scroller::inset` | Exclude sticky headers and fixed rails from the active area. |
| `tick` | Hit test beneath the drag preview, apply scroll effects and refresh the drop target. |
| `stop` | Clear the pointer, remembered target and travel totals on every release or cancellation. |

Speed is per tick. The edge band is capped at a third of the usable dimension. A missing hit can keep the previous scroller active when a pointer leaves the window, so explicitly call `stop` when the gesture ends.

Without a pointer, `reveal` gives the offset that brings something into view, such as what the keyboard moved.

```rust
use leno::behavior::auto_scroll::reveal;

assert_eq!(reveal(0.0, 200.0, [260.0, 300.0]), 100.0);
assert_eq!(reveal(100.0, 200.0, [150.0, 190.0]), 100.0);
```
