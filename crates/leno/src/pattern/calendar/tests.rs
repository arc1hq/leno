// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::*;
use crate::behavior::grid::{Arrow, Key};
use crate::util::date::ENGLISH;

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

/// A day of October 2026.
fn oct(day: u8) -> Date {
    Date::new(2026, 10, day).unwrap()
}

fn month(year: u16, number: u8) -> Month {
    Month::new(year, number).unwrap()
}

fn rules() -> Rules<'static> {
    Rules::new(oct(16))
}

fn single(date: &str) -> Calendar {
    Calendar::new(Value::Single(Some(day(date))), &rules())
}

fn empty_range(rules: &Rules<'_>) -> Calendar {
    Calendar::new(Value::Range(None), rules)
}

fn range(from: Date, to: Date) -> Value {
    Value::Range(Some(DateRange::new(from, to)))
}

fn key(key: Key) -> Input {
    Input::Key(KeyEvent::new(key))
}

fn arrow(arrow: Arrow) -> Input {
    key(Key::Arrow(arrow))
}

fn show(month: Month) -> Input {
    Input::Show { month, at: 0 }
}

fn shifted(key: Key) -> Input {
    let mut event = KeyEvent::new(key);
    event.modifiers.shift = true;
    Input::Key(event)
}

fn find(calendar: &Calendar, date: Date, rules: &Rules<'_>) -> Day {
    let days = calendar
        .shown(rules)
        .into_iter()
        .flat_map(|month| calendar.weeks(month, rules))
        .flatten()
        .flatten();
    let found: Vec<Day> = days.filter(|day| day.date == date).collect();
    assert_eq!(found.len(), 1, "{date}");
    found[0]
}

#[test]
fn a_month_has_its_heading_labels_and_days_around() {
    let (calendar, rules) = (Calendar::new(Value::Single(None), &rules()), rules());
    assert_eq!(calendar.heading(&rules, &ENGLISH), "October 2026");
    assert_eq!(calendar.weeks(month(2026, 10), &rules).len(), 5);
    let today = find(&calendar, oct(16), &rules);
    assert!(today.today && today.stop && !today.outside);
    assert_eq!(today.label(&ENGLISH), "Friday, October 16, 2026, today");
    let before = find(&calendar, day("2026-09-27"), &rules);
    assert!(before.outside && !before.stop);
}

#[test]
fn the_tab_stop_starts_on_the_selection_then_today_then_an_open_day() {
    assert_eq!(single("2026-10-20").stop(&rules()), Some(oct(20)));
    let none = Calendar::new(Value::Single(None), &rules());
    assert_eq!(none.stop(&rules()), Some(oct(16)));

    let min = Rules {
        min: Some(day("2026-11-03")),
        ..rules()
    };
    let later = Calendar::new(Value::Single(None), &min);
    assert_eq!(later.month(), month(2026, 11));
    assert_eq!(later.stop(&min), Some(day("2026-11-03")));

    let weekend = |date: Date| matches!(date.weekday(), Weekday::Friday | Weekday::Saturday);
    let busy = Rules {
        unavailable: &weekend,
        ..rules()
    };
    assert_eq!(none.stop(&busy), Some(oct(1)));
    let all = Rules {
        unavailable: &|_| true,
        ..rules()
    };
    assert_eq!(none.stop(&all), Some(oct(1)));
}

#[test]
fn arrows_move_by_day_and_week_into_the_next_month() {
    let (mut calendar, rules) = (single("2026-10-30"), rules());
    let moved = calendar.on(arrow(Arrow::Right), &rules);
    assert_eq!((moved.focus, moved.month), (Some(oct(31)), None));
    let turned = calendar.on(arrow(Arrow::Right), &rules);
    assert_eq!(turned.focus, Some(day("2026-11-01")));
    assert_eq!(turned.month, Some(month(2026, 11)));
    assert!(!turned.changed);
    assert_eq!(calendar.stop(&rules), Some(day("2026-11-01")));
    let back = calendar.on(arrow(Arrow::Up), &rules);
    assert_eq!(
        (back.focus, calendar.month()),
        (Some(oct(25)), month(2026, 10))
    );
}

#[test]
fn page_keys_turn_months_and_years_and_home_and_end_stay_in_the_week() {
    let (mut calendar, rules) = (single("2026-10-16"), rules());
    let mut press = |input| calendar.on(input, &rules).focus.unwrap();
    assert_eq!(press(key(Key::PageDown)), day("2026-11-16"));
    assert_eq!(press(shifted(Key::PageDown)), day("2027-11-16"));
    assert_eq!(press(key(Key::Home)), day("2027-11-14"));
    assert_eq!(press(key(Key::End)), day("2027-11-20"));
    assert_eq!(press(shifted(Key::PageUp)), day("2026-11-20"));
    let mut first = KeyEvent::new(Key::Home);
    first.modifiers.command = true;
    assert_eq!(press(Input::Key(first)), day("2026-11-01"));

    let monday = Rules {
        first_weekday: Weekday::Monday,
        ..rules
    };
    let end = single("2026-10-16").on(key(Key::End), &monday);
    assert_eq!(end.focus, Some(oct(18)));
    let short = single("2026-01-31").on(key(Key::PageDown), &rules);
    assert_eq!(short.focus, Some(day("2026-02-28")));
    let leap = single("2028-02-29").on(shifted(Key::PageUp), &rules);
    assert_eq!(leap.focus, Some(day("2027-02-28")));
}

#[test]
fn left_and_right_swap_in_right_to_left_text() {
    let mut event = KeyEvent::new(Key::Arrow(Arrow::Left));
    event.rtl = true;
    let moved = single("2026-10-16").on(Input::Key(event), &rules());
    assert_eq!(moved.focus, Some(oct(17)));
}

#[test]
fn keys_and_buttons_stop_at_the_limits() {
    let rules = Rules {
        min: Some(oct(10)),
        max: Some(oct(20)),
        ..rules()
    };
    let mut calendar = single("2026-10-10");
    let edge = calendar.on(arrow(Arrow::Left), &rules);
    assert!(edge.handled && edge.focus.is_none());
    assert_eq!(calendar.on(key(Key::PageDown), &rules).focus, Some(oct(20)));
    for way in [Way::Back, Way::Ahead] {
        assert!(!calendar.can_turn(way, &rules));
        assert_eq!(calendar.on(Input::Turn(way), &rules).month, None);
    }
    let past = find(&calendar, oct(21), &rules);
    assert_eq!(past.access, Access::OutOfBounds);
    let pressed = calendar.on(Input::Press(oct(21)), &rules);
    assert!(pressed.handled && pressed.focus.is_none() && !pressed.changed);
    assert_eq!(calendar.stop(&rules), Some(oct(20)));
    assert!(!calendar.on(Input::Focus(oct(21)), &rules).handled);
}

#[test]
fn a_calendar_stops_at_the_last_year() {
    let rules = Rules {
        months: 2,
        ..rules()
    };
    let calendar = Calendar::new(Value::Single(Some(Date::MAX)), &rules);
    assert_eq!(calendar.shown(&rules), [Month::MAX]);
    assert!(!calendar.can_turn(Way::Ahead, &rules));
    assert_eq!(
        calendar.year_options(0, &rules).last().unwrap().month,
        Month::MAX
    );
    assert!(find(&calendar, Date::MAX, &rules).stop);
}

#[test]
fn buttons_turn_the_month_and_keep_a_tab_stop() {
    let (mut calendar, rules) = (Calendar::new(Value::Single(None), &rules()), rules());
    let turned = calendar.on(Input::Turn(Way::Ahead), &rules);
    assert_eq!((turned.month, turned.focus), (Some(month(2026, 11)), None));
    assert_eq!(calendar.stop(&rules), Some(day("2026-11-01")));
    calendar.on(Input::Turn(Way::Back), &rules);
    assert_eq!(calendar.stop(&rules), Some(oct(16)));
}

#[test]
fn a_press_or_return_selects_one_day() {
    let (mut calendar, rules) = (Calendar::new(Value::Single(None), &rules()), rules());
    let pressed = calendar.on(Input::Press(oct(20)), &rules);
    assert!(pressed.changed && pressed.picked);
    assert_eq!(pressed.focus, Some(oct(20)));
    assert_eq!(find(&calendar, oct(20), &rules).mark, Mark::Selected);
    calendar.on(arrow(Arrow::Right), &rules);
    assert!(calendar.on(Input::Pick, &rules).changed);
    assert_eq!(calendar.value(), &Value::Single(Some(oct(21))));
}

#[test]
fn pressing_the_selected_day_clears_it_unless_one_is_required() {
    let (mut calendar, rules) = (single("2026-10-16"), rules());
    let cleared = calendar.on(Input::Press(oct(16)), &rules);
    assert!(cleared.changed && !cleared.picked && calendar.value().is_empty());

    let required = Rules {
        required: true,
        ..rules
    };
    let mut calendar = single("2026-10-16");
    let kept = calendar.on(Input::Press(oct(16)), &required);
    assert!(!kept.changed && kept.picked);
    assert_eq!(calendar.value(), &Value::Single(Some(oct(16))));
}

#[test]
fn several_days_toggle_in_order_up_to_a_limit() {
    let rules = Rules {
        limit: Some(2),
        required: true,
        ..rules()
    };
    let mut calendar = Calendar::new(Value::Multiple(vec![oct(20), oct(20)]), &rules);
    calendar.on(Input::Press(oct(2)), &rules);
    assert_eq!(calendar.value(), &Value::Multiple(vec![oct(2), oct(20)]));
    assert_eq!(find(&calendar, oct(5), &rules).access, Access::Refused);
    assert_eq!(find(&calendar, oct(2), &rules).access, Access::Open);
    assert!(!calendar.on(Input::Press(oct(5)), &rules).changed);
    calendar.on(Input::Press(oct(20)), &rules);
    assert!(!calendar.on(Input::Press(oct(2)), &rules).changed);
    assert_eq!(calendar.value(), &Value::Multiple(vec![oct(2)]));
}

#[test]
fn a_range_previews_and_changes_once_both_ends_are_picked() {
    let (mut calendar, rules) = (empty_range(&rules()), rules());
    let started = calendar.on(Input::Press(oct(16)), &rules);
    assert!(!started.changed && !started.picked);
    assert_eq!(calendar.range_start(), Some(oct(16)));
    assert!(calendar.on(Input::Hover(Some(oct(19))), &rules).handled);
    let mark = |calendar: &Calendar, at| find(calendar, oct(at), &rules).mark;
    assert_eq!(mark(&calendar, 16), Mark::Start);
    assert_eq!(mark(&calendar, 17), Mark::Middle);
    assert_eq!(mark(&calendar, 19), Mark::End);
    let ended = calendar.on(Input::Press(oct(19)), &rules);
    assert!(ended.changed && ended.picked);
    assert_eq!(calendar.value(), &range(oct(16), oct(19)));
    assert_eq!(calendar.range_start(), None);
    let label = find(&calendar, oct(19), &rules).label(&ENGLISH);
    assert_eq!(label, "Monday, October 19, 2026, end of range");

    // The next one starts over. The keyboard previews it and Escape drops it.
    calendar.on(Input::Pick, &rules);
    assert_eq!(calendar.range_start(), Some(oct(19)));
    calendar.on(arrow(Arrow::Right), &rules);
    assert_eq!(calendar.range(&rules).map(DateRange::end), Some(oct(20)));
    assert!(calendar.on(Input::Escape, &rules).handled);
    assert!(!calendar.on(Input::Escape, &rules).handled);
    assert_eq!(calendar.value(), &range(oct(16), oct(19)));
}

#[test]
fn a_preview_goes_back_to_the_focused_day_when_the_pointer_leaves() {
    let (mut calendar, rules) = (empty_range(&rules()), rules());
    assert!(!calendar.on(Input::Hover(Some(oct(12))), &rules).handled);
    calendar.on(Input::Press(oct(16)), &rules);
    calendar.on(Input::Hover(Some(oct(19))), &rules);
    calendar.on(Input::Hover(None), &rules);
    assert_eq!(
        calendar.range(&rules),
        Some(DateRange::new(oct(16), oct(16)))
    );
    assert_eq!(find(&calendar, oct(16), &rules).mark, Mark::Selected);
}

#[test]
fn a_range_ends_on_either_side_of_its_start() {
    let (mut calendar, rules) = (empty_range(&rules()), rules());
    calendar.on(Input::Press(oct(20)), &rules);
    calendar.on(Input::Hover(Some(oct(17))), &rules);
    assert_eq!(find(&calendar, oct(17), &rules).mark, Mark::Start);
    assert_eq!(find(&calendar, oct(20), &rules).mark, Mark::End);
    calendar.on(Input::Press(oct(17)), &rules);
    assert_eq!(calendar.value(), &range(oct(17), oct(20)));
}

#[test]
fn a_range_keeps_its_start_through_an_end_the_rules_refuse() {
    let taken = |date| date == oct(21);
    let rules = Rules {
        min_days: 3,
        max_days: Some(5),
        unavailable: &taken,
        ..rules()
    };
    let mut calendar = empty_range(&rules);
    calendar.on(Input::Press(oct(16)), &rules);
    let access = |calendar: &Calendar, at| find(calendar, oct(at), &rules).access;
    for at in [14, 16, 18, 20] {
        assert_eq!(access(&calendar, at), Access::Open, "{at}");
    }
    for at in [11, 15, 17, 22, 31] {
        assert_eq!(access(&calendar, at), Access::Refused, "{at}");
    }
    assert_eq!(access(&calendar, 21), Access::Unavailable);
    for at in [17, 21, 23] {
        let refused = calendar.on(Input::Press(oct(at)), &rules);
        assert!(!refused.changed && !refused.picked);
        assert_eq!(calendar.range_start(), Some(oct(16)));
    }
    calendar.on(Input::Press(oct(18)), &rules);
    assert_eq!(calendar.value(), &range(oct(16), oct(18)));
    assert_eq!(access(&calendar, 17), Access::Open);
    calendar.on(Input::Press(oct(19)), &rules);
    calendar.on(Input::Press(oct(23)), &rules);
    assert_eq!(calendar.range_start(), Some(oct(19)));

    let across = Rules {
        across_unavailable: true,
        ..rules
    };
    calendar.on(Input::Press(oct(21)), &across);
    assert_eq!(calendar.range_start(), Some(oct(19)));
    calendar.on(Input::Press(oct(23)), &across);
    assert_eq!(calendar.value(), &range(oct(19), oct(23)));
}

#[test]
fn a_range_over_another_month_stops_at_an_unavailable_day_out_of_view() {
    let taken = |date| date == day("2026-11-20");
    let rules = Rules {
        unavailable: &taken,
        ..rules()
    };
    let mut calendar = empty_range(&rules);
    calendar.on(Input::Press(oct(16)), &rules);
    calendar.on(show(month(2026, 12)), &rules);
    let december = find(&calendar, day("2026-12-10"), &rules);
    assert_eq!(december.access, Access::Refused);
}

#[test]
fn unavailable_days_take_focus_but_no_press() {
    let weekend = |date: Date| matches!(date.weekday(), Weekday::Sunday | Weekday::Saturday);
    let rules = Rules {
        unavailable: &weekend,
        ..rules()
    };
    let mut calendar = single("2026-10-16");
    assert_eq!(
        calendar.on(arrow(Arrow::Right), &rules).focus,
        Some(oct(17))
    );
    let saturday = find(&calendar, oct(17), &rules);
    assert_eq!(saturday.access, Access::Unavailable);
    assert!(saturday.stop && saturday.label(&ENGLISH).ends_with(", unavailable"));
    assert!(!calendar.on(Input::Pick, &rules).changed);
    let pressed = calendar.on(Input::Press(oct(18)), &rules);
    assert_eq!((pressed.changed, pressed.focus), (false, Some(oct(18))));
}

#[test]
fn a_day_of_another_month_is_picked_and_shown() {
    let (mut calendar, rules) = (single("2026-09-15"), rules());
    let pressed = calendar.on(Input::Press(oct(1)), &rules);
    assert!(pressed.changed);
    assert_eq!(pressed.month, Some(month(2026, 10)));
    assert_eq!(pressed.focus, Some(oct(1)));

    let taken = Rules {
        unavailable: &|date| date == day("2026-09-28"),
        ..rules
    };
    let pressed = calendar.on(Input::Press(day("2026-09-28")), &taken);
    assert_eq!((pressed.changed, calendar.month()), (false, month(2026, 9)));

    let min = Rules {
        min: Some(day("2026-09-29")),
        ..rules
    };
    let mut calendar = single("2026-10-16");
    let pressed = calendar.on(Input::Press(day("2026-09-28")), &min);
    assert_eq!((pressed.month, pressed.focus), (None, None));
}

#[test]
fn two_months_show_each_day_once() {
    let rules = Rules {
        months: 2,
        ..rules()
    };
    let mut calendar = Calendar::new(Value::Single(None), &rules);
    assert_eq!(
        calendar.heading(&rules, &ENGLISH),
        "October – November 2026"
    );
    assert!(find(&calendar, day("2026-09-27"), &rules).outside);
    assert!(find(&calendar, day("2026-12-05"), &rules).outside);
    assert!(!find(&calendar, oct(31), &rules).outside);
    assert!(!find(&calendar, day("2026-11-01"), &rules).outside);

    calendar.on(Input::Press(oct(31)), &rules);
    let moved = calendar.on(arrow(Arrow::Right), &rules);
    assert_eq!((moved.focus, moved.month), (Some(day("2026-11-01")), None));
    let turned = calendar.on(key(Key::PageDown), &rules);
    assert_eq!(turned.month, Some(month(2026, 11)));
    assert_eq!(turned.focus, Some(day("2026-12-01")));

    let hidden = Rules {
        outside_days: false,
        ..rules
    };
    let weeks = calendar.weeks(month(2026, 11), &hidden);
    assert!(weeks.iter().flatten().flatten().all(|day| !day.outside));
}

#[test]
fn months_turn_only_as_far_as_a_day_needs_or_by_whole_pages() {
    let shown = |months, turn, date: &str| {
        let rules = Rules {
            months,
            turn,
            ..rules()
        };
        let mut calendar = single("2026-10-16");
        calendar.reveal(day(date), &rules);
        assert_eq!(calendar.stop(&rules), Some(day(date)));
        calendar.month()
    };
    assert_eq!(shown(1, Turn::Month, "2026-11-01"), month(2026, 11));
    assert_eq!(shown(2, Turn::Month, "2026-11-01"), month(2026, 10));
    assert_eq!(shown(2, Turn::Month, "2026-12-01"), month(2026, 11));
    assert_eq!(shown(2, Turn::Page, "2026-12-01"), month(2026, 12));
    assert_eq!(shown(2, Turn::Page, "2026-09-30"), month(2026, 8));
    let pages = Rules {
        months: 2,
        turn: Turn::Page,
        ..rules()
    };
    let turned = single("2026-10-16").on(Input::Turn(Way::Back), &pages);
    assert_eq!(turned.month, Some(month(2026, 8)));
}

#[test]
fn month_and_year_options_follow_the_limits() {
    let rules = Rules {
        min: Some(day("2024-03-10")),
        max: Some(day("2026-11-02")),
        ..rules()
    };
    let mut calendar = Calendar::new(Value::Single(None), &rules);
    let months = calendar.month_options(0, &rules);
    assert_eq!(months.len(), 12);
    assert!(months[9].current);
    let off = months.iter().filter(|option| !option.enabled);
    assert_eq!(
        off.map(|option| option.month.number()).collect::<Vec<_>>(),
        [12]
    );
    let years = calendar.year_options(0, &rules);
    let numbers: Vec<u16> = years.iter().map(|option| option.month.year()).collect();
    assert_eq!(numbers, [2024, 2025, 2026]);
    assert!(years[2].current && years.iter().all(|option| option.enabled));

    calendar.on(show(month(2026, 2)), &rules);
    let first = calendar.year_options(0, &rules)[0];
    assert_eq!(first.month, month(2024, 3));
    calendar.on(show(first.month), &rules);
    assert_eq!(calendar.month(), month(2024, 3));
    let stopped = calendar.on(show(month(2030, 8)), &rules);
    assert_eq!(stopped.month, Some(month(2026, 11)));

    let open = Rules::new(day("1990-06-01"));
    let years = Calendar::new(Value::Single(None), &open).year_options(0, &open);
    assert_eq!(years[0].month.year(), 1980);
    assert_eq!(years.last().unwrap().month.year(), 2000);
}

#[test]
fn each_month_side_by_side_has_its_own_options() {
    let rules = Rules {
        months: 2,
        min: Some(day("2025-12-10")),
        max: Some(day("2027-11-02")),
        ..rules()
    };
    let mut calendar = single("2026-12-16");
    let second = calendar.month_options(1, &rules);
    assert!(second[0].current && second[0].month == month(2027, 1));
    let years = calendar.year_options(1, &rules);
    let numbers: Vec<u16> = years.iter().map(|option| option.month.year()).collect();
    assert_eq!(numbers, [2025, 2026, 2027]);
    // The second month cannot be the very first one.
    assert!(!years[0].enabled && years[1].enabled);

    // What is chosen shows where it was chosen.
    let march = second[2].month;
    let shown = calendar.on(
        Input::Show {
            month: march,
            at: 1,
        },
        &rules,
    );
    assert_eq!(shown.month, Some(month(2027, 2)));
    assert_eq!(calendar.shown(&rules)[1], month(2027, 3));
    let first = calendar.year_options(0, &rules)[1].month;
    calendar.on(show(first), &rules);
    assert_eq!(calendar.shown(&rules), [month(2026, 2), month(2026, 3)]);
}

#[test]
fn rules_tell_what_is_wrong_with_a_value() {
    let taken = |date: Date| date == oct(20);
    let rules = Rules {
        min: Some(oct(5)),
        max: Some(oct(28)),
        min_days: 2,
        max_days: Some(7),
        unavailable: &taken,
        ..rules()
    };
    let one = |date| rules.problem(&Value::Single(Some(date)));
    assert_eq!(one(oct(4)), Some(Problem::BeforeMin));
    assert_eq!(one(oct(29)), Some(Problem::AfterMax));
    assert_eq!(one(oct(20)), Some(Problem::Unavailable));
    assert_eq!(one(oct(21)), None);
    assert_eq!(rules.problem(&Value::Single(None)), None);
    for (from, to, problem) in [
        (4, 8, Some(Problem::BeforeMin)),
        (26, 30, Some(Problem::AfterMax)),
        (6, 6, Some(Problem::TooShort)),
        (6, 14, Some(Problem::TooLong)),
        (18, 22, Some(Problem::Unavailable)),
        (6, 12, None),
    ] {
        let value = range(oct(from), oct(to));
        assert_eq!(rules.problem(&value), problem, "{from} to {to}");
        assert_eq!(rules.allow(&value), problem.is_none());
    }
}

#[test]
fn a_refused_value_changes_nothing_but_focus() {
    let rules = rules();
    let no = |_: Change<'_>| false;
    let mut calendar = single("2026-10-16");
    let refused = calendar.on_if(Input::Press(oct(20)), &rules, no);
    assert!(!refused.changed && !refused.picked);
    assert_eq!(calendar.value(), &Value::Single(Some(oct(16))));
    assert_eq!(calendar.stop(&rules), Some(oct(20)));
    let clear = calendar.on_if(Input::Press(oct(16)), &rules, no);
    assert!(!clear.changed && !clear.picked);

    let mut calendar = empty_range(&rules);
    calendar.on(Input::Press(oct(16)), &rules);
    calendar.on_if(Input::Press(oct(20)), &rules, no);
    assert_eq!(calendar.value(), &Value::Range(None));
    assert_eq!(calendar.range_start(), Some(oct(16)));
}

#[test]
fn a_refused_month_keeps_focus_in_view() {
    let rules = rules();
    let mut calendar = single("2026-10-31");
    let refused = calendar.on_if(arrow(Arrow::Right), &rules, |change| {
        assert_eq!(change, Change::Month(month(2026, 11)));
        false
    });
    assert!(refused.handled && refused.focus.is_none() && refused.month.is_none());
    assert_eq!(calendar.stop(&rules), Some(oct(31)));

    // An app that holds the month passes the next one later, and focus follows.
    calendar.on(arrow(Arrow::Right), &rules);
    calendar.set_month(month(2026, 10));
    assert_eq!(calendar.stop(&rules), Some(oct(31)));
    calendar.set_month(month(2026, 11));
    assert_eq!(calendar.stop(&rules), Some(day("2026-11-01")));
}

#[test]
fn a_value_from_the_app_wins_and_the_same_one_keeps_a_half_picked_range() {
    let rules = rules();
    let mut calendar = single("2026-10-16");
    calendar.on(Input::Press(oct(20)), &rules);
    calendar.set_value(Value::Single(Some(oct(16))));
    assert_eq!(find(&calendar, oct(16), &rules).mark, Mark::Selected);

    let held = range(oct(5), oct(7));
    let mut calendar = Calendar::new(held.clone(), &rules);
    calendar.on(Input::Press(oct(16)), &rules);
    calendar.set_value(held);
    assert_eq!(calendar.range_start(), Some(oct(16)));
    calendar.set_value(Value::Range(None));
    assert_eq!(calendar.range_start(), None);

    let mut calendar = Calendar::new(Value::Multiple(vec![oct(1), oct(2)]), &rules);
    let before = calendar.clone();
    calendar.set_value(Value::Multiple(vec![oct(2), oct(1)]));
    assert_eq!(calendar, before);
}

#[test]
fn a_popup_starts_over_on_the_selection() {
    let rules = rules();
    let mut calendar = Calendar::new(range(oct(5), oct(7)), &rules);
    calendar.on(Input::Press(oct(16)), &rules);
    calendar.on(shifted(Key::PageDown), &rules);
    calendar.restart(&rules);
    assert_eq!(calendar.range_start(), None);
    assert_eq!(calendar.month(), month(2026, 10));
    assert_eq!(calendar.stop(&rules), Some(oct(5)));
}

#[test]
fn rules_tell_whether_people_could_pick_a_value() {
    let rules = Rules {
        min: Some(oct(5)),
        unavailable: &|date| date == oct(24),
        limit: Some(1),
        max_days: Some(4),
        ..rules()
    };
    let one = |at| Value::Single(Some(oct(at)));
    assert!(!rules.allow(&one(1)) && !rules.allow(&one(24)) && rules.allow(&one(23)));
    assert!(!rules.allow(&Value::Multiple(vec![oct(6), oct(7)])));
    assert!(rules.allow(&range(oct(20), oct(23))));
    assert!(!rules.allow(&range(oct(19), oct(23))));
    assert!(!rules.allow(&range(oct(23), oct(25))));
    assert!(rules.allow(&Value::Single(None)));
    let required = Rules {
        required: true,
        ..rules
    };
    assert!(!required.allow(&Value::Single(None)));
    let locked = Rules {
        status: Status::ReadOnly,
        ..rules
    };
    assert!(!locked.allow(&one(23)));
}

#[test]
fn a_disabled_calendar_is_out_of_reach_and_a_read_only_one_can_be_read() {
    let off = Rules {
        status: Status::Disabled,
        ..rules()
    };
    let mut calendar = Calendar::new(Value::Single(None), &off);
    assert_eq!(calendar.stop(&off), None);
    for input in [
        Input::Press(oct(20)),
        Input::Pick,
        Input::Turn(Way::Ahead),
        arrow(Arrow::Right),
    ] {
        assert_eq!(calendar.on(input, &off), Outcome::default());
    }
    assert_eq!(find(&calendar, oct(20), &off).access, Access::Disabled);
    assert!(
        calendar
            .month_options(0, &off)
            .iter()
            .all(|option| !option.enabled)
    );

    let locked = Rules {
        status: Status::ReadOnly,
        ..rules()
    };
    let pressed = calendar.on(Input::Press(oct(20)), &locked);
    assert_eq!((pressed.changed, pressed.focus), (false, Some(oct(20))));
    assert!(
        calendar
            .on(Input::Turn(Way::Ahead), &locked)
            .month
            .is_some()
    );
}

#[test]
fn a_day_that_stops_being_allowed_gives_up_the_tab_stop() {
    let mut calendar = single("2026-10-16");
    calendar.on(Input::Focus(oct(25)), &rules());
    assert_eq!(calendar.stop(&rules()), Some(oct(25)));
    let shorter = Rules {
        max: Some(oct(20)),
        ..rules()
    };
    assert_eq!(calendar.stop(&shorter), Some(oct(16)));
}

#[test]
fn weeks_are_numbered_by_their_thursday() {
    let numbers = |calendar: &Calendar, rules: &Rules<'_>| {
        let weeks = calendar.weeks(calendar.month(), rules);
        weeks.iter().map(week_number).collect::<Vec<_>>()
    };
    let calendar = single("2026-01-16");
    let sunday = numbers(&calendar, &rules());
    assert_eq!(sunday, [1, 2, 3, 4, 5].map(Some));
    let bare = Rules {
        outside_days: false,
        weeks: Weeks::Six,
        first_weekday: Weekday::Monday,
        ..rules()
    };
    // The last week has no days to draw.
    let monday = numbers(&calendar, &bare);
    assert_eq!(monday, [Some(1), Some(2), Some(3), Some(4), Some(5), None]);
}

#[test]
fn turned_months_and_picked_ranges_are_announced() {
    let (mut calendar, rules) = (empty_range(&rules()), rules());
    let mut say = |input| {
        let outcome = calendar.on(input, &rules);
        calendar.announcement(&outcome, &rules, &ENGLISH)
    };
    assert_eq!(say(arrow(Arrow::Right)), None);
    let start = say(Input::Press(oct(30)));
    assert_eq!(start.as_deref(), Some("Oct 30, 2026, start of range"));
    let turned = say(Input::Turn(Way::Ahead));
    assert_eq!(turned.as_deref(), Some("November 2026"));
    let picked = say(Input::Press(day("2026-12-02")));
    assert_eq!(
        picked.as_deref(),
        Some("December 2026. Oct 30, 2026 \u{2013} Dec 2, 2026")
    );
    let mut one = single("2026-10-16");
    let outcome = one.on(Input::Press(oct(20)), &rules);
    assert_eq!(one.announcement(&outcome, &rules, &ENGLISH), None);
}
