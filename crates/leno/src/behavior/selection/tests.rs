use super::Selection;

#[derive(Clone, Copy)]
enum Step {
    Toggle(&'static str),
    Range(&'static str),
    All,
    Keep(&'static [&'static str]),
}

use Step::{All, Keep, Range, Toggle};

const LISTED: [&str; 6] = ["a", "b", "c", "d", "e", "f"];

fn run(steps: &[Step]) -> Selection<&'static str> {
    let mut selection = Selection::default();
    for step in steps {
        match *step {
            Toggle(item) => selection.toggle(&item),
            Range(item) => selection.range(&LISTED, &item),
            All => selection.toggle_all(&LISTED),
            Keep(listed) => selection.keep(listed),
        }
    }
    selection
}

type Case = (&'static str, Vec<Step>, &'static [&'static str]);

fn cases() -> Vec<Case> {
    vec![
        ("a press picks one", vec![Toggle("b")], &["b"]),
        (
            "a second press drops it",
            vec![Toggle("b"), Toggle("b")],
            &[],
        ),
        (
            "a range with nothing picked picks only that row",
            vec![Range("c")],
            &["c"],
        ),
        (
            "a range with nothing picked starts a range from that row",
            vec![Range("c"), Range("e")],
            &["c", "d", "e"],
        ),
        (
            "a range runs from the last pick down",
            vec![Toggle("b"), Range("d")],
            &["b", "c", "d"],
        ),
        (
            "a range runs from the last pick up",
            vec![Toggle("e"), Range("c")],
            &["c", "d", "e"],
        ),
        (
            "a longer range in the same direction extends it",
            vec![Toggle("b"), Range("c"), Range("e")],
            &["b", "c", "d", "e"],
        ),
        (
            "a range inside the last one trims it toward the pivot",
            vec![Toggle("b"), Range("e"), Range("d")],
            &["b", "c"],
        ),
        (
            "a range back on the pivot collapses to it",
            vec![Toggle("b"), Range("e"), Range("b")],
            &["b"],
        ),
        (
            "a range inside an upward one trims it toward the pivot",
            vec![Toggle("e"), Range("b"), Range("c")],
            &["d", "e"],
        ),
        (
            "a range back on the pivot of an upward one collapses to it",
            vec![Toggle("e"), Range("c"), Range("e")],
            &["e"],
        ),
        (
            "a range past the pivot the other way turns around at the head",
            vec![Toggle("c"), Range("d"), Range("a")],
            &["a", "b", "c", "d"],
        ),
        (
            "a range past the pivot of an upward one turns around at the head",
            vec![Toggle("d"), Range("c"), Range("f")],
            &["c", "d", "e", "f"],
        ),
        (
            "a range to the head changes nothing",
            vec![Toggle("b"), Range("d"), Range("d")],
            &["b", "c", "d"],
        ),
    ]
}

fn anchored() -> Vec<Case> {
    vec![
        (
            "after a drop a range anchors on the first picked row when it is farther",
            vec![
                Toggle("a"),
                Toggle("c"),
                Toggle("f"),
                Toggle("c"),
                Range("d"),
            ],
            &["a", "f", "b", "c", "d"],
        ),
        (
            "after a drop a range anchors on the last picked row when it is farther",
            vec![
                Toggle("a"),
                Toggle("c"),
                Toggle("f"),
                Toggle("c"),
                Range("b"),
            ],
            &["a", "f", "b", "c", "d", "e"],
        ),
        (
            "after a drop a range halfway between anchors on the first picked row",
            vec![
                Toggle("b"),
                Toggle("c"),
                Toggle("f"),
                Toggle("c"),
                Range("d"),
            ],
            &["b", "f", "c", "d"],
        ),
        (
            "a range keeps picks made outside it",
            vec![Toggle("a"), Toggle("d"), Range("f")],
            &["a", "d", "e", "f"],
        ),
        (
            "a range to a row no longer listed with a pivot picks it alone",
            vec![Toggle("b"), Range("z")],
            &["b", "z"],
        ),
        (
            "a range to a row no longer listed without a pivot does nothing",
            vec![Range("z")],
            &[],
        ),
        (
            "select all picks every listed row in order",
            vec![Toggle("c"), All],
            &["a", "b", "c", "d", "e", "f"],
        ),
        (
            "select all with every row picked clears",
            vec![All, All],
            &[],
        ),
        (
            "a range after select all starts from the farthest end",
            vec![All, Toggle("c"), Range("d")],
            &["a", "b", "d", "e", "f", "c"],
        ),
        (
            "keeping the listed rows drops the rest",
            vec![Toggle("a"), Toggle("z"), Keep(&["a", "b"])],
            &["a"],
        ),
    ]
}

#[test]
fn ranges_pick_the_rows_between() {
    for (name, steps, expected) in cases().into_iter().chain(anchored()) {
        assert_eq!(run(&steps).picked(), expected, "{name}");
    }
}

#[test]
fn a_range_kept_whole_still_trims_toward_its_pivot() {
    let mut selection = run(&[Toggle("b"), Range("d"), Keep(&LISTED)]);
    selection.range(&LISTED, &"c");
    assert_eq!(selection.picked(), ["b"]);
}

#[test]
fn a_pivot_that_left_the_list_starts_the_range_again_from_the_next_pick() {
    let mut selection = run(&[Toggle("gone"), Range("c")]);
    assert_eq!(selection.picked(), ["gone", "c"]);
    selection.range(&LISTED, &"e");
    assert_eq!(selection.picked(), ["gone", "c", "d", "e"]);
}

#[test]
fn a_head_that_left_the_list_starts_the_range_again_from_the_next_pick() {
    let mut selection = run(&[Toggle("b"), Range("d"), Keep(&["a", "b", "c", "e", "f"])]);
    selection.range(&["a", "b", "c", "e", "f"], &"f");
    assert_eq!(selection.picked(), ["b", "c", "e", "f"]);
}

#[test]
fn extending_from_a_disabled_or_missing_anchor_never_builds_a_partial_invalid_span() {
    let anchor = super::RangeAnchor {
        key: "d",
        base: vec!["f", "b"],
    };
    assert_eq!(
        anchor.extend(&LISTED, &"a", true, |k| *k != "d"),
        Some(vec!["f", "b", "a", "c"])
    );
    assert_eq!(
        anchor.extend(&LISTED, &"a", false, |k| *k != "d"),
        Some(vec!["a", "b", "c"])
    );
    assert_eq!(anchor.extend(&LISTED, &"z", false, |_| true), None);
    assert_eq!(anchor.extend(&["a"], &"a", false, |_| true), None);
}

#[test]
fn repeated_keys_can_be_toggled_off_with_one_press() {
    let rows = ["b", "a", "b"];
    let mut all = Selection::default();
    all.toggle_all(&rows);

    for mut selection in [Selection::of(rows.to_vec()), all] {
        assert_eq!(selection.picked(), ["b", "a"]);
        selection.toggle(&"b");
        assert_eq!(selection.picked(), ["a"]);
    }
}
