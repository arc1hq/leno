`Format::time` has AM and PM, and `Format::time_24` counts hours to 23. People can type A or P from any part.

```rust
use leno_rune_ui::{TimeInput, theme, time_input::{Event, Format, Model, Time, Value}};
use rune::El;

struct Reminder {
    at: Model,
    saved: Option<Time>,
}

fn at(reminder: &Reminder, opens: Time, closes: Time) -> El {
    TimeInput::new("at", "Remind me at")
        .min(opens)
        .max(closes)
        .build(theme(false), &reminder.at, |s: &mut Reminder| &mut s.at,
            |s, event, _| {
                if let Event::Change(value) = event {
                    s.saved = value.and_then(Value::time);
                }
            })
        .max_w(248.0)
}

let [opens, closes] = [8, 18].map(|hour| Time::new(hour, 0, 0).unwrap());
let reminder = Reminder { at: Model::new(Format::time(), Some(opens.into())), saved: None };
let _ = at(&reminder, opens, closes);
```

Once focus leaves, a time past the limits shows an error.

### Seconds

```rust
use leno_rune_ui::time_input::{Format, Model};

let lap = Model::new(Format::time_24().with_seconds(), None);
```

`build_range` draws a start and an end in one box. Its end may be earlier than its start, as a night shift ends the next day.
