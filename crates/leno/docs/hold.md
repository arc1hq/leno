# Hold

Distinguish taps from long presses or repeat an action while a pointer or key stays down.

Reach for this when a long press does something other than a press, or when a held button should repeat, such as the arrows of a number field.

## Wait for a long press

Route a file tap to selection and a long press to details. Provide a visible details action for users who cannot sustain a press.

```rust
use leno::Ms;
use leno::behavior::hold::{Effect, Hold, Input, Source};

let mut press = Hold::default();
let source = Source::Key(' ');
let down = Input::Down { source, at: [0.0; 2] };
assert_eq!(press.on(down, Ms(100)), [Effect::Begin(source)]);
assert_eq!(press.wake_at(), Some(Ms(600)));
assert!(press.on(Input::Wake, Ms(599)).is_empty());
assert_eq!(press.on(Input::Wake, Ms(600)), [
    Effect::Hold { source, count: 1 },
]);
assert_eq!(press.on(Input::Up(source), Ms(700)), [
    Effect::End { source, count: 1, held: true, canceled: false },
]);
```

A short release inside emits `End` then `Click`. Firing `Hold` suppresses the click. Use `Source::Click` for independent accessibility activation and filter synthetic clicks from handled presses.

## Repeat up to a limit

Drive a number stepper from `Step` effects. Mouse and keyboard step immediately, then repeat after 400 ms at 60 ms intervals by default. Touch and pen defer their first step until a tap completes inside the target or a wake fires.

```rust
use leno::Ms;
use leno::behavior::hold::{Effect, Hold, Input, Pointer, Source};

use leno::pattern::slider::Steps;

let range = Steps::new(0.0, 10.0, 1.0);
let mut value = 8.0;
let mut repeat = Hold::repeat();
let source = Source::Pointer { kind: Pointer::Mouse, id: 9 };
let down = Input::Down { source, at: [8.0, 8.0] };
for (input, now) in [(down, Ms(0)), (Input::Wake, Ms(400))] {
    for effect in repeat.on(input, now) {
        if let Effect::Step { .. } = effect {
            value = range.by(value, 1);
            if !range.can_step(value, 1) {
                repeat.on(Input::StopRepeating, now);
            }
        }
    }
}
assert_eq!(value, 10.0);
assert_eq!(repeat.wake_at(), None);
assert_eq!(repeat.active(), Some(source));
repeat.on(Input::Up(source), Ms(450));
assert_eq!(repeat.active(), None);
```

`Step.count` is the number of steps emitted so far. Advance by one for each event. At the upper bound, `StopRepeating` cancels the timer while keeping the press active until release.

## Own the deadline

| Input or method | What to do |
| --- | --- |
| `on_checked` | Admit eligible key or pointer presses. A standalone click takes its own direct path. |
| `wake_at` | Schedule the next wake with the same monotonic clock. Replace or cancel the timer after each input. |
| `Move` | Supply the active pointer ID and whether it is inside. Moving outside pauses repeat steps. |
| `Cancel` | End the interaction on focus loss, Escape, scrolling or lost capture. |
| `Disabled(true)` | Cancel an active press and reject new ones until reenabled. |
| `Dispose` | Clear a press without sending a final event when the owner goes away. |

In hold mode, movement beyond `tolerance` before the first hold cancels the press. In repeat mode, even a delayed wake emits at most one step.
