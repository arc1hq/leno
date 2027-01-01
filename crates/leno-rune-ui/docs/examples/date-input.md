The model holds the value and its `Format`, and updates itself. The handler hears of a change once a part is full, left or stepped. Pass today's date on every render: an empty part starts from it.

```rust
use leno_rune_ui::{DateInput, date_input::{Date, Event, Format, Model}, theme};
use rune::El;

struct Invoice {
    due: Model,
    today: Date,
    saved: Option<Date>,
}

fn due(invoice: &Invoice) -> El {
    DateInput::new("due", "Due", invoice.today)
        .min(invoice.today)
        .clear("due-clear", "Clear due date")
        .build(theme(false), &invoice.due, |s: &mut Invoice| &mut s.due,
            |s, event, _| {
                if let Event::Change(value) = event {
                    s.saved = value.and_then(|value| value.date());
                }
            })
        .max_w(248.0)
}

let today = Date::new(2026, 10, 16).unwrap();
let due = due(&Invoice { due: Model::new(Format::date(), None), today, saved: None });
```

People can type a date past the limits. Once focus leaves, the field says what is wrong, such as "Enter 10/16/2026 or later." `explain` words these errors, and an `error` of your own comes first. An unfinished date has no value.

Paste fills the whole field. In a range, a pasted pair such as "Nov 2 – Nov 5, 2026" fills both ends. Text that is not a date changes nothing, and the field says so until the next key.

### Formats

`Format::date` is `MM/dd/yyyy` and `Format::iso_date` is `yyyy-MM-dd`. `Format::new` reads the pattern of any language. `Format::date_time` and every pattern with an hour add a time to the same field.

```rust
use leno_rune_ui::date_input::{Date, Format, Model};

let german = Format::new("dd.MM.yyyy").unwrap();
let meeting = Format::new("dd/MM/yyyy, HH:mm").unwrap();
let log = Format::date_time().with_seconds();
let model = Model::new(german, Date::new(2026, 11, 2).map(Into::into));
```

Give `names` the words of the same language. They hold the placeholders, AM and PM, and what a screen reader says.

### Range

`build_range` draws a start and an end in one box. Typing and the arrow keys go from one to the other, and the end cannot come before the start.

```rust
use leno_rune_ui::{DateInput, date_input::{Date, End, Model}, theme};
use rune::El;

struct Trip {
    start: Model,
    end: Model,
}

fn stay(trip: &Trip, today: Date) -> El {
    DateInput::new("stay", "Stay", today)
        .ends("Arrival", "Departure")
        .build_range(theme(false), &trip.start, &trip.end,
            |s: &mut Trip, end| match end {
                End::Start => &mut s.start,
                End::End => &mut s.end,
            },
            |_, _, _, _| {})
}
```

`trailing` puts a button at the end of the field, such as one that opens a calendar. Set the day it picks with `Model::set`.
