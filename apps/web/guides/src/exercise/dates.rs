use super::{Exercise, demo};
use leno::behavior::grid::{Arrow, Key, KeyEvent};
use leno::pattern::calendar::{self, Calendar};
use leno::pattern::date_field::{self, DateField, Format};
use leno::pattern::week::{Change, Moment, Slot, Week, describe};
use leno::util::date::{Date, ENGLISH};

/// A Friday. Days count from January 1 1970.
const FRIDAY: i32 = 20_742;

pub(super) fn example(module: &str) -> Option<Exercise> {
    let today = Date::from_days(FRIDAY)?;
    Some(match module {
        "date" => date(Date::new(2028, 1, 31)?),
        "calendar" => calendar(today),
        "date_field" => date_field(today),
        "week" => week(),
        _ => return None,
    })
}

fn date(mut day: Date) -> Exercise {
    demo(
        "Start on January 31, 2028 and add a month. February has no 31st, so the date stops at its last day.",
        &["+1 day", "+1 month", "+1 year"],
        move |i| {
            day = match i {
                0 => day.add_days(1),
                1 => day.add_months(1),
                _ => day.add_years(1),
            };
            format!("{} · Week {}", ENGLISH.long(day), day.iso_week())
        },
    )
}

fn calendar(today: Date) -> Exercise {
    let rules = calendar::Rules::new(today);
    let mut stay = Calendar::new(calendar::Value::Range(None), &rules);
    demo(
        "Pick a start, move on, and pick the end. Escape gives up a range that has only a start.",
        &["Pick", "Next day", "Next week", "Escape"],
        move |i| {
            use calendar::Input;
            let rules = calendar::Rules::new(today);
            let arrow = |arrow| Input::Key(KeyEvent::new(Key::Arrow(arrow)));
            let input = match i {
                0 => Input::Pick,
                1 => arrow(Arrow::Right),
                2 => arrow(Arrow::Down),
                _ => Input::Escape,
            };
            stay.on(input, &rules);
            let focus = stay.stop(&rules).map(|day| ENGLISH.medium(day));
            let dates = stay.value().dates();
            let picked = match (stay.range_start(), dates.first(), dates.last()) {
                (Some(start), ..) => format!("From {}", ENGLISH.medium(start)),
                (None, Some(start), Some(end)) => {
                    format!("{} to {}", ENGLISH.medium(*start), ENGLISH.medium(*end))
                }
                _ => "No range".to_owned(),
            };
            format!("Focus {} · {picked}", focus.unwrap_or_default())
        },
    )
}

fn date_field(today: Date) -> Exercise {
    let mut field = DateField::new(Format::date(), None);
    demo(
        "Type 4 and 1. Both could start a longer number, so a separator goes on to the next part.",
        &["4", "1", "/", "Up", "Backspace"],
        move |i| {
            use date_field::{Input, Rules};
            let input = match i {
                3 => Input::Key(KeyEvent::new(Key::Arrow(Arrow::Up))),
                4 => Input::Backspace,
                _ => Input::Type(["4", "1", "/"][i]),
            };
            field.on(input, &Rules::new(today));
            format!(
                "{} · {:?} · {}",
                field.text(&ENGLISH).unwrap_or_else(|| "Empty".to_owned()),
                field.active(),
                field
                    .value()
                    .map_or_else(|| "Not complete".to_owned(), |date| date.to_string()),
            )
        },
    )
}

fn week() -> Exercise {
    let week = Week::new(FRIDAY - 4..=FRIDAY);
    let mut deploy = Slot::new(Moment::new(FRIDAY - 4, 1380), Moment::new(FRIDAY - 3, 60));
    demo(
        "Move an event that runs over midnight. It stays one event in two columns.",
        &["A day earlier", "A day later", "An hour later"],
        move |i| {
            use leno::behavior::spans::{Action, Change as Moved, Reason};
            if let Some(mut span) = week.span("deploy", &deploy, false) {
                let by = [-1440., 1440., 60.][i];
                span.start += by;
                span.end += by;
                let moved = Moved {
                    span,
                    action: Action::Move,
                    reason: Reason::Drag,
                };
                if let Change::Move(_, slot) = week.change(&moved, Some(&deploy))
                    && week.days().contains(&slot.start.day)
                    && week.days().contains(&slot.end.day)
                {
                    deploy = slot;
                }
            }
            let name = |day| Some(ENGLISH.weekday(Date::from_days(day)?.weekday()).to_owned());
            let time = |minute| format!("{}:{:02}", minute / 60, minute % 60);
            describe(&deploy, name, time)
        },
    )
}
