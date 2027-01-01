# Spans

Move, resize or draw time intervals on measured tracks using domain units.

## Move one interval

Each vertical track represents a day in minutes after midnight. Down shifts both endpoints by 15 minutes.

```rust
use leno::behavior::roving::Arrow;
use leno::behavior::spans::{Input, Options, Span, Spans, Track};

let tracks = [Track { id: "fri", bounds: [0., 0., 100., 720.] }];
let mut events = Spans::new(
    vec![Span::new("lunch", "fri", 720., 750.)],
    Options { max: 1440., step: 15., ..Options::default() },
);
events.on(Input::Arrow {
    id: "lunch", arrow: Arrow::Down, shift: false,
}, &tracks);
assert_eq!(events.spans()[0].start, 735.);
assert_eq!(events.spans()[0].end, 765.);
```

Supply tracks in visual order. Use Shift with an arrow along the axis to adjust duration. Keep a stable element key while moving to another track so the host can preserve capture and focus.

## Allocate overlapping lanes

Group overlapping intervals per track with `stack_spans`. Adjacent events that share an endpoint can use the same lane. Assign span IDs unique across tracks.

```rust
use leno::behavior::spans::{Span, is_span_free, stack_spans};

let items = [
    Span::new("a", "desk", 0., 20.),
    Span::new("b", "desk", 10., 30.),
    Span::new("c", "desk", 30., 45.),
];
let lanes = stack_spans(&items);
assert_eq!(lanes["a"].lanes, 2);
assert_eq!(lanes["c"].lanes, 1);
assert!(is_span_free(&items, &items[2]));
```

For an exclusive resource, set `overlap` to false. When overlaps are allowed, pass the lane to `Options::layout` and scale the resulting fractions by the measured track.

## Cut a long track into columns

Set `fold` to draw one long track as equal parts beside each other, such as a week as seven days. A span that runs over the end of a part stays one span, and `Options::pieces` gives a rectangle for each part it touches. Dragging either piece moves the whole span.

```rust
use leno::behavior::spans::{Options, Span, Track};

let week = Options { max: 7. * 1440., step: 15., fold: 7, ..Options::default() };
let track = Track { id: "week", bounds: [0., 0., 700., 1440.] };
let deploy = Span::new("deploy", "week", 1380., 1500.);
let pieces = week.pieces(&[track], &[deploy], 0.);
assert_eq!(pieces[0].rect, [0., 1380., 100., 60.]);
assert_eq!(pieces[1].rect, [100., 0., 100., 60.]);
```

Pieces that overlap nothing fill their part. Set `lanes` to give every part at least that many lanes, so that all pieces in a row are as tall.

With `overhang`, a span can start before the range or end after it.

## Save a change

For owner approval, use `on_with`. Return `Decision::Apply` immediately, `Reject` for a conflict or `Await` for external data. Confirm via `sync` and schedule the requested wake so abandoned edits can settle.

| API | Use |
| --- | --- |
| `spans_on` | Find intervals for a track. |
| `Input::Draw` | Start a new interval from empty space. |
| `Input::Grab` | Move the body or resize the selected edge. |
| `Input::PickUp`, `Input::Place` | Carry a span, or a new one, from the keyboard. |
| `action` | Style a pending operation using its stable ID. |
| `Effect::message` | Format a change announcement with a meaningful label. |

[`board`](crate::behavior::spans::board) adds hit testing, arrow navigation and announcements on top, for a renderer binding.

Test an edit at each track boundary, a rejected overlap and the arrival of external values during a drag.
