use super::*;
use crate::listbox::tests::{assert_active, click, key, runtime};
use rune::{Cx, Runtime, TextStyle, col, el, text_input};

fn items() -> [Item<'static>; 4] {
    [
        Item::new("new", "New file").group(0),
        Item::new("find", "Find in files")
            .keywords("search")
            .group(0),
        Item::new("theme", "Change theme").group(1),
        Item::new("off", "Quit").group(1).enabled(false),
    ]
}

struct State {
    palette: Palette,
    ran: Vec<String>,
}

fn get(s: &mut State) -> &mut Model {
    s.palette.model_mut()
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let root = crate::overlay::root(col().w_full().h_full())
        .child(crate::button::button(
            el().key("open").size(80.0, 30.0),
            |s: &mut State, tx| s.palette.open(tx),
        ))
        .child(el().key("other").size(80.0, 30.0).focusable(true));
    if !s.palette.is_open() {
        return root;
    }
    let send = |s: &mut State, input, tx: &mut Tx| {
        if let Some(key) = s.palette.on(input, &items(), tx) {
            s.ran.push(key);
        }
    };
    let model = s.palette.model();
    let lit = model.highlight(&items());
    let input = text_input(model.edit(), TextStyle::new(14.0, 400.0)).size(200.0, 30.0);
    let mut rows = col();
    for row in model.shown(&items()).rows() {
        if let Row::Item(entry) = row {
            let line = el().size(200.0, 24.0);
            rows = rows.child(item(
                line,
                "cmd",
                entry,
                lit.as_ref() == Some(&entry.key),
                get,
                send,
            ));
        }
    }
    let body = col()
        .w(220.0)
        .child(field(input, "cmd", lit.as_ref(), get, send))
        .child(listbox::list(rows, "cmd", listbox::Mode::Single));
    root.child(
        s.palette
            .surface(body, 0.33, |s: &mut State| &mut s.palette),
    )
}

fn app() -> Runtime<State> {
    runtime(
        State {
            palette: Palette::new("cmd"),
            ran: Vec::new(),
        },
        view,
    )
}

fn typed(rt: &mut Runtime<State>, value: &str) {
    for c in value.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

#[test]
fn a_palette_searches_runs_and_hands_focus_back() {
    let mut rt = app();
    click(&mut rt, "open");
    assert_eq!(rt.presented_focus_key(), Some("cmd"));
    assert_active(&rt, "cmd-option-new");
    typed(&mut rt, "search");
    assert_active(&rt, "cmd-option-find");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.ran, ["find"]);
    assert!(!rt.state.palette.is_open());
    assert_eq!(rt.presented_focus_key(), Some("open"));
    click(&mut rt, "open");
    assert_eq!(rt.state.palette.model().edit().text, "");
    assert_active(&rt, "cmd-option-new");
}

#[test]
fn a_shortcut_returns_focus_to_wherever_it_was() {
    let mut rt = app();
    rt.update(|_, tx| tx.focus("other", true));
    rt.frame(0.0);
    rt.update(|s, tx| s.palette.toggle(tx));
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("cmd"));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.palette.is_open());
    assert_eq!(rt.presented_focus_key(), Some("other"));
}

#[test]
fn arrows_skip_disabled_commands_and_a_press_outside_closes() {
    let mut rt = app();
    click(&mut rt, "open");
    key(&mut rt, Key::Up);
    assert_active(&rt, "cmd-option-theme");
    click(&mut rt, "cmd-option-off");
    assert!(rt.state.palette.is_open());
    click(&mut rt, "cmd-option-new");
    assert_eq!(rt.state.ran, ["new"]);
    click(&mut rt, "open");
    rt.pointer_move(430.0, 350.0);
    rt.pointer_down(430.0, 350.0);
    rt.pointer_up(430.0, 350.0);
    rt.frame(0.0);
    assert!(!rt.state.palette.is_open());
}
