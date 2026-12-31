use super::{Effect, Input, Listbox, Pointer, Reveal};
use crate::Ms;
use crate::behavior::collection::{Collection, Item};
use crate::behavior::roving::Nav;

fn rows() -> Collection<'static, &'static str> {
    Collection::new()
        .group([Item::new("a").label("Alpha"), Item::new("b").label("Beta")])
        .group([
            Item::new("c").label("Gamma").enabled(false),
            Item::new("d").label("Delta"),
        ])
}

#[test]
fn keys_reveal_what_they_light_and_the_pointer_lights_without_scrolling() {
    let rows = rows();
    let mut list = Listbox::looping();
    let mut step = |input| list.on(input, &rows);
    assert_eq!(
        step(Input::Nav(Nav::Next)),
        vec![Effect::Reveal(Reveal::Start)]
    );
    assert_eq!(step(Input::Point("d")), vec![]);
    assert_eq!(
        step(Input::Nav(Nav::Previous)),
        vec![Effect::Reveal(Reveal::Row("b"))]
    );
    assert_eq!(step(Input::Point("c")), vec![]);
    assert_eq!(step(Input::Activate), vec![Effect::Activate("b")]);
    assert_eq!(
        step(Input::Type { c: 'd', now: Ms(0) }),
        vec![Effect::Reveal(Reveal::Head("d"))],
        "the first row a group can reach brings its head with it"
    );
    assert_eq!(step(Input::Press("c")), vec![]);
    assert_eq!(step(Input::Press("a")), vec![Effect::Activate("a")]);
    assert_eq!(
        step(Input::Nav(Nav::First)),
        vec![Effect::Reveal(Reveal::Start)],
        "a key on the lit row still brings it back into view"
    );
    assert_eq!(step(Input::Reset), vec![Effect::Reveal(Reveal::Start)]);
    assert_eq!(step(Input::Activate), vec![]);
}

type Case<'a> = (
    Listbox<&'static str>,
    &'a [Input<&'static str>],
    &'a Collection<'static, &'static str>,
    Option<&'static str>,
);

#[test]
fn a_list_that_keeps_one_lit_falls_back_to_the_first_row_and_leaving_clears_only_a_pointed_row() {
    let rows = rows();
    let gone = Collection::from_iter([Item::new("b"), Item::new("d")]);
    let cases: [Case; 5] = [
        (Listbox::looping().keeps_one_lit(), &[], &rows, Some("a")),
        (
            Listbox::looping().keeps_one_lit(),
            &[Input::Light("a")],
            &gone,
            Some("b"),
        ),
        (
            Listbox::looping().keeps_one_lit(),
            &[Input::Point("d"), Input::Leave],
            &rows,
            Some("d"),
        ),
        (
            Listbox::looping(),
            &[Input::Point("d"), Input::Leave],
            &rows,
            None,
        ),
        (
            Listbox::looping(),
            &[Input::Nav(Nav::Last), Input::Leave],
            &rows,
            Some("d"),
        ),
    ];
    for (mut list, inputs, shown, lit) in cases {
        for input in inputs {
            list.on(*input, &rows);
        }
        assert_eq!(list.lit(shown).copied(), lit, "{inputs:?}");
    }
}

#[test]
fn a_pointer_counts_as_moved_only_once_its_point_changes_and_a_key_waits_for_the_next_move() {
    let mut pointer = Pointer::default();
    assert!(!pointer.report([10.0, 10.0]), "the first report only notes");
    assert!(!pointer.report([10.0, 10.0]), "a resting pointer");
    assert!(pointer.report([10.0, 12.0]));
    assert!(pointer.report([10.0, 12.0]), "the same move heard twice");
    pointer.still();
    assert!(
        !pointer.report([10.0, 12.0]),
        "rows moved under a still pointer"
    );
    assert!(pointer.report([11.0, 12.0]));
}

#[test]
fn space_types_while_a_typeahead_runs_and_takes_the_lit_row_otherwise() {
    let rows = Collection::from_iter([
        Item::new("a").label("Weekly sync"),
        Item::new("b").label("Weekly design"),
    ]);
    let mut list = Listbox::looping();
    let mut step = |input| list.on(input, &rows);
    for c in "weekly".chars() {
        step(Input::Type { c, now: Ms(100) });
    }
    step(Input::Space { now: Ms(200) });
    assert_eq!(
        step(Input::Type {
            c: 'd',
            now: Ms(300)
        }),
        vec![Effect::Reveal(Reveal::Row("b"))]
    );
    assert_eq!(
        step(Input::Space { now: Ms(2000) }),
        vec![Effect::Activate("b")]
    );
}

use super::{Activation, Edge, Event, Filter, Filtered, Focus, FocusTarget, Highlight, Policy};
use crate::behavior::choice::{Checked, Choice};
use crate::behavior::filter::{Item as OptionItem, Row};
use crate::behavior::roving::{Arrow, Key, KeyEvent, Modifiers};

#[test]
fn virtual_focus_preserves_text_keys_and_reports_visible_indexes_and_the_end() {
    let rows = rows();
    let mut list = Listbox::looping().with_focus(Focus::Virtual);
    assert_eq!(Focus::Virtual.navigation(KeyEvent::new(Key::Home)), None);
    let mut down = KeyEvent::new(Key::Arrow(Arrow::Down));
    down.modifiers.command = true;
    assert_eq!(Focus::Virtual.navigation(down), Some(Nav::Last));
    let result = list.update(Input::Nav(Nav::Next), &rows);
    assert_eq!(result.highlight, Highlight::At { key: "a", index: 0 });
    assert!(!result.end_reached);
    assert_eq!(result.focus, None);
    assert_eq!(list.active_descendant(&rows), Some(&"a"));
    assert_eq!(
        list.update(Input::Type { c: 'd', now: Ms(0) }, &rows)
            .effects,
        []
    );
    assert_eq!(
        list.update(Input::Point("c"), &rows).highlight,
        Highlight::Unchanged
    );
    let pointed = list.update(Input::Point("d"), &rows);
    assert_eq!(pointed.highlight, Highlight::At { key: "d", index: 3 });
    assert!(pointed.end_reached);
    assert_eq!(pointed.effects, []);
    assert_eq!(pointed.focus, None);
    assert_eq!(
        list.update(Event::Blur, &rows).highlight,
        Highlight::Cleared
    );
    assert_eq!(list.active_descendant(&rows), None);
}

#[test]
fn real_focus_follows_keys_and_recovers_when_the_option_is_filtered_out() {
    let rows = rows();
    let mut list = Listbox::stopping();
    assert_eq!(
        Focus::Real.navigation(KeyEvent::new(Key::End)),
        Some(Nav::Last)
    );
    assert_eq!(list.update(Event::Focused("b"), &rows).focus, None);
    let moved = list.update(Input::Nav(Nav::Next), &rows);
    assert_eq!(moved.effects, [Effect::Reveal(Reveal::Head("d"))]);
    assert_eq!(moved.focus, Some(FocusTarget::Option("d")));
    assert_eq!(list.active_descendant(&rows), None);
    let empty = Collection::new();
    let removed = list.update(Event::RowsChanged, &empty);
    assert_eq!(removed.highlight, Highlight::Cleared);
    assert_eq!(removed.focus, Some(FocusTarget::ListIfLost));
    assert_eq!(list.update(Input::Activate, &rows).effects, []);
    assert_eq!(list.update(Input::Light("c"), &rows).effects, []);
}

#[test]
fn edge_placement_survives_deferred_results_until_the_next_user_move() {
    let full = rows();
    let mut list = Listbox::looping().with_focus(Focus::Virtual);
    let partial = Collection::from_iter([Item::new("b"), Item::new("c").enabled(false)]);
    list.update(Event::Place(Edge::First), &Collection::new());
    let update = list.update(Event::RowsChanged, &partial);
    assert!(update.end_reached);
    assert_eq!(list.active_descendant(&partial), Some(&"b"));
    list.update(Event::RowsChanged, &full);
    assert_eq!(list.active_descendant(&full), Some(&"a"));
    list.update(Input::Nav(Nav::Next), &full);
    list.update(Event::RowsChanged, &full);
    assert_eq!(list.active_descendant(&full), Some(&"b"));
    list.update(Event::Place(Edge::Last), &full);
    assert_eq!(list.active_descendant(&full), Some(&"d"));
    let empty = list.update(Event::RowsChanged, &Collection::new());
    assert_eq!(empty.highlight, Highlight::Cleared);
    assert_eq!(list.active_descendant(&full), None);
}

fn data() -> Vec<Row<'static, u8>> {
    vec![
        Row::Item(OptionItem::new(0, "Apple")),
        Row::Separator,
        Row::Label(5),
        Row::Item(OptionItem::new(1, " Bluebérry").group(5)),
        Row::Item(OptionItem::new(2, "Raspberry").group(5)),
        Row::Item(OptionItem::new(3, "Blackberry").group(5).enabled(false)),
        Row::Separator,
        Row::Item(OptionItem::new(4, "Pear").search("green")),
    ]
}

#[test]
fn filtering_matches_labels_and_keywords_and_ranking_preserves_groups_and_ties() {
    let data = data();
    assert_eq!(Filter::Off.apply(&data, "zz").rows(), data);
    assert_eq!(
        Filter::StartsWith.apply(&data, " blueBe ").rows(),
        [data[2], data[3]]
    );
    assert_eq!(Filter::Contains.apply(&data, "REE").rows(), [data[7]]);
    assert_eq!(Filter::Contains.apply(&data, "pe").rows(), [data[7]]);
    assert_eq!(
        Filter::Contains.apply(&data, "p").rows(),
        [data[0], data[1], data[2], data[4], data[6], data[7]]
    );
    let ranked = Filtered::ranked(&data, "r", |item, _| match item.key {
        2 => 3,
        1 | 3 => 2,
        0 => 1,
        _ => 0,
    });
    assert_eq!(ranked.rows(), [data[2], data[4], data[3], data[5], data[0]]);
    assert_eq!(ranked.collection().groups(), [0, 3]);
    assert_eq!(ranked.selectable(None), [2, 1, 0]);
    assert_eq!(Filtered::ranked(&data, " ", |_, _| panic!()).rows(), data);
}

#[test]
fn select_all_accounts_for_hidden_and_disabled_picks_groups_and_limits() {
    let visible = Filter::Contains.apply(&data(), "berry");
    let mut choice = Choice::multiple(vec![4, 1, 3]).limited_to(4);
    assert_eq!(visible.select_all(None, &choice).checked, Checked::Mixed);
    assert!(visible.select_all(Some(6), &choice).disabled);
    assert!(!visible.toggle_all(None, &mut choice, |_| false));
    assert!(visible.toggle_all(None, &mut choice, |_| true));
    assert_eq!(choice.value(), [4, 1, 3, 2]);
    assert_eq!(visible.select_all(Some(5), &choice).checked, Checked::On);
    let all = Filter::Off.apply(&data(), "");
    assert!(all.select_all(None, &choice).disabled);
    assert!(!all.toggle_all(None, &mut choice, |_| panic!()));
    assert!(all.toggle_all(Some(5), &mut choice, |_| true));
    assert_eq!(choice.value(), [4, 3]);
    assert!(all.select_all(None, &Choice::single(Some(1))).disabled);
}

#[test]
fn single_selection_follows_focus_and_can_be_deselectable_on_press() {
    let rows = rows();
    let mut list = Listbox::looping();
    let mut choice = Choice::single(None);
    let mut go = |input, deselectable| {
        list.select(
            input,
            &rows,
            &mut choice,
            Policy {
                deselectable,
                ..Policy::default()
            },
            Modifiers::default(),
            |_| true,
        );
        choice.first().copied()
    };
    assert_eq!(go(Input::Nav(Nav::Next), false), Some("a"));
    assert_eq!(go(Input::Point("b"), false), Some("a"));
    assert_eq!(go(Input::Show, false), Some("a"));
    assert_eq!(go(Input::Activate, false), Some("b"));
    assert_eq!(go(Input::Press("b"), false), Some("b"));
    assert_eq!(go(Input::Press("b"), true), None);
    assert_eq!(go(Input::Press("c"), false), None);
}

#[test]
fn multiple_selection_can_wait_for_activation_or_follow_focus_and_shift_never_wraps() {
    let rows = rows();
    let mut list = Listbox::looping();
    let mut choice = Choice::multiple(vec!["x"]);
    let mut go = |input, activation, shift, command| {
        list.select(
            input,
            &rows,
            &mut choice,
            Policy {
                activation,
                deselectable: false,
            },
            Modifiers {
                shift,
                command,
                alt: false,
            },
            |_| true,
        );
        choice.value().to_vec()
    };
    let next = Input::Nav(Nav::Next);
    let prev = Input::Nav(Nav::Previous);
    assert_eq!(go(next, Activation::ByMode, false, false), ["x"]);
    assert_eq!(go(next, Activation::ByMode, true, false), ["x", "a", "b"]);
    assert_eq!(
        go(next, Activation::Manual, true, false),
        ["x", "a", "b", "d"]
    );
    assert_eq!(
        go(next, Activation::Manual, true, false),
        ["x", "a", "b", "d"]
    );
    assert_eq!(go(prev, Activation::Automatic, true, false), ["a", "b"]);
    assert_eq!(go(prev, Activation::Automatic, false, true), ["a", "b"]);
    assert_eq!(
        go(Input::Activate, Activation::Automatic, false, true),
        ["b"]
    );
    assert_eq!(
        go(Input::Press("d"), Activation::Automatic, false, false),
        ["d"]
    );
    assert_eq!(go(next, Activation::Automatic, false, false), ["a"]);
}

#[test]
fn a_veto_keeps_selection_independent_of_virtual_navigation_and_space_activates() {
    let rows = rows();
    let mut list = Listbox::looping().with_focus(Focus::Virtual);
    let mut choice = Choice::single(Some("b"));
    let denied = list.select(
        Input::Nav(Nav::Next),
        &rows,
        &mut choice,
        Policy::default(),
        Modifiers::default(),
        |_| false,
    );
    assert_eq!(list.active_descendant(&rows), Some(&"a"));
    assert!(!denied.selection_changed);
    assert_eq!(choice.first(), Some(&"b"));
    assert_eq!(choice.anchor(), None);
    let pressed = list.select(
        Input::Space { now: Ms(0) },
        &rows,
        &mut choice,
        Policy::default(),
        Modifiers::default(),
        |_| true,
    );
    assert!(pressed.selection_changed);
    assert_eq!(choice.first(), Some(&"a"));
}

#[test]
fn page_steps_count_enabled_options_and_clamp_even_when_arrows_loop() {
    let rows = (0..15)
        .map(|n| Item::new(n).enabled(n != 2 && n != 14))
        .collect();
    let mut list = Listbox::looping();
    list.update(Event::Place(Edge::First), &rows);
    list.update(Input::Nav(Nav::PageDown), &rows);
    assert_eq!(list.held(), Some(&11));
    list.update(Input::Nav(Nav::PageDown), &rows);
    assert_eq!(list.held(), Some(&13));
    list.update(Event::Move(isize::MIN), &rows);
    assert_eq!(list.held(), Some(&0));
    list.update(Event::Move(-1), &rows);
    assert_eq!(list.held(), Some(&13));
}

#[test]
fn direct_light_ignores_disabled_and_missing_targets_just_like_update() {
    let mut list = Listbox::stopping();
    list.on(Input::Light("b"), &rows());
    for key in ["c", "missing"] {
        assert_eq!(list.on(Input::Light(key), &rows()), vec![]);
        assert_eq!(list.held(), Some(&"b"));
        assert_eq!(list.on(Input::Activate, &rows()), [Effect::Activate("b")]);
    }
}
