# Date

Do whole-day arithmetic on calendar dates and name them in any language, without a clock or a date crate.

Reach for this when your app calculates with dates, such as a due date or a month view. To let people pick or type a date, use the Calendar, Date Picker or Date Input component.

## Make a date

A `Date` is a year from 1 to 9999, a month and a day. It has no time and no time zone, so it never shifts by a day. It is small, ordered and cheap to copy. Text is ISO 8601.

```rust
use leno::util::date::Date;

let date = Date::new(2026, 10, 16).unwrap();
assert_eq!(date.to_string(), "2026-10-16");
assert_eq!("2026-10-16".parse(), Ok(date));
assert_eq!(Date::new(2026, 2, 30), None);
```

## Convert and read today

`new` takes any integers, so pass the parts of another crate's date as they are. `days` counts from January 1 1970 and converts both ways in one number. The app supplies today, because only it knows the time zone.

```rust
use leno::util::date::Date;

// The types that date crates use for a year, a month and a day.
let (year, month, day) = (2026_i32, 10_u32, 16_u32);
let date = Date::new(year, month, day).unwrap();
assert_eq!(date.days(), 20_742);
assert_eq!(Date::from_days(20_742), Some(date));

let seconds_in_utc = 1_792_108_800;
assert_eq!(Date::from_days(seconds_in_utc / 86_400), Some(date));
```

## Move by days, months and years

Arithmetic keeps the day where it can and stops at `Date::MIN` and `Date::MAX`.

```rust
use leno::util::date::{Date, Weekday};

let end = Date::new(2026, 1, 31).unwrap();
assert_eq!(end.add_months(1).to_string(), "2026-02-28");
assert_eq!(end.add_days(1).to_string(), "2026-02-01");
assert_eq!(end.days_until(end.add_years(1)), 365);
assert_eq!(end.weekday(), Weekday::Saturday);
assert_eq!(end.start_of_week(Weekday::Monday).to_string(), "2026-01-26");
assert_eq!(end.iso_week(), 5);
assert_eq!(end.within(None, Some(end.add_days(-1))).day(), 30);
```

## Lay out a month

`Month::grid` gives whole weeks with the days around the month. Use `Weeks::Six` to keep the same height from month to month. A place is empty only before year 1 and after year 9999.

```rust
use leno::util::date::{Month, Weekday, Weeks};

let month = Month::new(2026, 10).unwrap();
let weeks = month.grid(Weekday::Monday, Weeks::Needed);
assert_eq!(weeks.len(), 5);
assert_eq!(weeks[0][0].unwrap().to_string(), "2026-09-28");
assert!(month.contains(weeks[0][3].unwrap()));
```

## Name dates in a language

`Names` holds the words of one language and the order it writes them in. Start from `ENGLISH` and replace what differs. `{month}` is the long name in `long` and `heading`, and the short one in `medium`.

```rust
use leno::util::date::{Date, ENGLISH, Names};

let date = Date::new(2026, 10, 16).unwrap();
assert_eq!(ENGLISH.long(date), "Friday, October 16, 2026");
assert_eq!(ENGLISH.medium(date), "Oct 16, 2026");

let mut german = Names {
    long: "{weekday}, {day}. {month} {year}".into(),
    ..Names::default()
};
german.months[9] = "Oktober".into();
german.weekdays[5] = "Freitag".into();
assert_eq!(german.long(date), "Freitag, 16. Oktober 2026");
```

## API reference

| API | Use |
| --- | --- |
| `Date` | One day |
| `Month` | A month of a year, its length, ends and grid |
| `DateRange` | Every day from a start to an end, in order |
| `Weekday` | A day of the week. `week` lists seven from any first day |
| `Time`, `Period` | A time of day, and its half on a 12 hour clock |
| `DateTime` | A date and a time without a time zone |
| `Names`, `ENGLISH` | Names, labels and headings |
