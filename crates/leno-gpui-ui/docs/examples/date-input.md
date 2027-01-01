The model holds the value and its `Format`. A change is reported once a part is full, left or stepped, so subscribe to `Event` rather than to each keystroke. Pass today's date on every render: an empty part starts from it.

```rust
use gpui::{Context, Entity, Window, prelude::*};
use leno_gpui_ui::{DateInput, date_input::{Date, Event, Format, Model}, theme};

struct Invoice {
    due: Entity<Model>,
    today: Date,
    saved: Option<Date>,
}

impl Invoice {
    fn new(today: Date, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let due = cx.new(|cx| Model::new(Format::date(), None, window, cx));
        cx.subscribe(&due, |view, due, event: &Event, cx| {
            if *event == Event::Change {
                view.saved = due.read(cx).value().and_then(|value| value.date());
            }
            cx.notify();
        }).detach();
        Self { due, today, saved: None }
    }
}

impl Render for Invoice {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        DateInput::new("due", "Due", self.today)
            .min(self.today)
            .clear("due-clear", "Clear due date")
            .build(theme(false), &self.due, window, cx)
    }
}
```

People can type a date past the limits. Once focus leaves, the field says what is wrong, such as "Enter 10/16/2026 or later." `explain` words these errors, and an `error` of your own comes first. An unfinished date has no value.

Paste fills the whole field. In a range, a pasted pair such as "Nov 2 – Nov 5, 2026" fills both ends. Text that is not a date changes nothing, and the field says so until the next key.

### Formats

`Format::date` is `MM/dd/yyyy` and `Format::iso_date` is `yyyy-MM-dd`. `Format::new` reads the pattern of any language. `Format::date_time` and every pattern with an hour add a time to the same field.

```rust
use leno_gpui_ui::date_input::Format;

let german = Format::new("dd.MM.yyyy").unwrap();
let meeting = Format::new("dd/MM/yyyy, HH:mm").unwrap();
let log = Format::date_time().with_seconds();
```

Give `names` the words of the same language. They hold the placeholders, AM and PM, and what a screen reader says.

### Range

`build_range` draws a start and an end in one box. Typing and the arrow keys go from one to the other, and the end cannot come before the start.

```rust
use gpui::{App, Div, Entity, Window};
use leno_gpui_ui::{DateInput, date_input::{Date, Model}, theme};

fn stay(today: Date, stay: &[Entity<Model>; 2], window: &mut Window, cx: &mut App) -> Div {
    let [start, end] = stay;
    DateInput::new("stay", "Stay", today)
        .ends("Arrival", "Departure")
        .build_range(theme(false), start, end, window, cx)
}
```

`trailing` puts a button at the end of the field, such as one that opens a calendar. Set the day it picks with `Model::set`.
