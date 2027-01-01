# Span board

Everything between a surface of [spans](super) and the events of a renderer: what is under the pointer, which span the next key acts on, and what people hear. The app keeps the spans and may refuse a change.

## Move a span from the keyboard

A board holds one or more sheets. This one is a week of seven days in minutes, folded into seven columns.

```rust
use leno::behavior::{
    roving::Arrow,
    spans::{Options, Span, board::{Board, Effect, Key, Notice, Sheet}},
};

let mut week = vec![Span::new("deploy", "week", 1380., 1500.)];
let days = Options { max: 7. * 1440., step: 15., fold: 7, ..Options::default() };
let sheets = [Sheet::new(days, "week")];

let mut board = Board::default();
board.sync(&sheets, &week);
board.measure(0, [700., 1152.]);

// The deploy runs over midnight, so it has a piece on Monday and one on Tuesday.
assert_eq!(board.pieces(0).len(), 2);

board.enter(None);
board.key(Key::Space);
board.key(Key::Arrow { arrow: Arrow::Right, shift: false });
let effects = board.key(Key::Enter).unwrap_or_default();
let Some(Effect::Ask(change)) = effects.first() else { unreachable!() };
assert_eq!((change.span.start, change.span.end), (2820., 2940.));

// The app saves it, or returns an error that says why not.
week[0] = change.span.clone();
let heard = board.settle(Ok(()));
assert!(matches!(&heard[0], Effect::Say(Notice::Dropped, _)));
board.sync(&sheets, &week);
```

## Connect a renderer

1. Call `sync` with the sheets and the app's spans before every render.
2. Draw `pieces`. Their places are fractions of the sheet, so they need no measuring.
3. Report the size of each sheet with `measure`, and pointer positions in pixels from its top left corner.
4. Carry out the effects. For `Ask`, call the app and pass its answer to `settle`.

Let the element around the sheets keep the focus, and name the active piece as its active descendant. A drag belongs to the sheet, not to a piece: a piece goes away when its span leaves that part.

## Keys

| Key | Nothing held | Holding a span |
| --- | --- | --- |
| Arrow | Go to the nearest span in that direction. | Move it by a step, or to the next part or track. |
| Shift and Arrow | | Change its length. |
| Home, End | Go to the first or last span. | |
| Enter | Open the span. | Drop it. |
| Space | Pick the span up. | Drop it. |
| `New` | Hold a new span after the active one. | |
| Delete | Ask the app to remove the span. | Give up a new span. |
| Escape | | Put it back. |

Up and Down lead from one sheet to the next. A span that is locked can be reached and opened, but not changed.

## Move a span to another sheet

Set `shares` on the sheets that exchange spans. Up and Down then carry a held span over the edge between them, and a pointer does it with `drag_over`, which takes the sheet under the pointer. `over` says which sheet shows the held span. It keeps its length when it comes back before the drop, and the app gets one change with the new track.
