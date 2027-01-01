# Stepper

Show the steps of a task, and decide which of them people can go to.

## Build it from the application state

Make a `Stepper` for each render. Steps before the current one are done. Steps after it are upcoming.

```rust
use leno::pattern::stepper::{Status, Step, Stepper};

let steps = ["Cart", "Address", "Payment", "Review"].map(Step::new);
let stepper = Stepper::new(steps, &"Address");
let statuses: Vec<_> = (0..4)
    .filter_map(|at| Some(stepper.state(at)?.status))
    .collect();
assert_eq!(
    statuses,
    [Status::Done, Status::Current, Status::Upcoming, Status::Upcoming]
);
```

Use `Mark::Failed` for a step that needs attention. Use `Mark::Done` for one that was finished out of order.

## Take steps in order

People can go back to any step and forward to the next one. Later steps are `locked` until the ones before them are done or disabled. Call `linear(false)` to let people go anywhere.

```rust
use leno::pattern::stepper::{Mark, Step, Stepper};

let steps = ["Cart", "Address", "Payment"].map(Step::new);
let stepper = Stepper::new(steps.clone(), &"Cart");
assert_eq!(stepper.press(1), Some(&"Address"));
assert_eq!(stepper.press(2), None);

let [cart, address, payment] = steps;
let stepper = Stepper::new([cart, address.mark(Mark::Done), payment], &"Cart");
assert_eq!(stepper.press(2), Some(&"Payment"));
```

`press` only says where to go. Check the current step first, and stay there if it is not valid.

Keep a locked step focusable so people can learn what comes next. Skip a disabled one.

`state_text` describes a step in English. Use your own words for other languages.
