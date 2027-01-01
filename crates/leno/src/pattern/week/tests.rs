use super::{Change, DAYS, HOURS, Moment, Slot, Week, describe};
use crate::behavior::spans::{self, Action, Reason, Span};

fn slot(from: (i32, u16), to: (i32, u16)) -> Slot {
    Slot::new(Moment::new(from.0, from.1), Moment::new(to.0, to.1))
}

fn ends(week: &Week, slot: &Slot) -> Option<(f64, f64)> {
    week.span("a", slot, false).map(|s| (s.start, s.end))
}

fn shifted(week: &Week, before: &Slot, by: (f64, f64)) -> Slot {
    let mut span = week
        .span("a", before, false)
        .unwrap_or_else(|| Span::new("", "", 0., 0.));
    span.start += by.0;
    span.end += by.1;
    week.slot(&span, Some(before))
}

#[test]
fn events_outside_the_view_are_left_out_and_others_hang_over_its_ends() {
    let week = Week::new(10..=16);
    assert_eq!(ends(&week, &slot((10, 540), (10, 600))), Some((540., 600.)));
    assert_eq!(ends(&week, &slot((9, 1380), (10, 60))), Some((-60., 60.)));
    assert_eq!(
        ends(&week, &slot((16, 1380), (17, 60))),
        Some((6. * 1440. + 1380., 7. * 1440. + 60.))
    );
    assert_eq!(ends(&week, &slot((9, 540), (10, 0))), None);
    assert_eq!(ends(&week, &slot((17, 0), (17, 60))), None);
    assert_eq!(ends(&Week::default(), &slot((1, 0), (1, 60))), None);
    let empty = slot((11, 60), (11, 60));
    assert_eq!(ends(&week, &empty), Some((1500., 1500.)));
}

#[test]
fn a_move_keeps_the_hours_that_the_view_leaves_out() {
    // Friday 12, then Monday 15.
    let week = Week::new([11, 12, 15]);
    let trip = slot((12, 1320), (15, 120));
    assert_eq!(ends(&week, &trip), Some((1440. + 1320., 2. * 1440. + 120.)));
    assert_eq!(
        shifted(&week, &trip, (-60., -60.)),
        slot((12, 1260), (15, 60))
    );
    assert_eq!(
        shifted(&week, &trip, (-1440., -1440.)),
        slot((11, 1320), (14, 120))
    );
    assert_eq!(
        shifted(&week, &trip, (0., 60.)),
        slot((12, 1320), (15, 180))
    );
    assert_eq!(
        shifted(&week, &trip, (-30., 0.)),
        slot((12, 1290), (15, 120))
    );
    let weekend = slot((13, 600), (13, 660));
    assert_eq!(ends(&week, &weekend), None);
}

#[test]
fn midnight_ends_the_day_before_and_starts_the_day_after() {
    let week = Week::new([12, 15]);
    let late = slot((12, 1380), (13, 0));
    assert_eq!(ends(&week, &late), Some((1380., 1440.)));
    assert_eq!(
        week.slot(&Span::new("", super::HOURS, 1380., 1440.), None),
        late
    );
    assert_eq!(
        week.slot(&Span::new("", super::HOURS, 1440., 1500.), None),
        slot((15, 0), (15, 60))
    );
}

#[test]
fn whole_days_count_in_days() {
    let week = Week::new(10..=14);
    let trip = Slot::days(8, 11);
    assert_eq!(ends(&week, &trip), Some((-2., 2.)));
    assert_eq!(shifted(&week, &trip, (1., 1.)), Slot::days(9, 12));
    assert_eq!(shifted(&week, &trip, (0., 2.)), Slot::days(8, 13));
    let added = spans::Change {
        span: Span::new("new", super::DAYS, 1., 3.),
        action: Action::Draw,
        reason: Reason::Drag,
    };
    assert_eq!(week.change(&added, None), Change::Add(Slot::days(11, 12)));
}

#[test]
fn a_description_names_each_day_once() {
    let day = |day: i32| (day < 12).then(|| format!("Day {day}"));
    let time = |minute: u16| format!("{}:{:02}", minute / 60, minute % 60);
    let say = |slot: Slot| describe(&slot, day, time);
    assert_eq!(say(slot((10, 540), (10, 570))), "Day 10 9:00 to 9:30");
    assert_eq!(say(slot((10, 1380), (11, 0))), "Day 10 23:00 to 0:00");
    assert_eq!(
        say(slot((10, 1380), (11, 60))),
        "Day 10 23:00 to Day 11 1:00"
    );
    assert_eq!(say(slot((11, 1380), (12, 60))), "Day 11 23:00 to 1:00");
    assert_eq!(say(Slot::days(10, 10)), "Day 10, all day");
    assert_eq!(say(Slot::days(10, 11)), "Day 10 to Day 11, all day");
}

#[test]
fn an_event_that_changes_sheets_forgets_its_old_length() {
    let week = Week::new(0..7);
    let talk = slot((1, 600), (1, 690));
    let span = Span::new("talk", DAYS, 2., 3.);
    assert_eq!(week.slot(&span, Some(&talk)), Slot::days(2, 2));
    let trip = Slot::days(2, 4);
    let span = Span::new("trip", HOURS, 2. * 1440. + 540., 2. * 1440. + 600.);
    assert_eq!(week.slot(&span, Some(&trip)), slot((2, 540), (2, 600)));
}
