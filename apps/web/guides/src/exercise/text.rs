use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::token_text::{Input, Token, TokenEditor};
use leno::behavior::trigger::{self, Edit, Rule, Trigger};
use leno::util::undo::UndoStack;

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "trigger" => trigger(),
        "token_text" => token_text(),
        "undo" => undo(),
        _ => return None,
    })
}

fn trigger() -> Exercise {
    let mut mentions = Trigger::new([Rule::new("@")]);
    let mut text = "Ask".to_owned();
    demo(
        "Start a mention and type on. After Escape, more typing leaves the suggestions closed.",
        &["Type @", "Type a", "Choose Ada", "Escape"],
        move |i| {
            let end = text.len();
            let edit = match i {
                0 => trigger::insertion(&text, end, mentions.rules(), 0),
                1 => Some("a".to_owned()),
                _ => None,
            }
            .map(|text| Edit {
                range: end..end,
                text,
            });
            let edit = match i {
                2 => mentions.choose(&text, "@Ada"),
                _ => edit,
            };
            if let Some(edit) = edit.filter(|edit| edit.apply(&mut text)) {
                mentions.edited(&edit, &text, Some(edit.end()), i < 2);
            }
            if i == 3 {
                mentions.dismiss();
            }
            let menu = mentions.active().map_or_else(
                || "Closed".to_owned(),
                |found| format!("Suggestions for “{}”", found.query),
            );
            format!("{} · {menu}", text.trim_end())
        },
    )
}

fn token_text() -> Exercise {
    let mut editor = TokenEditor::new("Ask ");
    let mut now = 0;
    demo(
        "Add a person, then press Backspace twice. The name goes away as one piece.",
        &["Add Ada", "Type hi", "Backspace", "Undo"],
        move |i| {
            now += 1000;
            let end = editor.value().text().len();
            let last = editor.value().text().chars().next_back();
            let input = match i {
                0 => Input::Insert {
                    range: end..end,
                    token: Token::new("mention", "u42", "@Ada"),
                },
                1 => Input::Type("hi"),
                2 => Input::Delete {
                    to: end - last.map_or(0, char::len_utf8),
                },
                _ => Input::Undo,
            };
            editor.on(input, Ms(now));
            let tokens = editor.value().tokens().count();
            format!("“{}” · Tokens {tokens}", editor.value().label())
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
