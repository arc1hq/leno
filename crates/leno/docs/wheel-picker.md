# Wheel picker

Turn a wheel of options, such as hours and minutes, where the one at the center is selected.

## Draw and turn the wheel

Tell the picker how high an option is and how many are in view. Draw the `visible` options at their offsets from the center. Each offset counts options, so multiply it by the height.

```rust
use leno::Ms;
use leno::behavior::wheel_picker::{Effect, Input, WheelPicker};

let mut hours = WheelPicker::new(24, 9).looping(true);
hours.measure(32.0, 5);
let shown: Vec<_> = hours.visible().map(|option| option.index).collect();
assert_eq!(shown, [7, 8, 9, 10, 11]);

hours.on(Input::Down { at: 0.0 }, Ms(0));
let passed = hours.on(Input::Move { at: -64.0 }, Ms(300));
assert_eq!(passed, [Effect::Select(11)]);
assert_eq!(hours.visible().nth(2).unwrap().index, 11);
```

Measure pointer positions along the wheel **from its center**. Then a press without a drag picks the option under the pointer, and you need no hit test. For a horizontal wheel in right-to-left text, negate them.

## Let it settle

After a release the wheel turns by itself. While `moving`, request frames and send `Tick`. A flick coasts on, slows down evenly and stops on an enabled option.

```rust
use leno::Ms;
use leno::behavior::roving::Nav;
use leno::behavior::wheel_picker::{Effect, Input, WheelPicker};

let mut minutes = WheelPicker::new(60, 0);
assert_eq!(minutes.on(Input::Key(Nav::Next), Ms(0)), [Effect::Select(1)]);
let mut now = Ms(0);
let mut effects = vec![];
while minutes.moving() {
    now = now.after(Ms(16));
    effects.extend(minutes.on(Input::Tick, now));
}
assert_eq!(effects, [Effect::Commit(1)]);
```

Update the value on `Select`, and save or announce it on `Commit`. A wheel under a hand selects each option it passes. With reduced motion, call `set_animated(false)`.

A renderer with its own springs needs no `Tick`. Draw the options `on_the_way` once, and move them with a critically damped spring that has the `to`, `speed` and `response` of `turn`.

## Route every input

| Input | When |
| --- | --- |
| `Wheel` | A trackpad or smooth wheel scrolls, in points. Send `Tick` at `wake_at` to settle after the last one. |
| `Step` | A mouse wheel turns by a notch. |
| `Key` | `Next` and `Previous` for the arrows along the wheel, also `First`, `Last`, `PageUp` and `PageDown`. Disabled options are skipped. |
| `Pick` | An accessibility action or typeahead names an option. |
| `Cancel` | Escape during a drag or a scroll. The option from before it returns. |

`Typed` finds the option for a typed character. A 9 finds “09”, and so does 0 followed by 9.

```rust
use leno::Ms;
use leno::behavior::wheel_picker::Typed;

let labels = ["00", "03", "06", "09"].map(Some);
assert_eq!(Typed::default().key('9', Ms(0), &labels, Some(0)), Some(3));
```

Pass pointer moves from anywhere in the window while the wheel is pressed.

## Keep the value in the app

Call `set` with the app’s value on each render. It turns the wheel there unless a hand is on it. To refuse an option, use `on_if`, and the wheel turns back to the selected one. `set_options` changes the count or the disabled options, and returns the new option if the selected one is gone, such as day 31 in a shorter month.

A looping wheel needs more options than it shows. With fewer, it has ends, so that no option appears twice. All options have the same height.

Give the wheel the role of a list with one selected option, or of a slider with the option as its text. Test a flick, a catch in mid-turn, disabled options and the ends.
