use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::{
    async_options as remote, chips,
    collection::{Collection, Item},
    filter, grid, inline_edit as edit, listbox, preview,
    roving::{Arrow, Key, KeyEvent, Nav},
    search,
    tree_collection::{Node, TreeCollection},
    typeahead::Typeahead,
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
        "grid" => grid(),
        "collection" => collection(),
        "listbox" => listbox(),
        "typeahead" => typeahead(),
        "filter" => filter(),
        "chips" => chips(),
        "search" => search(),
        "async_options" => async_options(),
        "inline_edit" => inline_edit(),
        "preview" => preview(),
        "tree_collection" => tree_collection(),
        _ => return None,
    })
}

fn grid() -> Exercise {
    let mut focus = grid::GridFocus::<usize>::new();
    focus.set_active(Some(grid::Cell::new(0, 0)));
    demo(
        "Move across a 3 × 4 grid from the top left. The host must reveal each new cell.",
        &["Left", "Right", "Up", "Down"],
        move |i| {
            let key = Key::Arrow([Arrow::Left, Arrow::Right, Arrow::Up, Arrow::Down][i]);
            focus.keydown(&grid::Grid::new(3, 4), KeyEvent::new(key), None);
            focus.active().map_or_else(String::new, |c| {
                format!("Row {} · Column {}", c.row + 1, c.col + 1)
            })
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

fn listbox() -> Exercise {
    let mut list = listbox::Listbox::looping();
    let items = rows();
    demo(
        "Move through Labels, Links, Settings and Work. Links is disabled. Enter activates the highlight.",
        &["Next", "Previous", "Enter"],
        move |i| {
            let input = match i {
                0 => listbox::Input::Nav(Nav::Next),
                1 => listbox::Input::Nav(Nav::Previous),
                _ => listbox::Input::Activate,
            };
            let effects = list.on(input, &items);
            if let Some(listbox::Effect::Activate(key)) = effects.first() {
                format!("Activated · {key}")
            } else {
                format!("Highlight · {}", list.lit(&items).unwrap_or(&"None"))
            }
        },
    )
}

fn typeahead() -> Exercise {
    let mut keys = Typeahead::default();
    let mut at = None;
    let mut now = 0;
    demo(
        "Repeat L to cycle Labels and Links. A pause clears the prefix.",
        &["L", "I", "S", "Pause 500 ms"],
        move |i| {
            if i == 3 {
                now += 500;
                return "Prefix expired".into();
            }
            now += 30;
            let found = keys.key(['l', 'i', 's'][i], Ms(now), &LABELS.map(Some), at);
            if let Some(index) = found {
                at = found;
                LABELS[index].to_owned()
            } else {
                "No match".into()
            }
        },
    )
}

fn filter() -> Exercise {
    let rows = LABELS.map(|s| filter::Row::Item(filter::Item::new(s, s)));
    demo(
        "Filter the list by a short query. Clear restores the original order.",
        &["Li", "Wo", "Z", "Clear"],
        move |i| {
            let shown = filter::show(filter::Matching::Fuzzy, ["Li", "Wo", "Z", ""][i], &rows);
            if shown.empty() {
                return "No matches".into();
            }
            LABELS
                .iter()
                .enumerate()
                .filter_map(|(j, s)| shown.visible(j).then_some(*s))
                .collect::<Vec<_>>()
                .join(", ")
        },
    )
}

fn chips() -> Exercise {
    let mut items = LABELS.to_vec();
    demo(
        "Backspace removes the last chip only when the editor is empty.",
        &["Empty field", "With text"],
        move |i| {
            let effects = chips::on(chips::Input::Backspace { empty: i == 0 }, items.len());
            if let Some(chips::Effect::Remove(at)) = effects.first() {
                let removed = items.remove(*at);
                format!("Removed {removed} · {} left", items.len())
            } else {
                "Pass to editor".into()
            }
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

fn async_options() -> Exercise {
    let (mut options, _) = remote::AsyncOptions::<&str>::new(remote::Options::default());
    let mut now = 0;
    demo(
        "Edit the query, wait for the debounce, then cancel or retry.",
        &["Type Si", "+200 ms", "Cancel", "Reload"],
        move |i| {
            let input = match i {
                0 => remote::Input::Query {
                    text: "Si",
                    reason: remote::Reason::InputChange,
                    composing: false,
                },
                1 => {
                    now += 200;
                    remote::Input::Wake
                }
                2 => remote::Input::Cancel,
                _ => remote::Input::Reload,
            };
            let events = options.on(input, Ms(now));
            let status = if options.wake_at().is_some() {
                "Waiting"
            } else if events
                .iter()
                .any(|e| matches!(e, remote::Effect::Load { .. }))
            {
                "Load page"
            } else if events.iter().any(|e| matches!(e, remote::Effect::Abort(_))) {
                "Aborted"
            } else {
                "No request"
            };
            format!("{now} ms · {status} · {:?}", options.state().status)
        },
    )
}

fn inline_edit() -> Exercise {
    let mut editor = edit::InlineEdit::new();
    let mut saved = "Work".to_owned();
    demo(
        "Rename Work. Escape drops the edit and Enter saves the draft.",
        &["Type Settings", "Type Links", "Escape", "Enter"],
        move |i| {
            if i < 2 && !editor.editing() {
                editor.begin(&saved);
            }
            let input = match i {
                0 | 1 => edit::Input::Type(["Settings", "Links"][i].into()),
                2 => edit::Input::Escape,
                _ => edit::Input::Return,
            };
            for effect in editor.on(Ms(0), input) {
                if let edit::Effect::Save(text) = effect {
                    saved = text;
                }
            }
            format!("Draft {} · Saved {saved}", editor.draft().unwrap_or("—"))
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

fn tree_collection() -> Exercise {
    let tree = TreeCollection::new([
        Node::new("Workspace", None),
        Node::new("Settings", Some("Workspace")),
        Node::new("Work", Some("Workspace")),
        Node::new("Tools", None),
    ]);
    demo(
        "Expand the Workspace branch to see the row order used by keyboard navigation.",
        &["Expand", "Collapse"],
        move |i| {
            tree.visible(if i == 0 { &["Workspace"] } else { &[] })
                .join(" → ")
        },
    )
}
