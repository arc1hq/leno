use super::{Command, Event, Input};
use crate::behavior::filter::{Item, Matching, Row};
use crate::behavior::listbox::Reveal;
use crate::behavior::roving::Nav;

type Rows = [Row<'static, u8>; 7];

const NOTHING: [Event<u8>; 0] = [];

fn rows() -> Rows {
    [
        Row::Label(0),
        Row::Item(Item::new(1, "New file").group(0)),
        Row::Item(Item::new(2, "Open recent").group(0).enabled(false)),
        Row::Separator,
        Row::Label(1),
        Row::Item(Item::new(3, "Rename file").group(1)),
        Row::Item(Item::new(4, "Settings").group(1).search("preferences")),
    ]
}

fn typed(text: &str) -> Command<u8> {
    let mut command = Command::new();
    command.on(Input::Edit(text.into()), &rows());
    command
}

#[test]
fn return_runs_the_first_command_without_moving() {
    let mut command = Command::new();
    assert_eq!(command.on(Input::Return, &rows()), [Event::Run(1)]);
}

#[test]
fn typing_highlights_the_best_match_and_scrolls_up() {
    let mut command = Command::new();
    command.on(Input::Nav(Nav::Last), &rows());
    assert_eq!(command.highlight(&rows()), Some(4));
    let events = command.on(Input::Edit("ren".into()), &rows());
    assert_eq!(events, [Event::Show(Reveal::Start)]);
    assert_eq!(command.highlight(&rows()), Some(3));
}

#[test]
fn keywords_match_but_are_not_shown() {
    let command = typed("prefer");
    assert_eq!(command.highlight(&rows()), Some(4));
    let shown = command.shown(&rows());
    assert!(matches!(shown.rows(), [Row::Label(1), Row::Item(_)]));
}

#[test]
fn arrows_wrap_and_skip_disabled_commands() {
    let mut command = Command::new();
    command.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(command.highlight(&rows()), Some(3));
    command.on(Input::Nav(Nav::Next), &rows());
    command.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(command.highlight(&rows()), Some(1));
}

#[test]
fn a_disabled_command_never_runs() {
    let mut command = typed("open recent");
    assert_eq!(command.highlight(&rows()), None);
    assert_eq!(command.on(Input::Return, &rows()), NOTHING);
    assert_eq!(command.on(Input::Press(2), &rows()), NOTHING);
}

#[test]
fn no_match_runs_nothing() {
    let mut command = typed("zzzz");
    assert_eq!(command.shown(&rows()).rows(), []);
    assert_eq!(command.on(Input::Return, &rows()), NOTHING);
    assert_eq!(command.on(Input::Nav(Nav::Next), &rows()), NOTHING);
}

#[test]
fn a_removed_command_gives_up_its_highlight() {
    let mut command = Command::new();
    command.on(Input::Point(4), &rows());
    let fewer = &rows()[..6];
    command.on(Input::RowsChanged, fewer);
    assert_eq!(command.highlight(fewer), Some(1));
}

#[test]
fn reset_empties_the_field() {
    let mut command = typed("set");
    let events = command.on(Input::Reset, &rows());
    assert_eq!(
        events,
        [Event::Show(Reveal::Start), Event::Text(String::new())]
    );
    assert_eq!(command.highlight(&rows()), Some(1));
    assert_eq!(command.on(Input::Escape, &rows()), [Event::Close]);
}

#[test]
fn a_trailing_space_keeps_the_place() {
    let mut command = typed("file");
    command.on(Input::Nav(Nav::Next), &rows());
    assert_eq!(command.highlight(&rows()), Some(3));
    assert_eq!(command.on(Input::Edit("file ".into()), &rows()), NOTHING);
    assert_eq!(command.text(), "file ");
    assert_eq!(command.highlight(&rows()), Some(3));
}

#[test]
fn server_rows_keep_their_order_and_the_first_stays_lit_as_they_arrive() {
    let mut command = Command::new().matching(Matching::External);
    command.on(Input::Edit("zzz".into()), &rows());
    assert_eq!(command.shown(&rows()).rows(), rows());
    let late = &rows()[4..];
    command.on(Input::RowsChanged, late);
    assert_eq!(command.highlight(late), Some(3));
    command.on(Input::Nav(Nav::Next), late);
    command.on(Input::RowsChanged, &rows());
    assert_eq!(
        command.highlight(&rows()),
        Some(4),
        "a moved highlight stays"
    );
    let events = command.on(Input::RowsChanged, &rows()[..2]);
    assert_eq!(events, [Event::Show(Reveal::Start)]);
}

#[test]
fn backspace_leaves_a_page_only_from_an_empty_field() {
    let mut command = typed("s");
    assert_eq!(command.on(Input::Back, &rows()), NOTHING);
    command.on(Input::Edit(String::new()), &rows());
    assert_eq!(command.on(Input::Back, &rows()), [Event::Back]);
}

#[test]
fn groups_step_as_a_whole() {
    let mut command = Command::new();
    let events = command.on(Input::Nav(Nav::NextGroup), &rows());
    assert_eq!(events, [Event::Show(Reveal::Head(3))]);
}
