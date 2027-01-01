// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::*;

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

#[test]
fn a_real_date_reads_and_an_impossible_one_does_not() {
    for text in ["2026-10-16", "2028-02-29", "0033-01-05", "0001-01-01"] {
        assert_eq!(day(text).to_string(), text);
    }
    for text in [
        "2026-02-29",
        "2026-13-01",
        "2026-00-01",
        "2026-01-00",
        "0000-01-01",
        "2026-1-16",
        "2026-10-16T00:00",
        "2026-10-16-",
        "+026-10-16",
        "",
    ] {
        assert_eq!(text.parse::<Date>(), Err(NotIso), "{text}");
    }
}

#[test]
fn dates_come_from_the_numbers_of_any_crate() {
    let want = Some(day("2026-10-16"));
    assert_eq!(Date::new(2026, 10, 16), want);
    assert_eq!(Date::new(2026_i32, 10_u32, 16_u32), want);
    assert_eq!(Date::new(2026_i16, 10_i8, 16_i8), want);
    assert_eq!(Date::new(-1, 10, 16), None);
    assert_eq!(Date::new(70_000, 10, 16), None);
    assert_eq!(Date::new(2026, 2, 30), None);
    assert_eq!(Date::new(2026, 10, 272), None);
}

#[test]
fn months_have_their_lengths() {
    let days = |year, month| Month::new(year, month).unwrap().days();
    assert_eq!(days(2026, 1), 31);
    assert_eq!(days(2026, 4), 30);
    assert_eq!(days(2026, 2), 28);
    assert_eq!(days(2028, 2), 29);
    assert_eq!(days(1900, 2), 28);
    assert_eq!(days(2000, 2), 29);
    assert_eq!(Month::new(2026, 13), None);
}

#[test]
fn every_day_converts_to_its_number_and_back() {
    let (first, last) = (Date::MIN.days(), Date::MAX.days());
    let mut before: Option<Date> = None;
    for days in first..=last {
        let date = Date::from_days(days).unwrap();
        assert_eq!(date.days(), days);
        assert!(before.is_none_or(|before| before < date));
        before = Some(date);
    }
    assert_eq!(Date::from_days(first), Some(Date::MIN));
    assert_eq!(Date::from_days(last), Some(Date::MAX));
    assert_eq!(Date::from_days(first - 1), None);
    assert_eq!(Date::from_days(last + 1), None);
    assert_eq!(Date::from_days(0), Some(day("1970-01-01")));
}

#[test]
fn adding_days_crosses_months_and_years() {
    for (from, days, to) in [
        ("2026-10-31", 1, "2026-11-01"),
        ("2026-12-31", 1, "2027-01-01"),
        ("2026-03-01", -1, "2026-02-28"),
        ("2026-10-16", 365, "2027-10-16"),
    ] {
        assert_eq!(day(from).add_days(days), day(to));
    }
}

#[test]
fn adding_months_and_years_keeps_the_day_where_it_can() {
    for (from, months, to) in [
        ("2026-01-31", 1, "2026-02-28"),
        ("2028-01-31", 1, "2028-02-29"),
        ("2026-03-31", -1, "2026-02-28"),
        ("2026-11-16", 2, "2027-01-16"),
        ("2026-01-16", -13, "2024-12-16"),
    ] {
        assert_eq!(day(from).add_months(months), day(to));
    }
    assert_eq!(day("2028-02-29").add_years(1), day("2029-02-28"));
    assert_eq!(day("2026-10-16").add_years(-10), day("2016-10-16"));
}

#[test]
fn arithmetic_stops_at_the_first_and_last_day() {
    assert_eq!(Date::MAX.add_days(1), Date::MAX);
    assert_eq!(Date::MIN.add_days(i32::MIN), Date::MIN);
    assert_eq!(day("0001-01-16").add_months(-1), Date::MIN);
    assert_eq!(day("9999-06-01").add_years(1), Date::MAX);
    assert_eq!(day("2026-06-01").add_years(i32::MAX), Date::MAX);
    assert_eq!(Month::MAX.add_months(1), Month::MAX);
    assert_eq!(Month::MIN.checked_add(-1), None);
}

#[test]
fn days_and_months_between_count_both_ways() {
    let between = |from, to| day(from).days_until(day(to));
    assert_eq!(between("2026-03-01", "2026-04-01"), 31);
    assert_eq!(between("2026-10-20", "2026-10-16"), -4);
    assert_eq!(between("2000-01-01", "2026-10-16"), 9785);
    let (october, march) = (Month::new(2026, 10).unwrap(), Month::new(2027, 3).unwrap());
    assert_eq!(october.months_until(march), 5);
    assert_eq!(march.months_until(october), -5);
}

#[test]
fn weekdays_and_weeks_follow_the_first_day() {
    for (date, weekday) in [
        ("2026-10-16", Weekday::Friday),
        ("2026-10-18", Weekday::Sunday),
        ("1970-01-01", Weekday::Thursday),
        ("1969-12-31", Weekday::Wednesday),
        ("0001-01-01", Weekday::Monday),
    ] {
        assert_eq!(day(date).weekday(), weekday);
    }
    let start = |date, first| day(date).start_of_week(first);
    assert_eq!(start("2026-10-16", Weekday::Sunday), day("2026-10-11"));
    assert_eq!(start("2026-10-16", Weekday::Monday), day("2026-10-12"));
    assert_eq!(start("2026-10-12", Weekday::Monday), day("2026-10-12"));
    assert_eq!(start("2026-10-16", Weekday::Saturday), day("2026-10-10"));
    let end = day("2026-10-16").end_of_week(Weekday::Monday);
    assert_eq!(end, day("2026-10-18"));
    assert_eq!(Weekday::Saturday.week()[1], Weekday::Sunday);
}

#[test]
fn a_date_stays_within_optional_limits() {
    let (date, later, earlier) = (day("2026-10-16"), day("2026-10-20"), day("2026-10-01"));
    assert_eq!(date.within(Some(later), None), later);
    assert_eq!(date.within(None, Some(earlier)), earlier);
    assert_eq!(date.within(None, None), date);
    assert_eq!(date.within(Some(later), Some(earlier)), later);
}

#[test]
fn a_grid_has_whole_weeks_around_its_month() {
    let grid = |month: &str, first, weeks| Month::of(day(month)).grid(first, weeks);
    let six = grid("2026-10-16", Weekday::Sunday, Weeks::Six);
    assert_eq!(six.len(), 6);
    assert_eq!(six[0][0], Some(day("2026-09-27")));
    assert_eq!(six[0][4], Some(day("2026-10-01")));
    assert_eq!(six[5][6], Some(day("2026-11-07")));
    let monday = |month| grid(month, Weekday::Monday, Weeks::Six)[0][0];
    assert_eq!(monday("2026-10-01"), Some(day("2026-09-28")));
    assert_eq!(monday("2026-11-01"), Some(day("2026-10-26")));
    for (month, count) in [("2026-02-01", 4), ("2026-10-01", 5), ("2026-08-01", 6)] {
        assert_eq!(grid(month, Weekday::Sunday, Weeks::Needed).len(), count);
    }
}

#[test]
fn a_grid_at_the_ends_of_time_has_empty_places() {
    let first = Month::MIN.grid(Weekday::Sunday, Weeks::Needed);
    assert_eq!(first[0][..2], [None, Some(Date::MIN)]);
    let last = Month::MAX.grid(Weekday::Sunday, Weeks::Six);
    let days = last.iter().flatten().flatten();
    assert_eq!(days.last(), Some(&Date::MAX));
}

#[test]
fn a_range_puts_its_ends_in_order() {
    let range = DateRange::new(day("2026-10-20"), day("2026-10-16"));
    assert_eq!((range.start(), range.days()), (day("2026-10-16"), 5));
    assert!(range.contains(day("2026-10-20")) && !range.contains(day("2026-10-21")));
    assert_eq!(range.iter().count(), 5);
}

#[test]
fn times_read_and_split_for_both_clocks() {
    for (text, hour, period) in [
        ("00:30:00", 12, Period::Am),
        ("11:59:59", 11, Period::Am),
        ("12:30:00", 12, Period::Pm),
        ("23:05:00", 11, Period::Pm),
    ] {
        let time: Time = text.parse().unwrap();
        assert_eq!(time.hour12(), (hour, period));
        assert_eq!(time.to_string(), text);
        assert_eq!(Time::from_seconds(time.seconds()), Some(time));
    }
    assert_eq!("14:30".parse(), Ok(Time::new(14, 30, 0).unwrap()));
    assert_eq!("14:30:15.250".parse(), Ok(Time::new(14, 30, 15).unwrap()));
    for text in [
        "24:00",
        "12:60",
        "9:30",
        "12",
        "12:00:00:00",
        "12:00:00.",
        "12:00Z",
    ] {
        assert_eq!(text.parse::<Time>(), Err(NotIso), "{text}");
    }
    assert_eq!(Time::from_seconds(86_400), None);
    let both: DateTime = "2026-11-02T14:30".parse().unwrap();
    assert_eq!(both.to_string(), "2026-11-02T14:30:00");
    assert!(both < "2026-11-02 14:31".parse().unwrap());
}

#[test]
fn names_fill_the_order_of_their_language() {
    let date = day("2026-10-16");
    assert_eq!(ENGLISH.long(date), "Friday, October 16, 2026");
    assert_eq!(ENGLISH.medium(date), "Oct 16, 2026");
    let week = DateRange::new(date, day("2026-10-20"));
    assert_eq!(ENGLISH.range(week), "Oct 16, 2026 – Oct 20, 2026");
    assert_eq!(ENGLISH.range(DateRange::new(date, date)), "Oct 16, 2026");

    let mut german = Names {
        long: "{weekday}, {day}. {month} {year}".into(),
        ..Names::default()
    };
    german.months[9] = "Oktober".into();
    german.weekdays[5] = "Freitag".into();
    assert_eq!(german.long(date), "Freitag, 16. Oktober 2026");
}

#[test]
fn a_heading_names_one_or_several_months() {
    let month = |year, number| Month::new(year, number).unwrap();
    let heading = |first, last| ENGLISH.heading(first, last);
    assert_eq!(heading(month(2026, 10), month(2026, 10)), "October 2026");
    assert_eq!(
        heading(month(2026, 10), month(2026, 11)),
        "October – November 2026"
    );
    assert_eq!(
        heading(month(2026, 12), month(2027, 1)),
        "December 2026 – January 2027"
    );
}

#[test]
fn iso_weeks_belong_to_the_year_of_their_thursday() {
    let week = |text: &str| text.parse::<Date>().unwrap().iso_week();
    assert_eq!(week("2026-10-16"), 42);
    assert_eq!((week("2026-01-01"), week("2025-12-29")), (1, 1));
    assert_eq!((week("2027-01-01"), week("2027-01-03")), (53, 53));
    assert_eq!(week("2027-01-04"), 1);
    assert_eq!((Date::MIN.iso_week(), Date::MAX.iso_week()), (1, 52));
    assert_eq!(ENGLISH.week(42), "Week 42");
}
