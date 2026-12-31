use super::{Act, Input, Menu, Row};
use crate::Ms;
use crate::Rect;
use crate::behavior::listbox::Input as List;
use crate::behavior::roving::Nav;

const TAGS: usize = 0;
const RENAME: usize = 1;
const DELETE: usize = 3;
const SUBMENU: [f32; 4] = [184.0, 2.0, 256.0, 300.0];
const ON_TAGS: [f32; 2] = [100.0, 16.0];
const TOWARD_SUBMENU: [f32; 2] = [140.0, 40.0];
const BELOW_TAGS: [f32; 2] = [100.0, 45.0];
const IN_SUBMENU: [f32; 2] = [200.0, 50.0];
const DOWN_RENAME: [f32; 2] = [100.0, 52.0];

const STAY: &[Act] = &[];
const CLOSE: &[Act] = &[Act::Close { depth: 0 }];

fn rows(open: bool) -> Vec<Row> {
    vec![
        Row::content("Tags", open),
        Row::item("Rename"),
        Row::separator(),
        Row::item("Delete"),
        Row::item("Archive").enabled(false),
    ]
}

fn enter(at: usize) -> Input {
    Input::List(0, List::Point(at))
}

fn leave() -> Input {
    Input::List(0, List::Leave)
}

fn rest(at: usize) -> Input {
    Input::Rest(0, at)
}

fn pointer(at: [f32; 2]) -> Input {
    Input::Pointer(at)
}

type Case = (
    &'static str,
    Option<usize>,
    Vec<Input>,
    &'static [Act],
    Option<usize>,
);

fn play(menu: &mut Menu, inputs: Vec<Input>, rows: &[Row], bounds: &[Rect]) -> Vec<Act> {
    let acts = inputs.into_iter().map(|input| menu.on(input, rows, bounds));
    let acts = acts.map(|acts| {
        acts.into_iter()
            .filter(|act| !matches!(act, Act::Show { .. }))
            .collect::<Vec<_>>()
    });
    acts.last().unwrap_or_default()
}

fn check(cases: Vec<Case>) {
    for (name, open, inputs, act, highlight) in cases {
        let rows = rows(open == Some(TAGS));
        let mut menu = Menu::at_point([0.0, 0.0]);
        assert_eq!(play(&mut menu, inputs, &rows, &[SUBMENU]), act, "{name}");
        assert_eq!(menu.highlight(0, &rows), highlight, "{name}");
    }
}

#[test]
fn an_open_submenu_survives_the_safe_triangle_and_closes_outside_it() {
    let on_tags = || vec![enter(TAGS), pointer(ON_TAGS)];
    let then = |more: Vec<Input>| on_tags().into_iter().chain(more).collect::<Vec<_>>();
    check(vec![
        (
            "crossing a sibling toward the submenu keeps it open and the trigger lit",
            Some(TAGS),
            then(vec![enter(RENAME), pointer(TOWARD_SUBMENU)]),
            STAY,
            Some(TAGS),
        ),
        (
            "moving out of the triangle closes it and lights the row under the pointer",
            Some(TAGS),
            then(vec![
                enter(RENAME),
                pointer(TOWARD_SUBMENU),
                pointer(BELOW_TAGS),
            ]),
            CLOSE,
            Some(RENAME),
        ),
        (
            "resting on a sibling inside the triangle closes it",
            Some(TAGS),
            then(vec![enter(RENAME), pointer(TOWARD_SUBMENU), rest(RENAME)]),
            CLOSE,
            Some(RENAME),
        ),
        (
            "landing in the submenu ends the crossing",
            Some(TAGS),
            then(vec![
                leave(),
                pointer(IN_SUBMENU),
                pointer(BELOW_TAGS),
                enter(RENAME),
                pointer(DOWN_RENAME),
            ]),
            CLOSE,
            Some(RENAME),
        ),
        (
            "leaving the menu toward the submenu keeps it open",
            Some(TAGS),
            then(vec![leave(), pointer(TOWARD_SUBMENU)]),
            STAY,
            Some(TAGS),
        ),
        (
            "entering a sibling with no crossing closes it at once",
            Some(TAGS),
            vec![enter(RENAME)],
            CLOSE,
            Some(RENAME),
        ),
        (
            "coming back to the trigger keeps it open",
            Some(TAGS),
            then(vec![
                enter(RENAME),
                pointer(TOWARD_SUBMENU),
                enter(TAGS),
                pointer(ON_TAGS),
            ]),
            STAY,
            Some(TAGS),
        ),
    ]);
}

#[derive(Clone, Copy)]
enum Key {
    Next,
    Previous,
    First,
    Last,
    Activate,
    Open,
    Escape,
    Close,
    Type(char),
}

fn key(key: Key, depth: usize) -> Input {
    match key {
        Key::Next => Input::List(depth, List::Nav(Nav::Next)),
        Key::Previous => Input::List(depth, List::Nav(Nav::Previous)),
        Key::First => Input::List(depth, List::Nav(Nav::First)),
        Key::Last => Input::List(depth, List::Nav(Nav::Last)),
        Key::Activate => Input::List(depth, List::Activate),
        Key::Type(c) => Input::List(depth, List::Type { c, now: Ms::ZERO }),
        Key::Open => Input::Open,
        Key::Close => Input::Back,
        Key::Escape => Input::Shut(depth),
    }
}

fn keys(keys: &[Key]) -> Vec<Input> {
    keys.iter().map(|k| key(*k, 0)).collect()
}

fn deep_keys(keys: &[(Key, usize)]) -> Vec<Input> {
    keys.iter().map(|(k, depth)| key(*k, *depth)).collect()
}

#[test]
fn keys_move_the_highlight_past_separators_and_disabled_rows() {
    check(vec![
        (
            "down from nothing lands on the first row",
            None,
            keys(&[Key::Next]),
            STAY,
            Some(TAGS),
        ),
        (
            "up from nothing lands on the last enabled row",
            None,
            keys(&[Key::Previous]),
            STAY,
            Some(DELETE),
        ),
        (
            "down skips the separator",
            None,
            keys(&[Key::Next, Key::Next, Key::Next]),
            STAY,
            Some(DELETE),
        ),
        (
            "down past the last enabled row wraps",
            None,
            keys(&[Key::Last, Key::Next]),
            STAY,
            Some(TAGS),
        ),
        (
            "typing jumps to the row it starts",
            None,
            keys(&[Key::Type('d')]),
            STAY,
            Some(DELETE),
        ),
        (
            "typing never lands on a disabled row",
            None,
            keys(&[Key::Type('a')]),
            STAY,
            None,
        ),
    ]);
}

#[test]
fn keys_act_on_the_highlighted_row_and_back_out_one_level_at_a_time() {
    const OPENS: Act = Act::Open {
        depth: 0,
        at: TAGS,
        keyboard: true,
    };
    check(vec![
        (
            "enter on a submenu row opens it",
            None,
            keys(&[Key::First, Key::Activate]),
            &[OPENS],
            Some(TAGS),
        ),
        (
            "enter on a plain row chooses it",
            None,
            keys(&[Key::Next, Key::Next, Key::Activate]),
            &[Act::Choose {
                depth: 0,
                at: RENAME,
                close: true,
            }],
            Some(RENAME),
        ),
        (
            "right opens a submenu row",
            None,
            keys(&[Key::First, Key::Open]),
            &[OPENS],
            Some(TAGS),
        ),
        (
            "right on a plain row does nothing",
            None,
            keys(&[Key::Last, Key::Open]),
            STAY,
            Some(DELETE),
        ),
    ]);
}

#[test]
fn escape_and_left_close_one_level() {
    check(vec![
        (
            "escape with caller-drawn content open closes only the content",
            Some(TAGS),
            keys(&[Key::Escape]),
            CLOSE,
            None,
        ),
        (
            "left closes an open submenu",
            Some(TAGS),
            keys(&[Key::Close]),
            CLOSE,
            None,
        ),
        (
            "left with nothing open does nothing",
            None,
            keys(&[Key::Close]),
            STAY,
            None,
        ),
        (
            "moving the highlight off an open submenu's row closes it",
            Some(TAGS),
            keys(&[Key::First, Key::Next]),
            CLOSE,
            Some(RENAME),
        ),
    ]);
}

const SHARE: usize = 0;
const MORE: usize = 0;
const SHOWN: usize = 2;

fn tree() -> Vec<Row> {
    let more = Row::submenu("More", vec![Row::item("Export"), Row::item("Print")]);
    vec![
        Row::submenu(
            "Share",
            vec![more, Row::item("Copy link"), Row::item("Email")],
        ),
        Row::item("Rename"),
        Row::checkbox("Show details", true),
    ]
}

type Deep = (
    &'static str,
    Vec<Input>,
    &'static [Act],
    &'static [usize],
    usize,
    Option<usize>,
);

const OPEN_SHARE: Act = Act::Open {
    depth: 0,
    at: SHARE,
    keyboard: true,
};

fn more(extra: &[(Key, usize)]) -> Vec<Input> {
    let deep = keys(&[Key::First, Key::Open, Key::Open]);
    deep.into_iter().chain(deep_keys(extra)).collect()
}

#[test]
fn submenus_open_and_close_one_level_at_a_time_and_a_choice_closes_them_all() {
    let rows = tree();
    let deep = || keys(&[Key::First, Key::Open, Key::Open]);
    let cases: Vec<Deep> = vec![
        (
            "right opens a submenu and highlights its first row",
            keys(&[Key::First, Key::Open]),
            &[OPEN_SHARE],
            &[SHARE],
            1,
            Some(MORE),
        ),
        (
            "right again opens the next level",
            deep(),
            &[Act::Open {
                depth: 1,
                at: MORE,
                keyboard: true,
            }],
            &[SHARE, MORE],
            2,
            Some(0),
        ),
        (
            "left closes the level and puts the highlight back on its trigger",
            deep_keys(&[
                (Key::First, 0),
                (Key::Open, 0),
                (Key::Next, 1),
                (Key::Close, 1),
            ]),
            &[Act::Close { depth: 0 }],
            &[],
            0,
            Some(SHARE),
        ),
        (
            "escape closes only the deepest level",
            more(&[(Key::Escape, 2)]),
            &[Act::Close { depth: 1 }],
            &[SHARE],
            1,
            Some(MORE),
        ),
        (
            "escape twice comes back to the top with the highlight on the trigger",
            more(&[(Key::Escape, 2), (Key::Escape, 1)]),
            &[Act::Close { depth: 0 }],
            &[],
            0,
            Some(SHARE),
        ),
        (
            "an item deep down closes every level",
            more(&[(Key::Activate, 2)]),
            &[Act::Choose {
                depth: 2,
                at: 0,
                close: true,
            }],
            &[SHARE, MORE],
            2,
            Some(0),
        ),
        (
            "a rest opens a submenu with nothing lit inside",
            vec![Input::Rest(0, SHARE)],
            &[Act::Open {
                depth: 0,
                at: SHARE,
                keyboard: false,
            }],
            &[SHARE],
            1,
            None,
        ),
        (
            "a checkbox item stays open when pressed",
            vec![Input::List(0, List::Press(SHOWN))],
            &[Act::Choose {
                depth: 0,
                at: SHOWN,
                close: false,
            }],
            &[],
            0,
            Some(SHOWN),
        ),
    ];
    for (name, inputs, act, path, depth, highlight) in cases {
        let mut menu = Menu::at_point([0.0, 0.0]);
        assert_eq!(play(&mut menu, inputs, &rows, &[]), act, "{name}");
        assert_eq!(menu.path(), path, "{name}");
        let shown = menu.rows(depth, &rows).unwrap_or_default();
        assert_eq!(menu.highlight(depth, shown), highlight, "{name}");
    }
}

#[test]
fn dismissing_a_menu_ignores_late_presses_and_submenu_timers() {
    let rows = tree();
    let mut menu = Menu::below("edit", super::Opened::First);
    menu.on(enter(SHARE), &rows, &[]);
    menu.close(crate::Reason::EscapeKey);
    for input in [rest(SHARE), Input::List(0, List::Press(RENAME))] {
        assert_eq!(menu.on(input, &rows, &[]), STAY);
    }
    assert_eq!(menu.path(), &[]);
    assert_eq!(menu.highlight(0, &rows), None);
}

#[test]
fn disabling_a_trigger_revokes_access_to_its_open_submenu() {
    let mut rows = tree();
    let mut menu = Menu::below("edit", super::Opened::First);
    menu.on(Input::Open, &rows, &[]);
    assert_eq!(menu.path(), &[SHARE]);
    rows[SHARE].enabled = false;
    assert_eq!(menu.opened(0, &rows), None);
    assert!(menu.rows(1, &rows).is_none());
    assert_eq!(menu.on(key(Key::Activate, 1), &rows, &[]), STAY);
    assert_eq!(menu.path(), &[]);
    assert_eq!(menu.keyed(), 0);
    menu.on(key(Key::Next, 0), &rows, &[]);
    assert_eq!(menu.highlight(0, &rows), Some(RENAME));
}

#[test]
fn a_rest_for_a_row_the_pointer_left_cannot_steal_focus() {
    let rows = tree();
    let mut menu = Menu::below("edit", super::Opened::Pointer);
    menu.on(enter(SHARE), &rows, &[]);
    menu.on(enter(RENAME), &rows, &[]);
    assert_eq!(menu.on(rest(SHARE), &rows, &[]), STAY);
    assert_eq!(menu.highlight(0, &rows), Some(RENAME));
    menu.on(rest(RENAME), &rows, &[]);
    assert_eq!(menu.active(0, &rows), Some(RENAME));
    menu.on(leave(), &rows, &[]);
    assert_eq!(menu.active(0, &rows), None);
    assert_eq!(menu.on(rest(SHARE), &rows, &[]), STAY);
}

#[test]
fn keyboard_navigation_cancels_the_previous_rows_hover_timer() {
    let rows = tree();
    let mut menu = Menu::at_point(ON_TAGS);
    menu.on(enter(SHARE), &rows, &[]);
    menu.on(key(Key::Next, 0), &rows, &[]);
    assert_eq!(menu.on(rest(SHARE), &rows, &[]), STAY);
    assert_eq!(menu.highlight(0, &rows), Some(RENAME));
    assert_eq!(menu.active(0, &rows), Some(RENAME));
}

#[test]
fn adjacent_headers_preserve_group_reveal_and_absolute_indexes() {
    let rows = [
        Row::item("Copy"),
        Row::separator(),
        Row::label("Other actions"),
        Row::item("Disabled").enabled(false),
        Row::item("Publish"),
    ];
    let mut menu = Menu::below("edit", super::Opened::First);
    assert_eq!(
        menu.on(key(Key::Next, 0), &rows, &[]),
        [Act::Show {
            depth: 0,
            reveal: super::Reveal::Head(4)
        }]
    );
}

#[test]
fn accepting_a_nested_choice_checks_the_entire_path_and_only_affects_its_group() {
    let mut rows = [Row::submenu(
        "View",
        vec![
            Row::radio("One", true),
            Row::radio("Two", false),
            Row::separator(),
            Row::radio("Other group", true),
            Row::checkbox("Locked", false).enabled(false),
            Row::checkbox("Wrap", false),
        ],
    )
    .enabled(false)];
    let original = rows.clone();
    assert!(!super::accept(&mut rows, &[0, 5]));
    assert_eq!(rows, original);
    rows[0].enabled = true;
    for path in [&[][..], &[0], &[0, 4], &[0, 8], &[0, 1, 0], &[0, 2]] {
        assert!(!super::accept(&mut rows, path));
    }
    assert!(super::accept(&mut rows, &[0, 1]));
    assert!(super::accept(&mut rows, &[0, 5]));
    let super::Kind::Submenu(inner) = &rows[0].kind else {
        unreachable!()
    };
    assert!(!inner[0].checked && inner[1].checked && inner[3].checked);
    assert!(!inner[4].checked && inner[5].checked);
}

#[test]
fn choice_paths_dispatch_content_and_checked_rows_but_skip_submenu_navigation() {
    let mut rows = [Row::submenu(
        "View",
        vec![Row::content("Layout", false), Row::checkbox("Grid", false)],
    )];
    let mut menu = Menu::below("actions", super::Opened::First);
    let opened = menu.on(Input::Open, &rows, &[]);
    assert_eq!(menu.choice_path(opened[0], &rows), None);
    let content = menu.on(Input::List(1, List::Press(0)), &rows, &[]);
    assert_eq!(menu.choice_path(content[0], &rows), Some(vec![0, 0]));
    let toggle = menu.on(Input::List(1, List::Press(1)), &rows, &[]);
    assert_eq!(menu.choice_path(toggle[0], &rows), Some(vec![0, 1]));
    rows[0].enabled = false;
    assert_eq!(menu.choice_path(toggle[0], &rows), None);
    rows[0].enabled = true;
    menu.close(crate::Reason::EscapeKey);
    assert_eq!(menu.choice_path(toggle[0], &rows), None);
}
