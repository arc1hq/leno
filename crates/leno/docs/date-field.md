# DateField

Type a date, a time or both one part at a time, in the order of any language.

## Type a date

A `Format` gives the parts, their order and the text between them. Draw `pieces`, and send text and keys to `on`. A part that is full passes focus to the next one.

```rust
use leno::pattern::date_field::{DateField, Format, Input, Part, Rules};
use leno::util::date::{Date, ENGLISH};

let rules = Rules::new(Date::new(2026, 10, 16).unwrap());
let mut field = DateField::new(Format::date(), None);
assert_eq!(field.on(Input::Type("4"), &rules).focus, Some(Part::Day));
field.on(Input::Type("1"), &rules);
assert_eq!(field.text(&ENGLISH).unwrap(), "04/1/yyyy");

// A separator leaves a part that could take another digit.
field.on(Input::Type("/"), &rules);
assert_eq!(field.value(), None);
let typed = field.on(Input::Type("2026"), &rules);
assert!(typed.changed);
assert_eq!(field.value().unwrap().to_string(), "2026-04-01");
```

Apply the outcome in this order: tell the app about `value` when `changed` is set, then move keyboard focus to `focus`. Let the event go on when `handled` is false.

## Follow a language

`Format::new` reads the patterns that Unicode CLDR lists for every language. `H` counts to 23. `h` counts to 12 and needs `a` for AM and PM. Add `:ss` for seconds. Put words in quotes. `Format::date`, `Format::time` and `Format::date_time` are the English ones. `Format::iso_date` and `Format::time_24` read the same everywhere, and `with_seconds` adds seconds.

```rust
use leno::pattern::date_field::{DateField, Format, Rules};
use leno::util::date::{Date, DateTime, ENGLISH, Time};

let value = DateTime {
    date: Date::new(2026, 11, 2).unwrap(),
    time: Time::new(14, 5, 0).unwrap(),
};
for (pattern, text) in [
    ("dd.MM.yyyy", "02.11.2026"),
    ("yyyy年M月d日", "2026年11月2日"),
    ("M/d/y, h:mm a", "11/2/2026, 2:05 PM"),
    ("dd/MM/yyyy 'at' HH:mm", "02/11/2026 at 14:05"),
] {
    let field = DateField::new(Format::new(pattern).unwrap(), Some(value.into()));
    assert_eq!(field.text(&ENGLISH).unwrap(), text);
}
assert_eq!(Format::new("MM/yyyy"), None);
```

Put the app's [`Names`](crate::util::date::Names) in `Rules::names`, in an `Rc`. They hold the names of the months, AM and PM, the names of the parts and their placeholders. Years are Gregorian. People can type the digits of any script, and the field shows them as 0 to 9.

Numbers read from the left in most right-to-left languages too. Draw a field from the right only when `is_rtl` says so, which the marks in Arabic dates do.

## Keep the value in the app

Call `set_value` with the value that the app holds on every render. A value it did not take goes back, and the same value leaves half-typed parts alone. `on_if` asks at once instead.

The value is `None` while a part is empty. A part that could take another digit holds its change back until the next one, a separator, a move, `Commit` or `Blur`. Send `Commit` on Return before the form reads the value.

```rust
use leno::pattern::date_field::{DateField, Format, Input, Part, Problem, Rules};
use leno::util::date::{Date, Time};

let rules = Rules {
    min: Some(Time::new(9, 0, 0).unwrap().into()),
    ..Rules::new(Date::new(2026, 10, 16).unwrap())
};
let clock = Format::new("HH:mm").unwrap();
let mut field = DateField::new(clock, Some(Time::new(9, 30, 0).unwrap().into()));
field.on(Input::Focus(Part::Hour), &rules);
assert!(!field.on(Input::Type("2"), &rules).changed);
assert!(field.on(Input::Blur, &rules).changed);
assert_eq!(field.value().unwrap().to_string(), "02:30:00");
assert_eq!(field.problem(&rules), Some(Problem::BeforeMin));
```

Limits do not stop anyone from typing. Show `problem` once focus leaves the field. A limit that is a date takes its whole day. One that is a time holds on every day. `Rules::limit` has the text of the limit for the message. An empty field has no problem, so check a required one with `is_empty`.

## Paste and copy

`Paste` reads a whole value and replaces every part. It takes ISO 8601, the order of the format with any separators, digits alone, month names and years of two digits. Text that is no date leaves the value and sets `refused`. `problem` is `Unreadable` then, until the next key, paste or focus. Show it at once, as nothing else tells people why the field did not change. Copy `text`. `Format::read` and `Format::write` do the same without a field. `Type` also takes a whole value in one piece, because autofill and dictation send one.

```rust
use leno::pattern::date_field::Format;
use leno::util::date::{Date, ENGLISH};

let today = Date::new(2026, 10, 16).unwrap();
let read = |text| Format::date().read(text, &ENGLISH, today);
assert_eq!(read("Fri, Oct 16, 2026"), Some(today.into()));
assert_eq!(read("10/16"), Some(today.into()));
assert_eq!(read("tomorrow"), None);
assert_eq!(Format::date().write(today.into(), &ENGLISH).unwrap(), "10/16/2026");
```

## Keys

| Key | Effect |
| --- | --- |
| Digits | Fill the part and go on when it is full |
| A, P | Choose AM or PM from any part |
| A separator or Space | Goes to the next part |
| Left, Right | Go to the part before or after. They swap in right-to-left text. |
| Up, Down | Change the part by one and wrap. An empty date part starts from today. |
| Page Up, Page Down | Change it by more, such as a week or 15 minutes |
| Home, End | Its smallest or largest number |
| Backspace | Erases the last digit, then the part, then goes back |
| Delete | Empties the part |

Keys with Alt or the command modifier are left to the host, so Alt+Down can open a calendar.

## Join a start and an end

Two fields can read as one range. When input goes past the last part of the start, or before the first part of the end, `leave` is set. Send `Enter` to the other field then, and move focus to its `active` part.

```rust
use leno::pattern::date_field::{DateField, Format, Input, Part, Rules, Way};
use leno::util::date::Date;

let rules = Rules::new(Date::new(2026, 10, 16).unwrap());
let mut start = DateField::new(Format::date(), None);
let mut end = start.clone();
let typed = start.on(Input::Type("10162026"), &rules);
assert_eq!(typed.leave, Some(Way::Ahead));
end.on(Input::Enter(Way::Ahead), &rules);
assert_eq!(end.active(), Part::Month);
```

Give the end `rules.starting(start.value())`, so that it cannot come before its start.

People copy a range in one piece. Ask `Format::read_range` before `Paste`, and paste each date into its own field.

```rust
use leno::pattern::date_field::Format;
use leno::util::date::{Date, ENGLISH};

let today = Date::new(2026, 10, 16).unwrap();
let text = "Oct 16 – Oct 20, 2026";
let (start, end) = Format::date().read_range(text, &ENGLISH, today).unwrap();
assert_eq!(start.to_string(), "2026-10-16");
assert_eq!(end.to_string(), "2026-10-20");
```

## Expose each part

Give the field the role of a group and its name. Each `Segment` is a spin button with a `name`, `value`, `min`, `max` and `value_text`, such as "November". Hide the text between them from assistive technology. Send `Focus` when focus lands on a part by a press or Tab, and `Blur` when it leaves the field. For a press between parts, focus the nearest one. Reserve room for the texts in `Segment::widest`, so that no part moves while people type. Placeholders give up their room once the field has a value.

Hold back `Type` while an input method is composing, and send what it commits.
