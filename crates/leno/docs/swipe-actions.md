# SwipeActions

Reveal row actions with a swipe and keep at most one tray open per list.

## Reveal an action

Share one `SwipeActions` model across rows. Measure each row and tray, passing zero width for absent trays. Start and end are logical sides. In left-to-right layouts, swiping right reveals the start tray.

```rust
use leno::Ms;
use leno::behavior::swipe_actions::{Motion, Row, Side, SwipeActions, Tray};

let row = Row {
    width: 240.0,
    start: Tray { width: 80.0, actions: 1 },
    ..Row::default()
};
let mut inbox = SwipeActions::default();
assert!(inbox.begin(12, row, [10.0, 0.0], Ms(0)));
assert_eq!(inbox.update([13.0, 1.0], Ms(10)), Motion::Waiting);
assert_eq!(inbox.update([60.0, 1.0], Ms(200)), Motion::Swiping);
assert!(!inbox.finish(Ms(500), false, |_, _| false));

assert_eq!(inbox.side(&12), Some(Side::Start));
assert_eq!(inbox.offset(&12, row), 80.0);
assert!(inbox.outside(None));
assert!(inbox.open().is_none());
```

Allow scrolling until motion resolves. `Motion::Scroll` abandons the press. On `Motion::Swiping`, capture the gesture and draw the offset. A slow release at half the tray width opens it. A recent flick can change the outcome.

A trackpad can drive the same gesture: add up its deltas and pass the sum as the position. When it does not report lifted fingers, call `finish` after `QUIET` without movement.

## Navigate without a swipe

Give the row a focus target and use the returned `Focus` value to move between it and the actual buttons. Pass the zero-based action index when handling a key on an action.

```rust
use leno::behavior::swipe_actions::{Focus, Key, Row, Side, SwipeActions, Tray};

let row = Row {
    width: 300.0, rtl: true,
    start: Tray { width: 100.0, actions: 2 },
    ..Row::default()
};
let mut rows = SwipeActions::default();
assert_eq!(rows.key(4, row, Key::Left, None), Some(Focus::Action(Side::Start, 0)));
assert_eq!(rows.key(4, row, Key::Left, Some(0)), Some(Focus::Action(Side::Start, 1)));
assert_eq!(rows.key(4, row, Key::Escape, Some(1)), Some(Focus::Row));
assert_eq!(rows.side(&4), None);
```

## Run an action on a long swipe

Set `row.full_swipe = Some(FULL_SWIPE)` to arm an action at 60% of the **row** width, or further when the tray itself is that wide. Show the armed state from `draft.full`. Supply a callback to `finish` that reports whether the action ran. On refusal, the tray settles normally. Cancellation skips the callback but can leave the tray open based on distance.

| Method | Responsibility |
| --- | --- |
| `show`, `close` | Reveal or dismiss a tray from another control. |
| `cycle` | Show each tray in turn from one button, then close. |
| `velocity` | Read the speed before `finish`, and settle the row with it. |
| `side`, `draft` | Read the settled side and any in-progress swipe separately. |
| `pressed` | Read the row under the hand, even before it moves. |
| `finish` | Return true only when the full-swipe action ran. Inspect `side` for the resulting tray state. |
| `cancel` | Put the row back where it was, such as on Escape. |
| `outside` | Supply the hit row key or `None` for an outside press. |
| `disable` | Forget an open tray or active press for a removed or disabled row. |

Keep hidden buttons out of keyboard navigation. A visible action menu can expose the same commands to users who cannot perform the gesture.
