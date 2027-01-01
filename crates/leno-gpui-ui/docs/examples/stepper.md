People can go back to any step and forward to the next one. Check the current step before you accept.

```rust
use gpui::{Context, SharedString, Window, prelude::*};
use leno_gpui_ui::{Stepper, stepper::Step, theme};

struct Checkout {
    step: SharedString,
}

impl Render for Checkout {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let steps = [
            Step::new("cart", "Cart").description("3 items"),
            Step::new("address", "Address"),
            Step::new("payment", "Payment"),
        ];
        let go = cx.listener(|checkout, step: &SharedString, _, cx| {
            checkout.step = step.clone();
            cx.notify();
        });
        Stepper::new(theme(false), "checkout", "Checkout", steps)
            .build(self.step.clone(), go, window, cx)
    }
}
```

`vertical` stacks the steps, which suits a narrow place, and `linear(false)` lets people open them in any order. Pass `Mark::Failed` to `mark` for a step that needs attention.
