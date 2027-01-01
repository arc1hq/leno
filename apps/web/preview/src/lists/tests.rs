use crate::{DEMOS, State, runtime, runtime_at_width, samples};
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

/// Lets the made-up server answer. It waits for real here.
fn load(rt: &mut Runtime<State>) {
    rt.frame(0.3);
    std::thread::sleep(std::time::Duration::from_secs_f64(
        samples::TAG_SECONDS + 0.3,
    ));
    rt.frame(0.1);
    rt.frame(0.1);
}

fn says(rt: &Runtime<State>, words: &str) -> bool {
    let elements = rt.elements();
    elements.iter().any(|it| it.text.as_deref() == Some(words))
}

#[test]
fn tags_load_as_people_type_and_a_failed_search_is_tried_again() {
    let mut rt = runtime("combobox");
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Text("se".into()));
    load(&mut rt);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    let chosen = rt.state.lists.tags.chosen();
    assert_eq!(chosen.len(), 3, "{chosen:?}");
    assert_eq!(chosen[..2], ["design", "docs"]);
    key(&mut rt, Key::Text("err".into()));
    load(&mut rt);
    assert!(says(&rt, "Could not load tags"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    load(&mut rt);
    assert!(says(&rt, "Errors"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    key(&mut rt, Key::Text("zebra".into()));
    load(&mut rt);
    assert!(says(&rt, "No tags found"));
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
