use super::{Effect, Focus, Input, Key, on};
use crate::behavior::roving::Nav;

#[test]
fn chips_go_by_backspace_and_focus_walks_them_back_to_the_input() {
    let cases = [
        (
            "backspace in an empty field takes the last",
            Input::Backspace { empty: true },
            3,
            vec![Effect::Remove(2)],
        ),
        (
            "backspace with text is the field's",
            Input::Backspace { empty: false },
            3,
            vec![Effect::Pass],
        ),
        (
            "backspace with no chips is the field's",
            Input::Backspace { empty: true },
            0,
            vec![Effect::Pass],
        ),
        (
            "left at the start focuses the last",
            Input::Left { at_start: true },
            3,
            vec![Effect::Focus(Focus::Chip(2))],
        ),
        (
            "left past the first goes back to the input",
            Input::Chip(0, Key::Left),
            3,
            vec![Effect::Focus(Focus::Input)],
        ),
        (
            "right past the last goes back to the input",
            Input::Chip(2, Key::Right),
            3,
            vec![Effect::Focus(Focus::Input)],
        ),
        (
            "delete focuses the next",
            Input::Chip(1, Key::Delete),
            3,
            vec![Effect::Remove(1), Effect::Focus(Focus::Chip(1))],
        ),
        (
            "delete on the last focuses the one before",
            Input::Chip(2, Key::Backspace),
            3,
            vec![Effect::Remove(2), Effect::Focus(Focus::Chip(1))],
        ),
        (
            "delete on the only one focuses the input",
            Input::Chip(0, Key::Backspace),
            1,
            vec![Effect::Remove(0), Effect::Focus(Focus::Input)],
        ),
        (
            "down opens from a chip",
            Input::Chip(0, Key::Down),
            1,
            vec![Effect::Nav(Nav::Next), Effect::Focus(Focus::Input)],
        ),
        (
            "a remove button focuses the input",
            Input::Remove(0),
            2,
            vec![Effect::Remove(0), Effect::Focus(Focus::Input)],
        ),
        ("a stale remove does nothing", Input::Remove(2), 2, vec![]),
    ];
    for (case, input, count, effects) in cases {
        assert_eq!(on(input, count), effects, "{case}");
    }
}

#[test]
fn stale_chip_keys_cannot_move_focus_or_navigate_a_list() {
    assert_eq!(on(Input::Chip(3, Key::Left), 2), []);
    assert_eq!(on(Input::Chip(0, Key::Down), 0), []);
    assert_eq!(on(Input::Chip(usize::MAX, Key::Right), 2), []);
}
