use crate::{DEMOS, State, runtime, runtime_at_width};
use rune::{Key, KeyEvent, Mods, Runtime};

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
    rt.frame(1.0);
}

fn click(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);
}

fn disable(rt: &mut Runtime<State>) {
    rt.update(|s, tx| {
        let demo = DEMOS.iter().copied().find(|(id, _)| *id == s.demo);
        s.configure(demo.unwrap(), false, false, true, 0, tx);
    });
    rt.frame(0.0);
}

#[test]
fn arrows_choose_a_language_and_skip_latin() {
    let mut rt = runtime("listbox");
    key(&mut rt, Key::Tab);
    for _ in 0..4 {
        key(&mut rt, Key::Down);
    }
    assert_eq!(rt.state.lists.language.chosen(), ["es"]);
}

#[test]
fn tags_are_searched_picked_and_cleared() {
    let mut rt = runtime("combobox");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("s".into()));
    key(&mut rt, Key::Enter);
    let chosen = rt.state.lists.tags.chosen();
    assert_eq!(chosen, ["design", "docs", "security"]);
    disable(&mut rt);
    assert!(!rt.state.lists.tags.is_open());
}

#[test]
fn a_suggestion_fills_the_text() {
    let mut rt = runtime("autocomplete");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("f".into()));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.lists.typed.value(), "French");
    assert!(!rt.state.lists.typed.is_open());
}

#[test]
fn the_middle_of_the_canvas_opens_commands_and_the_last_one_shows() {
    for width in [640.0, 264.0] {
        let mut rt = runtime_at_width("command", width);
        click(&mut rt, width / 2.0, 144.0);
        assert!(rt.state.lists.palette.is_open(), "{width}");
        key(&mut rt, Key::Text("d".into()));
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.lists.ran, "Change theme");
        assert!(!rt.state.lists.palette.is_open());
        rt.update(|s, tx| {
            let event = KeyEvent {
                key: Key::Command('k'),
                mods: Mods::CMD,
            };
            assert!(s.lists.shortcut(&event, tx));
        });
        rt.frame(0.0);
        assert!(rt.state.lists.palette.is_open());
        disable(&mut rt);
        assert!(!rt.state.lists.palette.is_open());
    }
}
