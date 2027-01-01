People can go back to any step and forward to the next one. Check the current step before you accept.

```rust
use leno_rune_ui::{Stepper, stepper::Step, theme};
use rune::El;

struct Checkout {
    step: String,
}

fn steps(checkout: &Checkout) -> El {
    let steps = [
        Step::new("cart", "Cart").description("3 items"),
        Step::new("address", "Address"),
        Step::new("payment", "Payment"),
    ];
    Stepper::new(theme(false), "checkout", "Checkout", &steps)
        .build(&checkout.step, |s: &mut Checkout, step, _| s.step = step.into())
}

let _ = steps(&Checkout { step: "address".into() });
```

`vertical` stacks the steps, which suits a narrow place, and `linear(false)` lets people open them in any order. Pass `Mark::Failed` to `mark` for a step that needs attention.
