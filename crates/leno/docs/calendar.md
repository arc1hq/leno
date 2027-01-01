# Calendar

Pick one day, several days or a range from a grid of months by pointer or keyboard.

## Pick a day

Build `Rules` from the app's state and pass them to every call. The variant of `Value` is the mode. Draw `weeks` for each of the `shown` months, and send every event to `on`.

```rust
use leno::behavior::grid::{Arrow, Key, KeyEvent};
use leno::pattern::calendar::{Calendar, Input, Mark, Rules, Value};
use leno::util::date::{Date, ENGLISH};

let today = Date::new(2026, 10, 16).unwrap();
let rules = Rules::new(today);
let mut calendar = Calendar::new(Value::Single(None), &rules);
assert_eq!(calendar.heading(&rules, &ENGLISH), "October 2026");

let right = KeyEvent::new(Key::Arrow(Arrow::Right));
let moved = calendar.on(Input::Key(right), &rules);
assert_eq!(moved.focus, Some(today.add_days(1)));

let picked = calendar.on(Input::Pick, &rules);
assert!(picked.changed && picked.picked);
assert_eq!(calendar.value(), &Value::Single(Some(today.add_days(1))));

let weeks = calendar.weeks(calendar.month(), &rules);
let day = weeks[2][6].unwrap();
assert_eq!((day.date.day(), day.mark, day.stop), (17, Mark::Selected, true));
assert_eq!(day.label(&ENGLISH), "Saturday, October 17, 2026");
```

Apply the outcome in this order:

1. `changed`: tell the app about `value`.
2. `month`: announce the new `heading`. `announcement` has the words, also for the ends of a range.
3. `focus`: move keyboard focus to that day, once it is drawn.
4. `picked`: close the popup, if there is one.

Let the event go on when `handled` is false. Escape then closes a popup, unless it gave up a half-picked range first.

## Let the app refuse

Call `set_value` with the value that the app holds on every render. A value it did not take goes back. An app that holds the month does the same with `set_month`. When the app can decide at once, use `on_if` instead.

```rust
use leno::pattern::calendar::{Calendar, Change, Input, Rules, Value};
use leno::util::date::Date;

let today = Date::new(2026, 10, 16).unwrap();
let rules = Rules::new(today);
let mut calendar = Calendar::new(Value::Single(Some(today)), &rules);
let locked = |change: Change<'_>| !matches!(change, Change::Value(_));
let tried = calendar.on_if(Input::Press(today.add_days(3)), &rules, locked);
assert!(!tried.changed);
assert_eq!(tried.focus, Some(today.add_days(3)));
assert_eq!(calendar.value(), &Value::Single(Some(today)));
```

## Pick a range

The first press starts a range, and the next one ends it on either side. The value changes only with the second. Until then `range_start` is set and the marks are a preview up to the day under the pointer. Send `Hover(None)` when the pointer leaves the days. The preview then follows keyboard focus.

```rust
use leno::pattern::calendar::{Access, Calendar, Input, Mark, Rules, Value};
use leno::util::date::{Date, DateRange};

let day = |day| Date::new(2026, 10, day).unwrap();
let taken = |date| date == day(21);
let rules = Rules {
    unavailable: &taken,
    max_days: Some(7),
    ..Rules::new(day(16))
};
let mut stay = Calendar::new(Value::Range(None), &rules);
stay.on(Input::Press(day(16)), &rules);
stay.on(Input::Hover(Some(day(19))), &rules);
let week = stay.weeks(stay.month(), &rules)[3];
assert_eq!(week[0].unwrap().mark, Mark::Middle);
assert_eq!(week[1].unwrap().mark, Mark::End);
assert_eq!(week[4].unwrap().access, Access::Refused);

assert!(!stay.on(Input::Press(day(22)), &rules).changed);
assert!(stay.on(Input::Press(day(19)), &rules).changed);
let range = DateRange::new(day(16), day(19));
assert_eq!(stay.value(), &Value::Range(Some(range)));
```

## Limit what people pick

| Rule | Effect |
| --- | --- |
| `min`, `max` | Days past them take no press and no focus. Buttons and keys stop there. |
| `unavailable` | The day takes focus, so that people can read it, but no press. |
| `required` | Pressing the last selected day again keeps it. `picked` is still set. |
| `limit` | The most days in `Value::Multiple`. |
| `min_days`, `max_days` | The length of a range, counting both ends. |
| `across_unavailable` | A range may go over unavailable days. |
| `status` | `ReadOnly` lets people look around. `Disabled` leaves no Tab stop. |

`Day::access` says why a day cannot be picked. `Rules::allow` checks a whole value, such as a preset or a typed date, and `Rules::problem` has the reason for a message. A value that the app sets is shown even if the rules would refuse it.

## Choose a month or a year

Each month side by side has options of its own, by its place from 0. Send the month of an option back with `Show` and the same place. It stays within `min` and `max`.

```rust
use leno::behavior::grid::Way;
use leno::pattern::calendar::{Calendar, Input, Rules, Value};
use leno::util::date::{Date, ENGLISH};

let rules = Rules {
    min: Date::new(2024, 3, 10),
    max: Date::new(2026, 11, 2),
    ..Rules::new(Date::new(2026, 10, 16).unwrap())
};
let mut calendar = Calendar::new(Value::Single(None), &rules);
let december = calendar.month_options(0, &rules)[11];
assert_eq!(ENGLISH.month(december.month.number()), "December");
assert!(!december.enabled);

let years = calendar.year_options(0, &rules);
assert_eq!(years[0].month.year(), 2024);
calendar.on(Input::Show { month: years[0].month, at: 0 }, &rules);
assert!(calendar.can_turn(Way::Ahead, &rules));
```

## Open in a popup

Call `restart` when the popup opens, then focus `stop`. With a text field beside the calendar, call `set_value` and `reveal` once a typed date is valid.

## Keys

| Key | Moves to |
| --- | --- |
| Left, Right | The day before or after. They swap in right-to-left text. |
| Up, Down | The same day of the week before or after |
| Home, End | The start or end of the week. With the command modifier, of the month |
| Page Up, Page Down | The same day of the month before or after. With Shift, of the year |
| Return, Space | Picks the day. Send `Pick`. |
| Escape | Gives up a half-picked range. Send `Escape`. |

Days that show twice would confuse focus, so days of another month appear only before the first month and after the last one. They take presses but no focus.

Give all the months together the role of one grid, as they have one Tab stop, and the days the role of a cell. Name each day with `Day::label`, and expose `selected` and `disabled` as states. Where a cell cannot carry that state, add `Names::selected` to its name. Head the columns with `Names::weekday_short`, and name them with `Names::weekday`, in the order of `first_weekday.week()`. `week_number` gives the number of a row for a column of its own.
