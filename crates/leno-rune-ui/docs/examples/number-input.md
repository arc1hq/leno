Give the `Model` and the control the same `Number`. The model updates itself, and the handler hears of each settled value once.

```rust
use leno_rune_ui::{NumberInput, number_input::{Event, Model, Number}, theme};
use rune::El;

const GUESTS: Number = Number::new().range(1.0, 12.0);

struct Booking {
    guests: Model,
    saved: Option<f64>,
}

impl Default for Booking {
    fn default() -> Self {
        Self { guests: Model::new(Some(2.0), GUESTS), saved: Some(2.0) }
    }
}

fn guests(booking: &Booking) -> El {
    NumberInput::new("guests", "Guests")
        .number(GUESTS)
        .build(theme(false), &booking.guests, |s: &mut Booking| &mut s.guests,
            |s, event, _| {
                if let Event::Change(value) = event {
                    s.saved = value;
                }
            })
        .max_w(248.0)
}

let _ = guests(&Booking::default());
```

### Money

`grouped` adds separators and `decimals` fixes the digits after the point. An empty field has no value.

```rust
use leno_rune_ui::number_input::{Model, Number};

let budget = Number::new().range(0.0, f64::INFINITY).step(50.0).decimals(2).grouped();
let model = Model::new(Some(1250.0), budget);
assert_eq!(model.edit().text, "1,250.00");
```
