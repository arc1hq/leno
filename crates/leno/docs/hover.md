# Hover

Open a panel on pointer rest and keep it open across the gap to its contents.

## Wait for a resting pointer

Send hover-capable pointer events to `Hover` and touch taps to the press handler. `Seen` describes the visible state. On `Open`, ask the owner to open with `Reason::TriggerHover`.

```rust
use leno::Ms;
use leno::behavior::hover::{Delays, Effect, Hover, Input, Part, Seen};

let mut hint = Hover::new(Delays { open: Ms(300), close: Ms(100) });
let hidden = Seen::default();
hint.on(Input::Move([10., 8.]), Ms(0), hidden);
hint.on(Input::Enter(Part::Trigger), Ms(0), hidden);

hint.on(Input::Move([11., 8.]), Ms(100), hidden);
assert_eq!(hint.wake_at(), Some(Ms(300)));
hint.on(Input::Move([19., 8.]), Ms(180), hidden);
assert_eq!(hint.wake_at(), Some(Ms(480)));
assert!(hint.on(Input::Wake, Ms(300), hidden).is_empty());
assert_eq!(hint.on(Input::Wake, Ms(480), hidden), [Effect::Open]);
```

Movement under two points preserves the rest deadline. Larger moves restart it. Leaving the trigger cancels a pending open. Recheck `wake_at()` after each input and deliver `Wake` on the same clock.

## Cross a gap safely

Enable `safe()` for an interactive card. Measure both rectangles in one coordinate space and supply the actual side after placement. Keep forwarding window pointer moves while `tracking()` returns true, even outside the trigger.

```rust
use leno::{Ms, Reason, Side};
use leno::behavior::hover::{Delays, Effect, Hover, Input, Part, Seen};

let mut card = Hover::new(Delays::default()).safe();
let shown = Seen {
    open: true,
    reason: Reason::TriggerHover,
    side: Side::Bottom,
    trigger: [20., 0., 40., 24.],
    popup: [0., 32., 100., 80.],
    ..Seen::default()
};
card.on(Input::Enter(Part::Trigger), Ms(0), shown);
card.on(Input::Move([40., 23.]), Ms(5), shown);
card.on(Input::Leave(Part::Trigger), Ms(6), shown);
assert!(card.tracking());
assert!(card.on(Input::Move([40., 28.]), Ms(10), shown).is_empty());
card.on(Input::Enter(Part::Popup), Ms(15), shown);
assert!(!card.tracking());
assert!(card.over());

card.closed();
assert!(!card.over());
assert_eq!(card.wake_at(), None);
assert_eq!(
    card.on(Input::Enter(Part::Trigger), Ms(20), Seen::default()),
    [Effect::Open]
);
```

## Coordinate other ways to open

Pass the current opening reason on every input. Leaving both parts can close a hover-opened popup. A panel opened by pressing its trigger stays open. Feed `patient(now)` to `Popup::ask_press` when a quick follow-up press should keep the panel open.

Call `closed()` on external dismissal, including Escape. It clears deadlines, samples and entry flags while preserving delays and safe crossing settings.

| API | Use |
| --- | --- |
| `Hover::new(delays)`, `set_delays` | Set opening and closing intervals for future scheduling. |
| `safe()` | Consider pointer direction and the space between the two parts. |
| `Seen::instant` | Skip the opening delay, for example when switching grouped hints. |
| `over()`, `tracking()` | Distinguish a pointer over a part from one crossing the gap. |
| `wake_at()` | Schedule the earliest rest, close or crossing deadline. |
