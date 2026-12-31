use super::{Checked, Choice, Input, Mode, choose};

const ROWS: [&str; 4] = ["a", "b", "c", "d"];

#[test]
fn a_press_picks_one_or_toggles_many_and_at_least_one_holds_the_last() {
    let cases: [(Choice<&str>, &[&str], &[&str]); 6] = [
        (Choice::single(Some("a")), &["b"], &["b"]),
        (Choice::single(Some("a")), &["a"], &[]),
        (Choice::single(Some("a")).required(), &["a"], &["a"]),
        (Choice::multiple(vec!["a"]), &["b", "a"], &["b"]),
        (Choice::multiple(vec!["a"]).required(), &["a"], &["a"]),
        (
            Choice::multiple(vec!["a", "b"]).required(),
            &["a", "b"],
            &["b"],
        ),
    ];
    for (mut choice, presses, want) in cases {
        let start = choice.clone();
        for key in presses {
            choice.on(Input::Press(*key));
        }
        assert_eq!(choice.value(), want, "{start:?} pressed {presses:?}");
    }
}

#[test]
fn all_and_none_touch_only_the_keys_a_person_may_reach() {
    let reachable = ["a", "c"];
    let mut choice = Choice::multiple(vec!["b"]);
    assert!(choice.on(Input::All(&reachable)));
    assert_eq!(choice.value(), ["b", "a", "c"]);
    assert_eq!(choice.checked(&reachable), Checked::On);
    assert!(choice.on(Input::Flip(&reachable)));
    assert_eq!(choice.value(), ["b"], "the unreachable pick stays");
    assert!(choice.on(Input::Flip(&reachable)));
    assert_eq!(choice.checked(&ROWS), Checked::Mixed);

    let mut kept = Choice::multiple(vec!["a"]).required();
    assert!(
        !kept.on(Input::None(&ROWS)),
        "at least one refuses to empty"
    );
    assert!(!kept.on(Input::Clear));
    assert!(!Choice::single(Some("a")).on(Input::All(&ROWS)));
}

#[test]
fn shift_spans_from_the_last_press_and_a_single_choice_takes_it_as_a_press() {
    let mut many = Choice::multiple(Vec::new());
    many.on(Input::Press("b"));
    many.on(Input::Range("d", &ROWS));
    assert_eq!(many.value(), ["b", "c", "d"]);

    let mut one = Choice::single(Some("a"));
    one.on(Input::Range("c", &ROWS));
    assert_eq!(one.value(), ["c"]);
}

#[test]
fn set_drops_repeats_and_keep_drops_what_left_the_list() {
    let mut choice = Choice::multiple(vec!["a", "b", "a"]);
    assert_eq!(choice.value(), ["a", "b"]);
    assert_eq!(Choice::new(Mode::Single, vec!["a", "b"]).value(), ["a"]);
    assert!(choice.on(Input::Keep(&["b", "c"])));
    assert_eq!(choice.value(), ["b"]);
    let mut required = Choice::single(Some("a")).required();
    assert!(
        required.on(Input::Keep(&["b"])),
        "a value that left goes even when required"
    );
    assert!(required.is_empty());
}

#[test]
fn a_list_controls_single_choice_keeps_the_chosen_item_and_many_toggle() {
    assert_eq!(choose(&["a"], &"a", Mode::Single), ["a"]);
    assert_eq!(choose(&["a"], &"b", Mode::Single), ["b"]);
    assert_eq!(choose(&["a"], &"a", Mode::Multiple), Vec::<&str>::new());
    assert_eq!(choose(&["a"], &"b", Mode::Multiple), ["a", "b"]);
}

#[test]
fn extensions_rebuild_from_the_original_base_even_after_reordering_and_reversal() {
    let mut choice = Choice::multiple(vec!["a"]);
    choice.on(Input::Press("c"));
    choice.on(Input::Set(vec!["c", "a"]));
    assert_eq!(choice.anchor(), Some(&"c"));
    let order = ["a", "b", "c", "d", "e"];
    let mut extend = |to, additive| {
        choice.on_if(
            Input::Extend {
                to,
                order: &order,
                from: None,
                additive,
            },
            |k| *k != "d",
            |_| true,
        );
        choice.value().to_vec()
    };
    assert_eq!(extend("e", true), ["a", "c", "e"]);
    assert_eq!(extend("a", true), ["a", "c", "b"]);
    assert_eq!(extend("e", false), ["c", "e"]);
    assert_eq!(extend("c", true), ["a", "c"]);
}

#[test]
fn a_missing_anchor_falls_back_to_visible_focus_then_the_target() {
    let mut choice = Choice::multiple(vec!["z"]);
    choice.set_anchor(Some("gone"));
    choice.on(Input::Extend {
        to: "d",
        order: &ROWS,
        from: Some("b"),
        additive: true,
    });
    assert_eq!(choice.value(), ["z", "b", "c", "d"]);
    assert_eq!(choice.anchor(), Some(&"b"));
    choice.on(Input::Set(vec!["a"]));
    assert_eq!(choice.anchor(), None);
    choice.on(Input::Extend {
        to: "c",
        order: &ROWS,
        from: Some("gone"),
        additive: false,
    });
    assert_eq!(choice.value(), ["c"]);
    assert_eq!(choice.anchor(), Some(&"c"));
    assert!(!choice.on(Input::Extend {
        to: "gone",
        order: &ROWS,
        from: None,
        additive: false
    }));
    assert_eq!(choice.value(), ["c"]);
}

#[test]
fn refused_changes_and_disabled_presses_cannot_move_the_anchor() {
    let mut choice = Choice::multiple(vec!["a"]);
    choice.set_anchor(Some("b"));
    assert!(!choice.on_if(Input::Press("c"), |_| false, |_| panic!()));
    assert!(!choice.on_if(Input::Choose("a"), |_| true, |_| panic!()));
    assert_eq!(choice.anchor(), Some(&"a"));
    assert!(!choice.on_if(
        Input::Choose("d"),
        |_| true,
        |value| {
            assert_eq!(value, ["d"]);
            false
        }
    ));
    assert_eq!(choice.anchor(), Some(&"a"));
    choice.set_anchor(None);
    assert!(!choice.on_if(Input::Range("b", &ROWS), |_| true, |_| false));
    assert_eq!(choice.anchor(), None);
    assert_eq!(choice.value(), ["a"]);
}

#[test]
fn explicit_focus_toggle_off_and_pruning_keep_the_right_base() {
    let mut choice = Choice::multiple(vec!["a", "c"]);
    choice.on(Input::Press("c"));
    assert_eq!(choice.anchor(), Some(&"c"));
    choice.on(Input::Range("d", &ROWS));
    assert_eq!(choice.value(), ["a", "c", "d"]);
    choice.on(Input::Keep(&["b", "c", "d"]));
    choice.on(Input::Range("b", &ROWS));
    assert_eq!(choice.value(), ["b", "c"]);
    choice.set_anchor(Some("a"));
    assert_eq!(choice.value(), ["b", "c"]);
    choice.on(Input::Range("d", &ROWS));
    assert_eq!(choice.value(), ["b", "c", "a", "d"]);
}

#[test]
fn single_ranges_choose_and_bulk_changes_respect_selectability_and_limits() {
    let mut one = Choice::single(Some("c"));
    assert!(!one.on(Input::Range("c", &ROWS)));
    assert!(!one.on(Input::Flip(&ROWS)));
    assert!(one.on(Input::Press("c")));
    assert!(one.is_empty());
    let mut many = Choice::multiple(vec!["d", "b"]).limited_to(3);
    assert!(!many.on_if(Input::Flip(&ROWS), |key| *key != "b", |_| panic!()));
    assert!(many.on_if(
        Input::Flip(&ROWS),
        |key| *key != "b" && *key != "a",
        |_| true
    ));
    assert_eq!(many.value(), ["d", "b", "c"]);
    assert!(many.on_if(
        Input::Flip(&ROWS),
        |key| *key != "b" && *key != "a",
        |_| true
    ));
    assert_eq!(many.value(), ["b"]);
}
