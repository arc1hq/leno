The rules say what can be picked. The value says what is, and its variant is the mode: one date, several, or a range. Pass the same options to `Calendar::new` and `Model::on`.

```rust
use leno_rune::overlay;
use leno_rune_ui::{Calendar, calendar::{Date, DateRange, Model, Options, Rules, Value}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Trip {
    stay: Model,
    today: Date,
}

fn options(today: Date) -> Options<'static> {
    let rules = Rules { min: Some(today), months: 2, ..Rules::new(today) };
    Options::new("stay", rules)
}

fn view(trip: &Trip, _: &mut Cx<Trip>) -> El {
    let days = options(trip.today);
    let calendar = Calendar::new(theme(false), "Stay", &days)
        .month_select(true)
        .build(&trip.stay, |s: &mut Trip, event, tx| {
            s.stay.on(event, &options(s.today), tx);
        });
    overlay::root(col().child(calendar))
}

let today = Date::new(2026, 10, 16).unwrap();
let stay = Model::new(Value::Range(None), &options(today).rules);
let mut app = Runtime::new(Trip { stay, today }, view, (600.0, 400.0), Env::default());
app.update(|_, tx| tx.focus("stay-grid", true));
app.frame(0.0);
for key in [Key::Enter, Key::Right, Key::Right, Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
let stay = DateRange::new(today, today.add_days(2));
assert_eq!(*app.state.stay.value(), Value::Range(Some(stay)));
```

`Rules::unavailable` borrows a closure, such as one that looks a day up in the app. `slot` draws something small under each day. Write its words with `calendar::note`, which picks a color that fits the day. Give its text to `describe` as well, so that assistive technology reads it. `month_select` puts lists of months and years in the heading, and needs an overlay root.

The app supplies the current date. `Options::names` takes the words of another language.
