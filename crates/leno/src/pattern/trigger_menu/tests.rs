use super::{Event, Input, TriggerMenu};
use crate::behavior::filter::{Item, Matching, Row};
use crate::behavior::listbox::Reveal;
use crate::behavior::roving::Nav;
use crate::behavior::trigger::{Boundary, Rule};

const NOTHING: [Event<u8>; 0] = [];

fn rows() -> [Row<'static, u8>; 5] {
    [
        Row::Label(0),
        Row::Item(Item::new(1, "Ada").group(0)),
        Row::Item(Item::new(2, "Alan").group(0)),
        Row::Item(Item::new(3, "Barbara").group(0).enabled(false)),
        Row::Item(Item::new(4, "Grace").search("hopper")),
    ]
}

fn menu() -> TriggerMenu<u8> {
    TriggerMenu::new([Rule::new("@"), Rule::new("/").boundary(Boundary::Start)])
}

fn text(text: &str, by_user: bool) -> Input<u8> {
    Input::Text {
        text: text.to_owned(),
        caret: Some(text.len()),
        by_user,
    }
}

fn typed(value: &str) -> TriggerMenu<u8> {
    let mut menu = menu();
    menu.on(text(value, true), &rows());
    menu
}

fn chosen(events: &[Event<u8>]) -> Option<(u8, std::ops::Range<usize>)> {
    events.iter().find_map(|event| match event {
        Event::Choose { key, found } => Some((*key, found.range.clone())),
        Event::Show(_) => None,
    })
}

#[test]
fn typing_opens_narrows_and_closes_the_list() {
    let mut menu = menu();
    let events = menu.on(text("hi @", true), &rows());
    assert_eq!(events, [Event::Show(Reveal::Start)]);
    assert_eq!(menu.highlight(&rows()), Some(1));
    menu.on(text("hi @al", true), &rows());
    assert_eq!(menu.highlight(&rows()), Some(2));
    assert_eq!(menu.typed(), Some("@al"));
    menu.on(text("hi @al ", true), &rows());
    assert!(menu.active().is_none());
    assert!(menu.shown(&rows()).empty());
}

#[test]
fn the_rule_tells_which_rows_to_show() {
    assert_eq!(typed("/").active().map(|found| found.rule), Some(1));
    assert!(typed("so /").active().is_none());
}

#[test]
fn a_changed_query_moves_the_highlight_back_to_the_best_match() {
    let mut menu = typed("@");
    menu.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(menu.highlight(&rows()), Some(2));
    menu.on(text("@a", true), &rows());
    assert_eq!(menu.highlight(&rows()), Some(1));
}

#[test]
fn return_reports_what_the_choice_replaces() {
    let mut menu = typed("hi @gr");
    let events = menu.on(Input::Return, &rows());
    assert_eq!(chosen(&events), Some((4, 3..6)));
    assert!(menu.active().is_none());
    assert_eq!(menu.on(Input::Return, &rows()), NOTHING);
}

#[test]
fn a_written_name_stays_closed_while_typing_goes_on() {
    let mut menu = TriggerMenu::new([Rule::new("@").words(3)]);
    menu.on(text("@ad", true), &rows());
    let events = menu.on(Input::Return, &rows());
    let [Event::Choose { found, .. }] = events.as_slice() else {
        unreachable!("no choice")
    };
    let edit = menu.write(found, "@Ada").unwrap();
    assert_eq!((edit.range.clone(), edit.text.as_str()), (0..3, "@Ada "));
    menu.on(text("@Ada ", false), &rows());
    menu.on(text("@Ada L", true), &rows());
    assert!(menu.active().is_none());
    assert_eq!(
        menu.write(
            &super::Match {
                range: 50..60,
                ..found.clone()
            },
            "x"
        ),
        None
    );
}

#[test]
fn a_refused_choice_leaves_the_text_and_opens_again_on_typing() {
    let mut menu = typed("@a");
    menu.on(Input::Return, &rows());
    menu.on(text("@al", true), &rows());
    assert_eq!(menu.highlight(&rows()), Some(2));
}

#[test]
fn a_disabled_row_is_passed_over_and_cannot_be_chosen() {
    let mut menu = typed("@");
    assert_eq!(chosen(&menu.on(Input::Press(3), &rows())), None);
    menu.on(Input::Nav(Nav::Next), &rows());
    menu.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(menu.highlight(&rows()), Some(4));
    menu.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(menu.highlight(&rows()), Some(1));
}

#[test]
fn nothing_is_lit_when_no_row_can_be_chosen() {
    let mut menu = typed("@barbara");
    assert!(!menu.shown(&rows()).empty());
    assert_eq!(menu.highlight(&rows()), None);
    assert_eq!(menu.on(Input::Return, &rows()), NOTHING);
    assert!(menu.active().is_some());
}

#[test]
fn escape_keeps_it_closed_until_it_is_asked_for() {
    let mut menu = typed("@a");
    menu.on(Input::Escape, &rows());
    menu.on(text("@al", true), &rows());
    assert!(menu.active().is_none());
    assert_eq!(menu.on(Input::Open, &rows()), [Event::Show(Reveal::Start)]);
    assert_eq!(menu.highlight(&rows()), Some(2));
}

#[test]
fn undo_the_app_and_blur_never_open_it() {
    let mut menu = menu();
    menu.on(text("@a", false), &rows());
    assert!(menu.active().is_none());
    menu.on(text("@al", true), &rows());
    menu.on(Input::Blur, &rows());
    assert!(menu.active().is_none());
}

#[test]
fn a_caret_that_leaves_or_a_selection_closes_it() {
    for caret in [Some(0), None] {
        let mut menu = typed("@al");
        let moved = Input::Text {
            text: "@al".to_owned(),
            caret,
            by_user: true,
        };
        menu.on(moved, &rows());
        assert!(menu.active().is_none(), "{caret:?}");
    }
}

#[test]
fn a_removed_row_gives_up_its_highlight() {
    let mut menu = typed("@");
    menu.on(Input::Nav(Nav::Next), &rows());
    let left = [rows()[1], rows()[4]];
    let events = menu.on(Input::RowsChanged, &left);
    assert!(events.contains(&Event::Show(Reveal::Start)));
    assert_eq!(menu.highlight(&left), Some(1));
}

#[test]
fn rows_from_a_server_keep_their_order() {
    let mut menu = TriggerMenu::new([Rule::new("@")]).matching(Matching::External);
    menu.on(text("@zz", true), &rows());
    assert_eq!(menu.shown(&rows()).rows().len(), rows().len());
    assert_eq!(menu.highlight(&rows()), Some(1));
}
