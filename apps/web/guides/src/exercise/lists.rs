use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::{
    choice,
    collection::{Collection, Item},
    preview, search,
};

const LABELS: [&str; 4] = ["Labels", "Links", "Settings", "Work"];

fn rows() -> Collection<'static, &'static str> {
    LABELS
        .into_iter()
        .map(|s| Item::new(s).label(s).enabled(s != "Links"))
        .collect()
}

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "choice" => choice(),
        "collection" => collection(),
        "preview" => preview(),
        "search" => search(),
        _ => return None,
    })
}

fn choice() -> Exercise {
    let mut cart = choice::Choice::multiple(vec!["Work"]).limited_to(2);
    demo(
        "Work starts selected. Try selecting all three with a limit of two.",
        &["Work", "Links", "Settings"],
        move |i| {
            let changed = cart.on(choice::Input::Press(["Work", "Links", "Settings"][i]));
            if !changed {
                "Limit reached · ".to_owned() + &cart.value().join(", ")
            } else if cart.is_empty() {
                "Empty".into()
            } else {
                cart.value().join(", ")
            }
        },
    )
}

fn collection() -> Exercise {
    let items = rows();
    demo(
        "Check whether each row can receive a keyboard highlight.",
        &LABELS,
        move |i| {
            let state = if items.reachable(i) {
                "Reachable"
            } else {
                "Disabled"
            };
            format!("Row {} · {state}", i + 1)
        },
    )
}

fn preview() -> Exercise {
    let mut model = preview::Preview::default();
    let mut saved = "Work";
    demo(
        "Preview another option. Keep it or return to the saved value.",
        &["Links", "Settings", "Keep", "Escape"],
        move |i| {
            let input = match i {
                0 | 1 => preview::Input::Navigate(["Links", "Settings"][i]),
                2 => preview::Input::Activate(saved),
                _ => preview::Input::Escape,
            };
            for effect in model.on(input, Some(&saved), |_| true) {
                if let preview::Effect::Choose(value) = effect {
                    saved = value;
                }
            }
            format!(
                "Showing {} · Saved {saved}",
                model.current().unwrap_or(&saved)
            )
        },
    )
}

fn search() -> Exercise {
    let mut search = search::Search::default();
    let mut now = 0;
    demo(
        "Type a query and advance the clock. Requests wait for 200 ms of quiet.",
        &["Type L", "Type Li", "+100 ms", "Deliver"],
        move |i| {
            match i {
                0 | 1 => {
                    search.typed(Ms(now), ["L", "Li"][i]);
                }
                2 => {
                    now += 100;
                    search.follow(Ms(now));
                }
                _ => search.landed(),
            }
            format!(
                "{now} ms · Typed {:?} · Asked {:?} · Shown {:?}",
                search.text(),
                search.asked(),
                search.shown()
            )
        },
    )
}
