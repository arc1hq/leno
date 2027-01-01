// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::*;

fn iso(text: &str) -> Value {
    let date = text.parse().map(Value::Date);
    let time = || text.parse().map(Value::Time);
    let both = || text.parse().map(Value::DateTime);
    date.or_else(|_| time()).or_else(|_| both()).unwrap()
}

fn rules() -> Rules {
    Rules::new("2026-10-16".parse().unwrap())
}

fn format(pattern: &str) -> Format {
    Format::new(pattern).unwrap()
}

fn field(pattern: &str, value: &str) -> DateField {
    let value = (!value.is_empty()).then(|| iso(value));
    DateField::new(format(pattern), value)
}

fn us(value: &str) -> DateField {
    field("MM/dd/yyyy", value)
}

fn at(mut field: DateField, part: Part) -> DateField {
    field.on(Input::Focus(part), &rules());
    field
}

fn value(field: &DateField) -> Option<String> {
    field.value().map(|value| value.to_string())
}

fn shown(field: &DateField) -> String {
    let text = |piece| match piece {
        Piece::Text(text) => text,
        Piece::Segment(segment) => segment.text,
    };
    field.pieces(&ENGLISH).into_iter().map(text).collect()
}

fn segment(field: &DateField, part: Part) -> Segment {
    let found = field
        .pieces(&ENGLISH)
        .into_iter()
        .find_map(|piece| match piece {
            Piece::Segment(segment) if segment.part == part => Some(segment),
            Piece::Segment(_) | Piece::Text(_) => None,
        });
    found.unwrap()
}

/// Type one character at a time and count the values reported.
fn type_in(field: &mut DateField, text: &str) -> usize {
    let typed = text.chars().map(|c| {
        let text = c.to_string();
        field.on(Input::Type(&text), &rules()).changed
    });
    typed.filter(|changed| *changed).count()
}

fn press(field: &mut DateField, key: Key) -> Outcome {
    field.on(Input::Key(KeyEvent::new(key)), &rules())
}

const UP: Key = Key::Arrow(Arrow::Up);
const DOWN: Key = Key::Arrow(Arrow::Down);
const LEFT: Key = Key::Arrow(Arrow::Left);
const RIGHT: Key = Key::Arrow(Arrow::Right);

#[test]
fn a_format_gives_the_order_the_separators_and_the_clock() {
    for (pattern, text) in [
        ("MM/dd/yyyy", "11/02/2026"),
        ("dd.MM.yyyy", "02.11.2026"),
        ("d. M. y", "2. 11. 2026"),
        ("yyyy年M月d日", "2026年11月2日"),
        ("\u{200f}dd\u{200f}/MM/yyyy", "02/11/2026"),
        ("M/d/y, h:mm a", "11/2/2026, 2:05 PM"),
        ("dd/MM/yyyy 'at' HH:mm:ss", "02/11/2026 at 14:05:09"),
        ("HH 'o''clock'", "14 o'clock"),
        ("a hh:mm", "PM 02:05"),
    ] {
        assert_eq!(
            shown(&field(pattern, "2026-11-02T14:05:09")),
            text,
            "{pattern}"
        );
    }
}

#[test]
fn a_pattern_that_makes_no_date_or_time_is_refused() {
    for pattern in [
        "",
        "/",
        "MM/yyyy",
        "dd/dd/yyyy",
        "dd MMM yyyy",
        "HH:mm a",
        "hh:mm",
        "mm:ss",
        "HH:ss",
        "dd/MM/yyyy a",
        "dd/MM/yyyy mm",
        "dd/MM/yyyy q",
        "HH 'open",
    ] {
        assert_eq!(Format::new(pattern), None, "{pattern}");
    }
}

#[test]
fn the_built_in_formats_match_their_patterns() {
    assert_eq!(Format::date(), format("MM/dd/yyyy"));
    assert_eq!(Format::time(), format("hh:mm a"));
    assert_eq!(Format::date_time(), format("MM/dd/yyyy, hh:mm a"));
    assert_eq!(Format::iso_date(), format("yyyy-MM-dd"));
    assert_eq!(Format::time_24(), format("HH:mm"));
    assert_eq!(Format::time().with_seconds(), format("hh:mm:ss a"));
    assert_eq!(
        Format::time_24().with_seconds().with_seconds(),
        format("HH:mm:ss")
    );
    assert_eq!(Format::date().with_seconds(), Format::date());
}

#[test]
fn only_a_date_with_direction_marks_reads_from_the_right() {
    for (pattern, rtl) in [
        ("d\u{200f}/M\u{200f}/y", true),
        ("d\u{200f}/M\u{200f}/y, H:mm", false),
        ("dd.MM.yyyy", false),
    ] {
        assert_eq!(format(pattern).is_rtl(), rtl, "{pattern}");
    }
}

#[test]
fn typing_fills_a_part_and_moves_on_once_it_is_done() {
    let mut field = us("");
    assert_eq!(shown(&field), "mm/dd/yyyy");
    let first = field.on(Input::Type("1"), &rules());
    assert_eq!((first.focus, shown(&field).as_str()), (None, "1/dd/yyyy"));
    let second = field.on(Input::Type("1"), &rules());
    assert_eq!(second.focus, Some(Part::Day));
    assert_eq!(field.on(Input::Type("4"), &rules()).focus, Some(Part::Year));
    assert_eq!(type_in(&mut field, "2026"), 1);
    assert_eq!(value(&field).unwrap(), "2026-11-04");
    assert_eq!(shown(&field), "11/04/2026");
}

#[test]
fn a_digit_that_leaves_no_room_for_another_finishes_its_part() {
    for (pattern, digit, moves) in [
        ("MM/dd/yyyy", "1", false),
        ("MM/dd/yyyy", "4", true),
        ("HH:mm", "3", true),
        ("HH:mm", "2", false),
        ("hh:mm a", "2", true),
        ("hh:mm a", "1", false),
    ] {
        let typed = field(pattern, "").on(Input::Type(digit), &rules());
        assert_eq!(typed.focus.is_some(), moves, "{digit} in {pattern}");
    }
}

#[test]
fn a_digit_that_does_not_fit_starts_the_part_over_and_a_zero_waits() {
    let mut month = us("");
    type_in(&mut month, "15");
    assert_eq!(shown(&month), "05/dd/yyyy");
    let mut day = at(us(""), Part::Day);
    type_in(&mut day, "0");
    assert_eq!(shown(&day), "mm/0/yyyy");
    assert_eq!(segment(&day, Part::Day).value, None);
    type_in(&mut day, "7");
    assert_eq!(shown(&day), "mm/07/yyyy");
}

#[test]
fn separators_move_on_once_and_only_from_a_filled_part() {
    let mut field = us("");
    assert_eq!(field.on(Input::Type("/"), &rules()).focus, None);
    type_in(&mut field, "1/");
    assert_eq!(field.active(), Part::Day);
    // The day passes focus on by itself, so its slash is only a habit.
    type_in(&mut field, "25/");
    assert_eq!(field.active(), Part::Year);
    type_in(&mut field, "2026");
    assert_eq!(value(&field).unwrap(), "2026-01-25");

    // The focus event that follows a move does not change that.
    let mut full = us("2026-11-02");
    type_in(&mut full, "05");
    full.on(Input::Focus(Part::Day), &rules());
    full.on(Input::Type("/"), &rules());
    assert_eq!(full.active(), Part::Day);

    let mut whole = us("");
    assert_eq!(
        whole.on(Input::Type("12/25/2026"), &rules()).focus,
        Some(Part::Year)
    );
    assert_eq!(value(&whole).unwrap(), "2026-12-25");
    let mut japanese = self::field("y年M月d日", "");
    japanese.on(Input::Type("２０２６年１月７日"), &rules());
    assert_eq!(value(&japanese).unwrap(), "2026-01-07");
}

#[test]
fn a_year_of_two_digits_gets_its_century_when_it_is_left() {
    for (typed, year) in [
        ("26", "2026"),
        ("70", "1970"),
        ("00", "2000"),
        ("7", "2007"),
    ] {
        let mut field = us("2026-11-02");
        field.on(Input::Focus(Part::Year), &rules());
        assert_eq!(type_in(&mut field, typed), 0);
        assert_eq!(value(&field).unwrap(), "2026-11-02");
        field.on(Input::Blur, &rules());
        assert_eq!(value(&field).unwrap(), format!("{year}-11-02"));
    }
    let mut field = at(us("2026-11-02"), Part::Year);
    type_in(&mut field, "0026");
    assert_eq!(value(&field).unwrap(), "0026-11-02");
}

#[test]
fn arrows_step_a_part_and_move_between_parts() {
    let mut field = at(us("2026-11-02"), Part::Day);
    assert!(press(&mut field, UP).changed);
    assert_eq!(value(&field).unwrap(), "2026-11-03");
    press(&mut field, Key::PageDown);
    assert_eq!(value(&field).unwrap(), "2026-11-26");
    press(&mut field, Key::Home);
    assert_eq!(value(&field).unwrap(), "2026-11-01");
    press(&mut field, Key::End);
    assert_eq!(value(&field).unwrap(), "2026-11-30");
    assert_eq!(press(&mut field, RIGHT).focus, Some(Part::Year));
    let end = press(&mut field, RIGHT);
    assert!(end.handled && end.focus.is_none());
    press(&mut field, LEFT);
    press(&mut field, LEFT);
    assert_eq!(field.active(), Part::Month);
}

#[test]
fn left_and_right_follow_the_direction_of_the_text() {
    let mut field = at(us("2026-11-02"), Part::Day);
    let mut left = KeyEvent::new(LEFT);
    left.rtl = true;
    assert_eq!(field.on(Input::Key(left), &rules()).focus, Some(Part::Year));
}

#[test]
fn shortcuts_and_other_keys_are_left_to_the_host() {
    let mut field = us("2026-11-02");
    let mut open = KeyEvent::new(DOWN);
    open.modifiers.alt = true;
    let mut word = KeyEvent::new(LEFT);
    word.modifiers.command = true;
    for event in [open, word, KeyEvent::new(Key::Other)] {
        assert_eq!(field.on(Input::Key(event), &rules()), Outcome::default());
    }
}

#[test]
fn a_step_wraps_within_its_part() {
    let mut field = at(
        self::field("yyyy-MM-dd HH:mm", "2026-12-31T23:59"),
        Part::Minute,
    );
    press(&mut field, UP);
    assert_eq!(value(&field).unwrap(), "2026-12-31T23:00:00");
    field.on(Input::Focus(Part::Month), &rules());
    press(&mut field, UP);
    assert_eq!(value(&field).unwrap(), "2026-01-31T23:00:00");
    press(&mut field, UP);
    assert_eq!(value(&field).unwrap(), "2026-02-28T23:00:00");
    field.on(Input::Focus(Part::Hour), &rules());
    press(&mut field, Key::PageUp);
    assert_eq!(value(&field).unwrap(), "2026-02-28T02:00:00");
}

#[test]
fn an_empty_part_starts_from_today_or_from_the_end_it_comes_from() {
    let mut date = us("");
    press(&mut date, UP);
    press(&mut date, RIGHT);
    press(&mut date, DOWN);
    press(&mut date, RIGHT);
    press(&mut date, UP);
    assert_eq!(value(&date).unwrap(), "2026-10-16");

    let mut minute = at(field("HH:mm", ""), Part::Minute);
    press(&mut minute, DOWN);
    assert_eq!(segment(&minute, Part::Minute).value, Some(59));
    let mut hour = field("HH:mm", "");
    press(&mut hour, UP);
    assert_eq!(segment(&hour, Part::Hour).value, Some(0));
}

#[test]
fn backspace_empties_a_part_then_moves_back() {
    let mut field = at(us("2026-11-02"), Part::Day);
    let emptied = field.on(Input::Backspace, &rules());
    assert!(emptied.changed && field.value().is_none());
    assert!(segment(&field, Part::Day).empty);
    let moved = field.on(Input::Backspace, &rules());
    assert_eq!((moved.changed, moved.focus), (false, Some(Part::Month)));

    field.on(Input::Focus(Part::Year), &rules());
    type_in(&mut field, "20");
    field.on(Input::Backspace, &rules());
    assert_eq!(shown(&field), "11/dd/2");
    field.on(Input::Backspace, &rules());
    assert_eq!(shown(&field), "11/dd/yyyy");
    assert_eq!(field.active(), Part::Year);
}

#[test]
fn delete_and_clear_empty_without_moving() {
    let mut field = at(us("2026-11-02"), Part::Day);
    assert!(field.on(Input::Delete, &rules()).changed);
    assert!(!field.on(Input::Delete, &rules()).changed);
    assert_eq!(shown(&field), "11/dd/2026");
    let cleared = field.on(Input::Clear, &rules());
    assert!(!cleared.changed && cleared.focus.is_none() && field.is_empty());
    assert_eq!(field.text(&ENGLISH), None);
    assert!(us("2026-11-02").on(Input::Clear, &rules()).changed);
}

#[test]
fn february_29_stays_while_its_leap_year_is_typed() {
    for (pattern, digits, want) in [
        ("MM/dd/yyyy", "02292028", "2028-02-29"),
        ("dd/MM/yyyy", "29022028", "2028-02-29"),
        ("MM/dd/yyyy", "02292027", "2027-02-28"),
        ("dd/MM/yyyy", "31022028", "2028-02-29"),
    ] {
        let mut field = field(pattern, "");
        type_in(&mut field, digits);
        assert_eq!(value(&field).unwrap(), want);
    }
    let mut field = at(us("2028-02-29"), Part::Year);
    type_in(&mut field, "2032");
    assert_eq!(value(&field).unwrap(), "2032-02-29");
    let mut month = us("2028-01-31");
    press(&mut month, UP);
    assert_eq!(value(&month).unwrap(), "2028-02-29");
}

#[test]
fn a_12_hour_clock_keeps_its_half_of_the_day_apart() {
    for (time, text) in [
        ("00:30", "12:30 AM"),
        ("12:30", "12:30 PM"),
        ("13:05", "01:05 PM"),
    ] {
        let field = field("hh:mm a", time);
        assert_eq!(shown(&field), text);
        assert_eq!(value(&field).unwrap(), format!("{time}:00"));
    }
    let mut night = field("hh:mm a", "");
    type_in(&mut night, "1200");
    assert_eq!(night.value(), None);
    assert_eq!(night.problem(&rules()), Some(Problem::Partial));
    type_in(&mut night, "a");
    assert_eq!(value(&night).unwrap(), "00:00:00");
    press(&mut night, UP);
    assert_eq!(value(&night).unwrap(), "12:00:00");

    // A letter works from any part, and a digit means nothing to AM and PM.
    let mut field = field("hh:mm a", "09:30");
    let typed = field.on(Input::Type("p"), &rules());
    assert_eq!(
        (typed.focus, value(&field).unwrap().as_str()),
        (None, "21:30:00")
    );
    let mut field = at(field, Part::Period);
    assert!(!field.on(Input::Type("1"), &rules()).changed);
}

#[test]
fn letters_choose_a_half_of_the_day_in_the_language_or_in_english() {
    let periods = |am: &'static str, pm: &'static str| Names {
        periods: [am.into(), pm.into()],
        ..Names::default()
    };
    for (names, letter, want) in [
        (periods("PG", "PTG"), "p", "21:30:00"),
        (periods("PG", "PTG"), "a", "09:30:00"),
        (periods("π.μ.", "μ.μ."), "μ", "21:30:00"),
        (periods("午前", "午後"), "p", "21:30:00"),
    ] {
        let rules = Rules {
            names: Some(Rc::new(names)),
            ..rules()
        };
        let mut field = field("a hh:mm", "09:30");
        field.on(Input::Type(letter), &rules);
        assert_eq!(value(&field).unwrap(), want);
    }
}

#[test]
fn typing_a_time_on_a_24_hour_clock() {
    let mut field = field("HH:mm", "");
    type_in(&mut field, "930");
    assert_eq!(value(&field).unwrap(), "09:30:00");
}

#[test]
fn a_waiting_digit_settles_on_return_blur_and_a_move() {
    for input in [
        Input::Commit,
        Input::Blur,
        Input::Focus(Part::Hour),
        Input::Key(KeyEvent::new(LEFT)),
    ] {
        let mut field = at(field("HH:mm", "09:30"), Part::Minute);
        assert_eq!(type_in(&mut field, "4"), 0);
        assert_eq!(value(&field).unwrap(), "09:30:00");
        assert!(field.on(input, &rules()).changed);
        assert_eq!(value(&field).unwrap(), "09:04:00");
    }
}

#[test]
fn a_part_has_what_a_spin_button_reports() {
    let field = us("2026-11-02");
    let month = segment(&field, Part::Month);
    assert_eq!(month.name, "month");
    assert_eq!((month.value, month.min, month.max), (Some(11), 1, 12));
    assert_eq!(month.value_text, "November");
    assert!(month.active && !segment(&field, Part::Day).active);
    let day = segment(&field, Part::Day);
    assert_eq!((day.max, day.value_text.as_str()), (30, "2"));
    let empty = segment(&us(""), Part::Year);
    assert_eq!((empty.value, empty.value_text.as_str()), (None, "empty"));
    assert_eq!(field.text(&ENGLISH).unwrap(), "11/02/2026");
}

#[test]
fn a_value_takes_the_shape_of_its_format() {
    for (pattern, given, want) in [
        ("yyyy-MM-dd", "2026-11-02T14:30:15", Some("2026-11-02")),
        (
            "yyyy-MM-dd HH:mm",
            "2026-11-02",
            Some("2026-11-02T00:00:00"),
        ),
        (
            "yyyy-MM-dd HH:mm",
            "2026-11-02T14:30:15",
            Some("2026-11-02T14:30:00"),
        ),
        ("HH:mm:ss", "14:30:15", Some("14:30:15")),
        ("HH", "14:30:15", Some("14:00:00")),
        ("yyyy-MM-dd", "14:30", None),
        ("HH:mm", "2026-11-02", None),
    ] {
        assert_eq!(value(&field(pattern, given)).as_deref(), want, "{given}");
    }
}

#[test]
fn limits_make_a_problem_and_a_date_alone_takes_its_whole_day() {
    let problem = |pattern, value: &str, min: &str, max: &str| {
        let limit = |text: &str| (!text.is_empty()).then(|| iso(text));
        let rules = Rules {
            min: limit(min),
            max: limit(max),
            unavailable: Some(Rc::new(|date| date == "2026-11-10".parse().unwrap())),
            ..rules()
        };
        field(pattern, value).problem(&rules)
    };
    let date = "MM/dd/yyyy";
    let both = "yyyy-MM-dd HH:mm";
    assert_eq!(
        problem(date, "2026-11-02", "2026-11-05", ""),
        Some(Problem::BeforeMin)
    );
    assert_eq!(problem(date, "2026-11-06", "2026-11-05", ""), None);
    assert_eq!(
        problem(date, "2026-11-10", "", ""),
        Some(Problem::Unavailable)
    );
    assert_eq!(problem(date, "", "2026-11-05", ""), None);
    assert_eq!(problem(both, "2026-12-31T23:59", "", "2026-12-31"), None);
    let past = problem(both, "2027-01-01T00:00", "", "2026-12-31");
    assert_eq!(past, Some(Problem::AfterMax));
    let early = problem(both, "2026-12-31T08:00", "09:00", "");
    assert_eq!(early, Some(Problem::BeforeMin));
    assert_eq!(
        problem("HH:mm", "18:00", "", "17:30"),
        Some(Problem::AfterMax)
    );
    let to_the_minute = problem(both, "2026-12-31T09:00", "2026-12-31T09:30", "");
    assert_eq!(to_the_minute, Some(Problem::BeforeMin));
}

#[test]
fn the_end_of_a_range_starts_no_earlier_than_its_start() {
    let end = |min: &str, start: &str| {
        let limit = |text: &str| (!text.is_empty()).then(|| iso(text));
        let rules = Rules {
            min: limit(min),
            ..rules()
        };
        rules.starting(limit(start)).min
    };
    assert_eq!(end("2026-11-05", "2026-11-09"), Some(iso("2026-11-09")));
    assert_eq!(end("2026-11-05", "2026-11-02"), Some(iso("2026-11-05")));
    assert_eq!(end("", "2026-11-02"), Some(iso("2026-11-02")));
    assert_eq!(end("2026-11-05", ""), Some(iso("2026-11-05")));
    // From 22:00 to 06:00 is a night.
    assert_eq!(end("05:00", "22:00"), Some(iso("05:00")));
}

#[test]
fn a_limit_reads_as_the_field_does() {
    let read = |pattern, min: &str| {
        let rules = Rules {
            min: Some(iso(min)),
            ..rules()
        };
        assert_eq!(rules.limit(Problem::AfterMax, &format(pattern)), None);
        rules.limit(Problem::BeforeMin, &format(pattern)).unwrap()
    };
    assert_eq!(read("dd.MM.yyyy", "2026-11-05"), "05.11.2026");
    assert_eq!(read("dd.MM.yyyy", "2026-11-05T09:30"), "05.11.2026");
    assert_eq!(read("HH:mm", "09:30"), "09:30");
    let both = "MM/dd/yyyy, hh:mm a";
    assert_eq!(read(both, "2026-11-05T09:30"), "11/05/2026, 09:30 AM");
    assert_eq!(read(both, "2026-11-05"), "Nov 5, 2026");
    assert_eq!(read(both, "09:30"), "09:30 AM");
}

#[test]
fn a_refused_value_puts_the_field_back() {
    let rules = rules();
    let mut field = at(us("2026-11-02"), Part::Day);
    field.on_if(Input::Type("0"), &rules, |_| false);
    let typed = field.on_if(Input::Type("5"), &rules, |next| {
        assert_eq!(next, Some(iso("2026-11-05")));
        false
    });
    assert!(typed.refused && !typed.changed);
    assert_eq!(shown(&field), "11/02/2026");

    // Nothing was held yet, so only the last digit goes.
    let mut field = us("");
    type_in(&mut field, "1102202");
    field.on_if(Input::Type("6"), &rules, |_| false);
    assert_eq!(
        (shown(&field).as_str(), field.value()),
        ("11/02/0202", None)
    );
}

#[test]
fn a_value_from_the_app_wins_and_the_same_one_keeps_what_is_typed() {
    let mut field = at(us("2026-11-02"), Part::Day);
    type_in(&mut field, "05");
    assert_eq!(value(&field).unwrap(), "2026-11-05");
    field.set_value(Some(iso("2026-11-02")));
    assert_eq!(shown(&field), "11/02/2026");

    let mut partial = us("");
    type_in(&mut partial, "112");
    partial.set_value(None);
    assert_eq!(shown(&partial), "11/2/yyyy");
    partial.set_value(Some(iso("2026-01-01T10:00")));
    assert_eq!(shown(&partial), "01/01/2026");
    partial.set_value(None);
    assert!(partial.is_empty());
}

#[test]
fn a_new_format_keeps_the_value_and_the_active_part() {
    let mut field = at(us("2026-11-02"), Part::Day);
    field.set_format(format("dd.MM.yyyy"));
    assert_eq!(
        (shown(&field).as_str(), field.active()),
        ("02.11.2026", Part::Day)
    );
    field.set_format(Format::time());
    assert_eq!((field.value(), field.active()), (None, Part::Hour));
}

#[test]
fn a_disabled_field_ignores_input_and_a_read_only_one_can_be_read() {
    let off = Rules {
        status: Status::Disabled,
        ..rules()
    };
    let mut field = us("2026-11-02");
    assert_eq!(field.on(Input::Type("1"), &off), Outcome::default());
    let locked = Rules {
        status: Status::ReadOnly,
        ..rules()
    };
    let right = Input::Key(KeyEvent::new(RIGHT));
    assert_eq!(field.on(right, &locked).focus, Some(Part::Day));
    for input in [
        Input::Type("1"),
        Input::Key(KeyEvent::new(UP)),
        Input::Backspace,
        Input::Delete,
        Input::Clear,
        Input::Paste("12/25/2026"),
    ] {
        let outcome = field.on(input, &locked);
        assert!(outcome.handled && !outcome.changed);
    }
    assert_eq!(value(&field).unwrap(), "2026-11-02");
}

#[test]
fn input_past_an_end_leaves_for_the_field_beside_it() {
    let mut start = at(us(""), Part::Month);
    let back = start.on(Input::Backspace, &rules());
    assert_eq!((back.leave, back.focus), (Some(Way::Back), None));
    assert_eq!(start.on(Input::Type("1"), &rules()).leave, None);
    type_in(&mut start, "1022027");
    let mut start = at(us("2026-11-02"), Part::Year);
    let typed = start.on(Input::Type("2027"), &rules());
    assert!(typed.changed && typed.leave == Some(Way::Ahead));
    assert_eq!(start.on(Input::Blur, &rules()).leave, None);

    let mut end = at(us("2026-11-05"), Part::Year);
    let entered = end.on(Input::Enter(Way::Ahead), &rules());
    assert_eq!(entered.focus, Some(Part::Month));
    // The dash typed between the two skips no part.
    type_in(&mut end, " - 12");
    assert_eq!(shown(&end), "12/05/2026");
    end.on(Input::Enter(Way::Back), &rules());
    assert_eq!(end.active(), Part::Year);
    let right = end.on(Input::Key(KeyEvent::new(RIGHT)), &rules());
    assert!(right.handled && right.leave == Some(Way::Ahead));
}

#[test]
fn a_whole_value_in_one_piece_replaces_every_part() {
    let mut field = at(us("2026-11-02"), Part::Year);
    assert!(field.on(Input::Type("2027-01-31"), &rules()).changed);
    assert_eq!(value(&field).unwrap(), "2027-01-31");
    // Text for a few parts starts at the active one.
    field.on(Input::Focus(Part::Month), &rules());
    field.on(Input::Type("04/05"), &rules());
    assert_eq!(shown(&field), "04/05/2027");
}

#[test]
fn a_part_tells_the_widest_text_it_shows() {
    let widest = |pattern, part| segment(&field(pattern, ""), part).widest(&ENGLISH);
    assert_eq!(widest("M/d/y", Part::Month), ["mm", "00"]);
    assert_eq!(widest("M/d/y", Part::Year), ["yyyy", "0000"]);
    assert_eq!(widest("h:mm a", Part::Period), ["--", "AM", "PM"]);
}

#[test]
fn placeholders_take_room_only_until_the_field_has_a_value() {
    let widest = |field: &DateField, part| segment(field, part).widest(&ENGLISH);
    let mut field = us("");
    type_in(&mut field, "1016");
    assert_eq!(widest(&field, Part::Month), ["mm", "00"]);
    type_in(&mut field, "202");
    assert_eq!(widest(&field, Part::Month), ["mm", "00"]);
    type_in(&mut field, "6");
    assert_eq!(widest(&field, Part::Month), ["00"]);
    // Typing over a part keeps it so.
    field.on(Input::Focus(Part::Month), &rules());
    type_in(&mut field, "1");
    assert_eq!(widest(&field, Part::Day), ["00"]);
    field.on(Input::Delete, &rules());
    assert_eq!(widest(&field, Part::Month), ["mm", "00"]);
}

#[test]
fn the_later_of_two_limits_counts() {
    let (day, noon) = (iso("2026-11-02"), iso("2026-11-02T12:00"));
    assert_eq!(day.later(iso("2026-11-03")), iso("2026-11-03"));
    assert_eq!(iso("2026-11-03").later(day), iso("2026-11-03"));
    assert_eq!(noon.later(iso("2026-11-02T11:00")), noon);
}

#[test]
fn a_paste_sets_the_whole_value_or_leaves_it() {
    let mut field = us("");
    let pasted = field.on(Input::Paste(" 12/25/2026\n"), &rules());
    assert!(pasted.changed && !pasted.refused);
    assert_eq!(value(&field).unwrap(), "2026-12-25");
    let refused = field.on(Input::Paste("tomorrow"), &rules());
    assert!(refused.refused && !refused.changed);
    assert_eq!(value(&field).unwrap(), "2026-12-25");
}

#[test]
fn a_refused_paste_is_a_problem_until_the_next_edit() {
    let refused = || {
        let mut field = at(us("2026-12-25"), Part::Day);
        field.on(Input::Paste("tomorrow"), &rules());
        assert_eq!(field.problem(&rules()), Some(Problem::Unreadable));
        field
    };
    // Leaving the field does not answer it, and neither does the focus it has.
    for input in [Input::Blur, Input::Focus(Part::Day)] {
        let mut field = refused();
        field.on(input, &rules());
        assert_eq!(field.problem(&rules()), Some(Problem::Unreadable));
    }
    for input in [
        Input::Key(KeyEvent::new(LEFT)),
        Input::Type("1"),
        Input::Paste("12/26/2026"),
        Input::Focus(Part::Year),
        Input::Enter(Way::Ahead),
        Input::Commit,
    ] {
        let mut field = refused();
        field.on(input, &rules());
        assert_eq!(field.problem(&rules()), None, "{input:?}");
    }
    let mut field = refused();
    field.set_value(Some(iso("2026-12-25")));
    assert_eq!(field.problem(&rules()), Some(Problem::Unreadable));
    field.set_value(Some(iso("2026-12-26")));
    assert_eq!(field.problem(&rules()), None);

    let locked = Rules {
        status: Status::ReadOnly,
        ..rules()
    };
    let mut field = us("2026-12-25");
    assert!(!field.on(Input::Paste("tomorrow"), &locked).refused);
    assert_eq!(field.problem(&locked), None);
}

#[test]
fn text_reads_as_a_range_with_anything_between() {
    let range = |pattern: &str, text: &str| {
        let ends = format(pattern).read_range(text, &ENGLISH, rules().today);
        ends.map(|(start, end)| format!("{start} {end}"))
    };
    let trip = Some("2026-10-16 2026-10-20".to_owned());
    for text in [
        "10/16/2026 - 10/20/2026",
        "10/16/2026 \u{2013} 10/20/2026",
        "10/16/2026-10/20/2026",
        "10-16-2026 - 10-20-2026",
        "10/16/2026\t10/20/2026",
        "10/16/2026\n10/20/2026",
        "2026-10-16/2026-10-20",
        "2026-10-16 \u{2013} 2026-10-20",
        "10/16/2026 to 10/20/2026",
        "Oct 16, 2026 \u{2013} Oct 20, 2026",
        " Fri, Oct 16, 2026 to Tue, Oct 20, 2026 ",
        "10/16 - 10/20",
    ] {
        assert_eq!(range("MM/dd/yyyy", text), trip, "{text}");
    }
    assert_eq!(range("dd.MM.yyyy", "16.10.2026\u{2013}20.10.2026"), trip);
    // The order of the text stays, so that the field can say it is wrong.
    let back = range("MM/dd/yyyy", "10/20/2026 - 10/16/2026");
    assert_eq!(back.unwrap(), "2026-10-20 2026-10-16");
    assert_eq!(
        range("h:mm a", "9 am - 5:30 pm").unwrap(),
        "09:00:00 17:30:00"
    );
    assert_eq!(
        range("M/d/y, HH:mm", "10/16/2026 09:00 - 10/17/2026 17:00").unwrap(),
        "2026-10-16T09:00:00 2026-10-17T17:00:00"
    );
    for text in [
        "",
        "-",
        "10/16/2026",
        "10/16/2026 -",
        "10/16/2026 - later",
        "10/16/2026 - 13/40/2026",
        "10/16/2026 - 10/17/2026 - 10/18/2026",
    ] {
        assert_eq!(range("MM/dd/yyyy", text), None, "{text}");
    }
}

#[test]
fn a_year_on_one_end_of_a_range_holds_for_both() {
    let range = |text: &str| {
        let ends = Format::date().read_range(text, &ENGLISH, rules().today);
        ends.map(|(start, end)| format!("{start} {end}"))
    };
    for (text, ends) in [
        ("Mar 2 \u{2013} Mar 5, 2031", "2031-03-02 2031-03-05"),
        ("Dec 28 \u{2013} Jan 3, 2031", "2030-12-28 2031-01-03"),
        ("Mar 2, 2031 \u{2013} Mar 5", "2031-03-02 2031-03-05"),
        ("Dec 28, 2030 \u{2013} Jan 3", "2030-12-28 2031-01-03"),
        ("Dec 28 \u{2013} Jan 3", "2026-12-28 2027-01-03"),
    ] {
        assert_eq!(range(text).as_deref(), Some(ends), "{text}");
    }
}

fn read(pattern: &str, text: &str) -> Option<String> {
    read_with(pattern, text, &ENGLISH)
}

fn read_with(pattern: &str, text: &str, names: &Names) -> Option<String> {
    let value = format(pattern).read(text, names, rules().today);
    value.map(|value| value.to_string())
}

#[test]
fn text_reads_in_the_order_of_the_format_with_any_separator() {
    let (us, german, iso) = ("MM/dd/yyyy", "dd.MM.yyyy", "yyyy/MM/dd");
    for (pattern, text, want) in [
        (us, "10/16/2026", "2026-10-16"),
        (german, "16.10.2026", "2026-10-16"),
        (german, "16 10 2026", "2026-10-16"),
        (german, "16-10-2026", "2026-10-16"),
        (iso, "2026/10/16", "2026-10-16"),
        (us, "2026/10/16", "2026-10-16"),
        (german, " 2026-10-16 ", "2026-10-16"),
        (iso, "２０２６/１０/１６", "2026-10-16"),
        (german, "١٦/١٠/٢٠٢٦", "2026-10-16"),
        (us, "10162026", "2026-10-16"),
        (german, "16102026", "2026-10-16"),
        (german, "161026", "2026-10-16"),
        (us, "10/16/26", "2026-10-16"),
        (us, "3/4/70", "1970-03-04"),
        (us, "3/4/46", "2046-03-04"),
        (us, "10/16", "2026-10-16"),
        (german, "16.10.", "2026-10-16"),
        (us, "2026-10-16T14:30", "2026-10-16"),
    ] {
        assert_eq!(read(pattern, text).as_deref(), Some(want), "{text}");
    }
}

#[test]
fn text_reads_with_the_name_of_its_month() {
    for (pattern, text) in [
        ("MM/dd/yyyy", "October 16, 2026"),
        ("MM/dd/yyyy", "Oct 16 2026"),
        ("MM/dd/yyyy", "16 octo"),
        ("MM/dd/yyyy", "Friday, October 16, 2026"),
        ("MM/dd/yyyy", "Fri, Oct. 16, 2026"),
        ("yyyy-MM-dd", "16 OCT 2026"),
    ] {
        assert_eq!(read(pattern, text).as_deref(), Some("2026-10-16"), "{text}");
    }
    let mut names = Names {
        long: "{weekday}, {day} de {month} de {year}".into(),
        ..Names::default()
    };
    names.months[9] = "octubre".into();
    names.months[1] = "février".into();
    names.months[0] = "tháng 1".into();
    names.months[11] = "12月".into();
    for (text, want) in [
        ("16 de octubre de 2026", "2026-10-16"),
        ("1 fevrier 2026", "2026-02-01"),
        ("16 tháng 1, 2026", "2026-01-16"),
        ("2026年12月16日", "2026-12-16"),
    ] {
        let read = read_with("dd年MM月yyyy日", text, &names);
        assert_eq!(read.as_deref(), Some(want), "{text}");
    }
}

#[test]
fn text_reads_a_time_as_people_write_it() {
    let time = "hh:mm a";
    for (pattern, text, want) in [
        (time, "7:05 PM", "19:05:00"),
        (time, "07:05 pm", "19:05:00"),
        (time, "7:05\u{202f}PM", "19:05:00"),
        (time, "7:05pm", "19:05:00"),
        (time, "7 p.m.", "19:00:00"),
        (time, "12:30 AM", "00:30:00"),
        (time, "7:05", "07:05:00"),
        ("HH.mm", "14.05", "14:05:00"),
        ("HH:mm:ss", "14:05:09", "14:05:09"),
        ("HH:mm", "11/02/2026 14:05", "14:05:00"),
        (
            "MM/dd/yyyy, hh:mm a",
            "11/02/2026, 2:05 PM",
            "2026-11-02T14:05:00",
        ),
        (
            "MM/dd/yyyy, hh:mm a",
            "2:05 PM, Nov 2 2026",
            "2026-11-02T14:05:00",
        ),
        ("MM/dd/yyyy, hh:mm a", "11/02/2026", "2026-11-02T00:00:00"),
        (
            "dd.MM.yyyy HH.mm",
            "02.11.2026 14.05",
            "2026-11-02T14:05:00",
        ),
        ("MM/dd/yyyy", "11/02/2026 14:05", "2026-11-02"),
    ] {
        assert_eq!(read(pattern, text).as_deref(), Some(want), "{text}");
    }
    let mut names = Names {
        periods: ["上午".into(), "下午".into()],
        ..Names::default()
    };
    let chinese = read_with("ah:mm", "下午7:05", &names);
    assert_eq!(chinese.as_deref(), Some("19:05:00"));
    names.periods = ["m".into(), "f".into()];
    assert_eq!(
        read_with(time, "7:05 PM", &names).as_deref(),
        Some("19:05:00")
    );
    assert_eq!(
        read_with(time, "7:05 f", &names).as_deref(),
        Some("19:05:00")
    );
}

#[test]
fn text_that_is_no_real_date_or_time_reads_as_nothing() {
    for text in [
        "",
        "02/30/2026",
        "13/13/2026",
        "Octber 16",
        "Ju 16",
        "tomorrow",
        "1/2/3/4",
        "2026",
        "October",
        "7:05",
        "１",
        "éé",
    ] {
        assert_eq!(read("MM/dd/yyyy", text), None, "{text}");
    }
    for text in [
        "25:00",
        "13:00 PM",
        "0:30 AM",
        "7",
        "7:05:09:01",
        "11/02/2026",
    ] {
        assert_eq!(read("hh:mm a", text), None, "{text}");
    }
}

#[test]
fn text_written_by_a_format_reads_back() {
    for pattern in [
        "d.M.y",
        "MM/dd/yyyy, hh:mm a",
        "yyyy年MM月dd日 HH:mm",
        "HH:mm",
    ] {
        let format = format(pattern);
        let value = format.fit(iso("2026-11-02T14:05")).unwrap();
        let text = format.write(value, &ENGLISH).unwrap();
        assert_eq!(
            format.read(&text, &ENGLISH, rules().today),
            Some(value),
            "{text}"
        );
    }
    assert_eq!(Format::date().write(iso("14:05"), &ENGLISH), None);
}
