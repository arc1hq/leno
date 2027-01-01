use super::{Exercise, demo};
use leno::Ms;
use leno::util::{
    date::{Date, ENGLISH},
    undo::UndoStack,
};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "date" => date(Date::new(2028, 1, 31)?),
        "undo" => undo(),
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

fn undo() -> Exercise {
    let mut history = UndoStack::new(String::new());
    let mut now = 0;
    demo(
        "Type three letters, wait, and type two more. Undo takes back one run of typing at a time.",
        &["Type", "Wait 1 s", "Undo", "Redo"],
        move |i| {
            match i {
                0 => {
                    now += 100;
                    let mut text = history.current().clone();
                    text.extend("leno ".chars().cycle().nth(text.len()));
                    history.record_in("type", text, Ms(now));
                }
                1 => now += 1000,
                2 => {
                    history.undo();
                }
                _ => {
                    history.redo();
                }
            }
            let can = match (history.can_undo(), history.can_redo()) {
                (true, true) => "Undo or redo",
                (true, false) => "Undo",
                (false, true) => "Redo",
                (false, false) => "No history",
            };
            format!("“{}” · {can}", history.current())
        },
    )
}
