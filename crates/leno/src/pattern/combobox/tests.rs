use super::{Combobox, Event, Focus, Form, Input, Key, List};
use crate::behavior::chips::{self, Key as ChipKey};
use crate::behavior::choice::Mode;
use crate::behavior::filter::{Item, Matching, Row};
use crate::behavior::listbox::{self, Reveal};
use crate::behavior::popup::Reason;
use crate::behavior::roving::Nav;

const TOP: Event<u8> = Event::Show(Reveal::Start);

fn rows() -> Vec<Row<'static, u8>> {
    vec![
        Row::Item(Item::new(1, "Apple")),
        Row::Item(Item::new(2, "Banana")),
        Row::Item(Item::new(3, "Cherry")),
    ]
}

fn edit(text: &str) -> Input<u8> {
    Input::Edit(text.to_owned())
}

fn down() -> Input<u8> {
    Input::List(listbox::Input::Nav(Nav::Next))
}

fn text(text: &str) -> Event<u8> {
    Event::Text(text.to_owned())
}

#[test]
fn a_single_field_snaps_back_to_its_pick_and_emptying_it_clears_the_value() {
    let rows = rows();
    let mut combo = Combobox::new(Form::Field, Mode::Single).with_text("Banana");
    let banana = List {
        rows: &rows,
        chosen: &[2],
        label: "Banana",
    };
    assert_eq!(combo.on(edit("Banan"), &banana), [Event::Open, TOP]);
    assert_eq!(combo.on(edit("Bz"), &banana), [TOP]);
    assert!(combo.shown(&rows).empty());
    assert_eq!(
        combo.on(Input::Key(Key::Escape), &banana),
        [Event::Close(Reason::EscapeKey), text("Banana")]
    );
    assert_eq!(
        combo.on(down(), &banana),
        [Event::Open, Event::Show(Reveal::Row(2))]
    );
    assert_eq!(combo.highlight(), Some(&2));
    assert_eq!(combo.on(down(), &banana), [Event::Show(Reveal::Row(3))]);
    assert_eq!(
        combo.on(Input::Key(Key::Return), &banana),
        [
            Event::Pick(3),
            Event::Close(Reason::ItemPress),
            text("Cherry")
        ]
    );
    let cherry = List {
        rows: &rows,
        chosen: &[3],
        label: "Cherry",
    };
    assert_eq!(combo.on(edit(""), &cherry), [Event::Clear]);
    assert!(!combo.is_open());
}

#[test]
fn multiple_keeps_the_list_open_and_chips_go_by_backspace() {
    let rows = rows();
    let mut combo = Combobox::new(Form::Field, Mode::Multiple);
    let list = |chosen| List {
        rows: &rows,
        chosen,
        label: "",
    };
    assert_eq!(combo.on(edit("ch"), &list(&[1, 2])), [Event::Open, TOP]);
    assert_eq!(
        combo.on(Input::Key(Key::Return), &list(&[1, 2])),
        [Event::Pick(3), text(""), Event::Show(Reveal::Row(3))]
    );
    assert!(combo.is_open());
    assert_eq!((combo.query(), combo.highlight()), ("", Some(&3)));
    assert_eq!(
        combo.on(
            Input::Chips(chips::Input::Backspace { empty: true }),
            &list(&[1, 2, 3])
        ),
        [Event::Unpick(3)]
    );
    assert_eq!(
        combo.on(
            Input::Chips(chips::Input::Left { at_start: true }),
            &list(&[1, 2])
        ),
        [Event::Focus(Focus::Chip(1))]
    );
    assert_eq!(
        combo.on(
            Input::Chips(chips::Input::Chip(1, ChipKey::Delete)),
            &list(&[1, 2])
        ),
        [Event::Unpick(2), Event::Focus(Focus::Chip(0))]
    );
    assert_eq!(
        combo.on(
            Input::Chips(chips::Input::Chip(0, ChipKey::Backspace)),
            &list(&[1])
        ),
        [Event::Unpick(1), Event::Focus(Focus::Input)]
    );
}

#[test]
fn free_text_commits_on_return_and_focus_out_and_list_only_drops_it() {
    let rows = rows();
    let empty = List {
        rows: &rows,
        chosen: &[],
        label: "",
    };
    let mut free = Combobox::new(Form::Field, Mode::Single).free_text();
    assert_eq!(free.on(edit("ban"), &empty), [Event::Open, TOP]);
    assert_eq!(free.highlight(), None);
    free.on(down(), &empty);
    assert_eq!(free.highlight(), Some(&2));
    free.on(down(), &empty);
    assert_eq!(
        free.highlight(),
        None,
        "past the end hands back to the input"
    );
    assert_eq!(
        free.on(Input::Key(Key::Return), &empty),
        [Event::Commit("ban".to_owned()), Event::Close(Reason::None)]
    );
    free.on(edit(" bao@x.com "), &empty);
    assert_eq!(
        free.on(Input::FocusOut, &empty),
        [
            Event::Commit("bao@x.com".to_owned()),
            text("bao@x.com"),
            Event::Close(Reason::FocusOut)
        ]
    );
    let mut strict = Combobox::new(Form::Field, Mode::Single);
    strict.on(edit("ban"), &empty);
    assert_eq!(strict.highlight(), Some(&2));
    strict.on(edit("bao@x.com"), &empty);
    assert_eq!(strict.on(Input::Key(Key::Return), &empty), []);
    assert_eq!((strict.is_open(), strict.text()), (true, "bao@x.com"));
}

#[test]
fn pressing_the_chosen_row_of_a_single_list_still_picks_it() {
    let rows = rows();
    let banana = List {
        rows: &rows,
        chosen: &[2],
        label: "Banana",
    };
    for form in [Form::Field, Form::Popup] {
        let mut combo = Combobox::new(form, Mode::Single);
        combo.on(Input::TriggerPress, &banana);
        let events = combo.on(Input::List(listbox::Input::Press(2)), &banana);
        assert_eq!(events.first(), Some(&Event::Pick(2)), "{form:?}");
        assert!(!combo.is_open(), "{form:?}");
    }
}

#[test]
fn a_multiple_popup_takes_chip_keys_as_the_field_does() {
    let rows = rows();
    let list = List {
        rows: &rows,
        chosen: &[1, 2],
        label: "",
    };
    let mut combo = Combobox::new(Form::Popup, Mode::Multiple);
    combo.on(Input::TriggerPress, &list);
    assert_eq!(
        combo.on(Input::Chips(chips::Input::Backspace { empty: true }), &list),
        [Event::Unpick(2)]
    );
    assert_eq!(
        combo.on(Input::Chips(chips::Input::Remove(0)), &list),
        [Event::Unpick(1), Event::Focus(Focus::Input)]
    );
    assert!(combo.is_open());
}

#[test]
fn exact_labels_outrank_partial_matches_on_edit_but_allow_manual_navigation() {
    let rows = [
        Row::Item(Item::new(1, "Pineapple")),
        Row::Item(Item::new(2, "Apple")),
    ];
    let list = List {
        rows: &rows,
        chosen: &[],
        label: "",
    };
    let mut combo = Combobox::new(Form::Field, Mode::Single);
    combo.on(edit("APPLE"), &list);
    assert_eq!(combo.highlight(), Some(&2));
    combo.on(down(), &list);
    assert_eq!(
        combo.on(Input::Key(Key::Return), &list).first(),
        Some(&Event::Pick(1))
    );
}

fn countries() -> Vec<Row<'static, u8>> {
    let names = [
        "Bali",
        "Burundi",
        "Hungary",
        "Malibu",
        "United Kingdom",
        "United States",
    ];
    let keys = 0..;
    keys.zip(names)
        .map(|(key, name)| Row::Item(Item::new(key, name)))
        .collect()
}

fn none<'a>(rows: &'a [Row<'a, u8>]) -> List<'a, u8> {
    List {
        rows,
        chosen: &[],
        label: "",
    }
}

fn order(combo: &Combobox<u8>, rows: &[Row<'_, u8>]) -> Vec<u8> {
    combo.shown(rows).selectable(None)
}

#[test]
fn the_best_match_is_the_first_row_and_the_lit_one() {
    let rows = countries();
    let list = none(&rows);
    let mut combo = Combobox::new(Form::Field, Mode::Single);
    combo.on(edit("un"), &list);
    assert_eq!(order(&combo, &rows), [4, 5, 1, 2]);
    assert_eq!(combo.highlight(), Some(&4));
    combo.on(edit("mali"), &list);
    assert_eq!(
        order(&combo, &rows),
        [3, 0],
        "a typo comes after a real match"
    );
    assert_eq!(combo.highlight(), Some(&3));
    combo.on(down(), &list);
    assert_eq!(combo.highlight(), Some(&0), "arrows follow the drawn order");
}

#[test]
fn typing_returns_to_the_top_and_a_trailing_space_does_not() {
    let rows = countries();
    let list = none(&rows);
    let mut combo = Combobox::new(Form::Field, Mode::Single);
    assert_eq!(combo.on(edit("u"), &list), [Event::Open, TOP]);
    combo.on(down(), &list);
    assert_eq!(combo.highlight(), Some(&5));
    assert_eq!(combo.on(edit("u "), &list), []);
    assert_eq!(combo.highlight(), Some(&5));
    assert_eq!(combo.on(edit("un"), &list), [TOP]);
    assert_eq!(combo.highlight(), Some(&4));
    assert_eq!(combo.on(edit("unzz"), &list), [TOP]);
    assert_eq!(combo.highlight(), None);
    assert_eq!(combo.on(edit("un"), &list), [TOP]);
    assert_eq!(combo.highlight(), Some(&4));
}

#[test]
fn opening_shows_the_choice_and_emptying_the_search_returns_to_it() {
    let rows = countries();
    let list = List {
        rows: &rows,
        chosen: &[5],
        label: "United States",
    };
    let shown = Event::Show(Reveal::Row(5));
    let mut popup = Combobox::new(Form::Popup, Mode::Single);
    assert_eq!(
        popup.on(Input::TriggerPress, &list),
        [Event::Open, shown.clone()]
    );
    popup.on(edit("bali"), &list);
    assert_eq!(popup.highlight(), Some(&0));
    assert_eq!(popup.on(edit(""), &list), [shown]);
    assert_eq!(popup.highlight(), Some(&5));

    let mut field = Combobox::new(Form::Field, Mode::Single).with_text("United States");
    field.on(Input::InputPress, &list);
    assert_eq!(field.on(edit(""), &list), [Event::Clear, TOP]);
    assert_eq!(field.highlight(), None, "Return must not pick it again");
    field.on(edit("b"), &list);
    field.on(edit(""), &none(&rows));
    assert_eq!(field.highlight(), None, "Return must not pick a row again");
}

#[test]
fn late_rows_keep_a_highlight_only_once_someone_moved_it() {
    let rows = countries();
    let mut combo = Combobox::new(Form::Field, Mode::Single).matching(Matching::External);
    assert_eq!(combo.on(edit("u"), &none(&[])), [Event::Open, TOP]);
    assert_eq!(combo.on(Input::RowsChanged, &none(&rows[4..])), [TOP]);
    assert_eq!(combo.highlight(), Some(&4));
    assert_eq!(combo.on(Input::RowsChanged, &none(&rows[2..])), [TOP]);
    assert_eq!(combo.highlight(), Some(&2));
    combo.on(down(), &none(&rows[2..]));
    assert_eq!(combo.on(Input::RowsChanged, &none(&rows)), []);
    assert_eq!(combo.highlight(), Some(&3));
    assert_eq!(combo.on(Input::RowsChanged, &none(&rows[4..])), [TOP]);
    assert_eq!(combo.highlight(), Some(&4));
}

#[test]
fn picking_a_match_shows_it_again_among_all_rows() {
    let rows = countries();
    let mut combo = Combobox::new(Form::Field, Mode::Multiple);
    combo.on(edit("states"), &none(&rows));
    let events = combo.on(Input::Key(Key::Return), &none(&rows));
    assert_eq!(
        events,
        [Event::Pick(5), text(""), Event::Show(Reveal::Row(5))]
    );
    let events = combo.on(Input::Key(Key::Return), &none(&rows));
    assert_eq!(events, [Event::Pick(5)], "no rows moved");
}

#[test]
fn escape_never_throws_away_free_text() {
    let rows = countries();
    let list = none(&rows);
    let mut free = Combobox::new(Form::Field, Mode::Single).free_text();
    free.on(edit("bal"), &list);
    free.on(Input::Key(Key::Escape), &list);
    assert!(!free.is_open());
    assert_eq!(free.on(Input::Key(Key::Escape), &list), [Event::Pass]);
    assert_eq!(free.text(), "bal");
}

#[test]
fn a_cleared_open_field_leaves_nothing_for_return() {
    let rows = countries();
    let list = List {
        rows: &rows,
        chosen: &[5],
        label: "United States",
    };
    let mut field = Combobox::new(Form::Field, Mode::Single).with_text("United States");
    field.on(Input::InputPress, &list);
    field.on(Input::ClearPress, &list);
    assert_eq!((field.is_open(), field.highlight()), (true, None));
    field.on(Input::RowsChanged, &none(&rows));
    assert_eq!(field.highlight(), None);

    let mut tags = Combobox::new(Form::Field, Mode::Multiple);
    tags.on(edit("b"), &list);
    tags.on(edit(""), &list);
    assert_eq!(tags.highlight(), None, "Return must not take the chip out");
}

#[test]
fn a_pointer_that_leaves_the_list_keeps_a_row_for_return() {
    let rows = countries();
    let mut field = Combobox::new(Form::Field, Mode::Single);
    field.on(edit("states"), &none(&rows));
    field.on(Input::List(listbox::Input::Point(5)), &none(&rows));
    field.on(Input::List(listbox::Input::Leave), &none(&rows));
    assert_eq!(field.highlight(), Some(&5));
}

#[test]
fn suggestions_reopen_for_the_text_and_show_all_beside_a_taken_one() {
    let rows = rows();
    let list = List {
        rows: &rows,
        chosen: &[],
        label: "",
    };
    let mut free = Combobox::new(Form::Field, Mode::Single).free_text();
    free.on(edit("che"), &list);
    free.on(Input::Key(Key::Escape), &list);
    free.on(down(), &list);
    assert_eq!((free.query(), free.highlight()), ("che", Some(&3)));
    free.on(Input::Key(Key::Return), &list);
    assert_eq!(free.text(), "Cherry");
    free.on(down(), &list);
    assert_eq!((free.query(), free.highlight()), ("", Some(&1)));
}

#[test]
fn emptied_free_text_is_committed_once_it_is_left() {
    let rows = rows();
    let list = |label| List {
        rows: &rows,
        chosen: &[],
        label,
    };
    let mut free = Combobox::new(Form::Field, Mode::Single)
        .free_text()
        .with_text("Kiwi");
    assert_eq!(free.on(edit(""), &list("Kiwi")), []);
    assert_eq!(
        free.on(Input::FocusOut, &list("Kiwi")),
        [Event::Commit(String::new())]
    );
    assert_eq!(free.on(Input::FocusOut, &list("")), []);
}

#[test]
fn return_and_leaving_settle_text_that_was_edited_while_closed() {
    let rows = rows();
    let list = List {
        rows: &rows,
        chosen: &[1],
        label: "Apple",
    };
    let free = || Combobox::new(Form::Field, Mode::Single).free_text();
    let mut chosen = free().with_text("Apple");
    chosen.on(down(), &list);
    assert_eq!(chosen.highlight(), Some(&1));
    chosen.on(edit(""), &list);
    assert_eq!(chosen.highlight(), None, "Return must not pick it again");

    let mut emptied = free().with_text("Apple");
    let left = List {
        chosen: &[],
        ..list
    };
    emptied.on(edit(""), &left);
    assert_eq!(
        emptied.on(Input::Key(Key::Return), &left),
        [Event::Commit(String::new()), Event::Pass]
    );

    let mut spaced = free().with_text("Apple ");
    assert_eq!(spaced.on(Input::FocusOut, &left), [text("Apple")]);
}
