use super::{Act, Input, Item, Key, List, Opened, Select};
use crate::Ms;
use crate::behavior::choice::Mode;
use crate::behavior::listbox::Input as ListInput;
use crate::behavior::popup::Reason;

const LABELS: [&str; 4] = ["Apple", "Banana", "Blueberry", "Cherry"];

fn items(chosen: &[usize]) -> Vec<Item<'static>> {
    LABELS
        .iter()
        .enumerate()
        .map(|(at, label)| Item {
            label,
            enabled: at != 2,
            chosen: chosen.contains(&at),
        })
        .collect()
}

fn list<'a>(items: &'a [Item<'a>], mode: Mode, read_only: bool) -> List<'a> {
    List {
        items,
        mode,
        read_only,
    }
}

#[test]
fn a_letter_on_the_closed_trigger_changes_the_value_without_opening() {
    let shown = items(&[0]);
    let mut select = Select::default();
    let act = select.on(
        Input::Key(Key::Type('c')),
        list(&shown, Mode::Single, false),
        Ms(0),
    );
    assert_eq!(
        act,
        Act::Choose {
            at: 3,
            close: false
        }
    );
    assert!(!select.is_open());
    let read_only = select.on(
        Input::Key(Key::Type('b')),
        list(&shown, Mode::Single, true),
        Ms(1000),
    );
    assert_eq!(read_only, Act::Pass);
}

#[test]
fn it_opens_on_the_chosen_row_and_arrows_skip_disabled_without_looping() {
    let shown = items(&[1]);
    let rows = list(&shown, Mode::Single, false);
    let mut select = Select::default();
    assert_eq!(select.on(Input::Key(Key::Up), rows, Ms(0)), Act::Open);
    assert_eq!(select.highlight(), Some(1));
    select.on(Input::Key(Key::Down), rows, Ms(100));
    assert_eq!(select.highlight(), Some(3));
    select.on(Input::Key(Key::Down), rows, Ms(200));
    assert_eq!(select.highlight(), Some(3));
    let none = items(&[]);
    let mut fresh = Select::default();
    fresh.on(Input::Key(Key::Up), list(&none, Mode::Single, false), Ms(0));
    assert_eq!(fresh.highlight(), Some(3));
}

#[test]
fn single_closes_on_a_choice_multiple_stays_and_read_only_commits_nothing() {
    let shown = items(&[0]);
    let mut single = Select::opened(list(&shown, Mode::Single, false), Opened::First);
    let act = single.on(
        Input::List(ListInput::Press(1)),
        list(&shown, Mode::Single, false),
        Ms(0),
    );
    assert_eq!(act, Act::Choose { at: 1, close: true });
    assert!(!single.is_open());
    let mut multiple = Select::opened(list(&shown, Mode::Multiple, false), Opened::First);
    let act = multiple.on(
        Input::List(ListInput::Activate),
        list(&shown, Mode::Multiple, false),
        Ms(0),
    );
    assert_eq!(
        act,
        Act::Choose {
            at: 0,
            close: false
        }
    );
    assert!(multiple.is_open());
    let mut read_only = Select::opened(list(&shown, Mode::Single, true), Opened::First);
    let act = read_only.on(
        Input::List(ListInput::Press(1)),
        list(&shown, Mode::Single, true),
        Ms(0),
    );
    assert_eq!(act, Act::Stay);
    assert!(read_only.is_open());
    assert_eq!(
        read_only.on(
            Input::Dismiss(Reason::EscapeKey),
            list(&shown, Mode::Single, true),
            Ms(0)
        ),
        Act::Close(Reason::EscapeKey)
    );
}

#[test]
fn opening_uses_the_first_enabled_chosen_row() {
    let shown = items(&[2, 3]);
    let select = Select::opened(list(&shown, Mode::Multiple, false), Opened::First);
    assert_eq!(select.highlight(), Some(3));
}

#[test]
fn keyboard_activation_cannot_use_a_disabled_or_removed_highlight_again() {
    let original = items(&[1]);
    let original_list = list(&original, Mode::Single, false);
    let mut disabled = original.clone();
    disabled[1].enabled = false;
    for next in [&disabled[..], &original[..1]] {
        let mut select = Select::opened(original_list, Opened::First);
        assert_eq!(
            select.on(
                Input::List(ListInput::Activate),
                list(next, Mode::Single, false),
                Ms::ZERO
            ),
            Act::Stay
        );
        assert_eq!(select.highlight(), None);
        assert_eq!(
            select.on(Input::List(ListInput::Activate), original_list, Ms::ZERO),
            Act::Stay
        );
        select.on(Input::Key(Key::Down), original_list, Ms::ZERO);
        assert_eq!(select.active(), Some(0));
    }
}

#[test]
fn moving_away_and_back_requires_a_new_pointer_rest() {
    let shown = items(&[]);
    let list = list(&shown, Mode::Single, false);
    let mut select = Select::opened(list, Opened::First);
    select.on(Input::List(ListInput::Point(1)), list, Ms::ZERO);
    select.on(Input::Rest(1), list, Ms(100));
    assert_eq!(select.active(), Some(1));
    select.on(Input::List(ListInput::Leave), list, Ms(110));
    select.on(Input::List(ListInput::Point(1)), list, Ms(120));
    assert_eq!(select.active(), None);
}

#[test]
fn a_reordered_option_is_chosen_by_its_original_key_even_with_duplicate_labels() {
    let mut shown = items(&[1]);
    shown[1].label = "Apple";
    let keys = [10, 20, 30, 40];
    let mut select = Select::opened(list(&shown, Mode::Single, false), Opened::First);
    shown.swap(0, 1);
    let next = list(&shown, Mode::Single, false);
    assert_eq!(select.reconcile(&keys, &[20, 10, 30, 40], next), Some(0));
    assert_eq!(select.highlight(), Some(0));
    assert_eq!(
        select.on(Input::List(ListInput::Activate), next, Ms::ZERO),
        Act::Choose { at: 0, close: true }
    );
}

#[test]
fn removing_disabling_or_duplicating_a_key_cannot_activate_a_replacement() {
    let shown = items(&[1]);
    let rows = list(&shown, Mode::Single, false);
    let keys = [10, 20, 30, 40];
    for (old, new) in [
        (&keys[..], &[10, 50, 30, 40][..]),
        (&keys, &[10, 30, 20, 40]),
        (&keys, &[20, 20, 30, 40]),
        (&[20, 20, 30, 40], &keys),
        (&keys, &[10, 20]),
        (&[], &keys),
    ] {
        let mut select = Select::opened(rows, Opened::First);
        assert_eq!(select.reconcile(old, new, rows), None);
        assert_eq!(select.active(), None);
        assert_eq!(
            select.on(Input::List(ListInput::Activate), rows, Ms::ZERO),
            Act::Stay
        );
        select.on(Input::Key(Key::Down), rows, Ms::ZERO);
        assert_eq!(select.active(), Some(0));
    }
}

#[test]
fn trigger_keys_open_then_choose_and_leave_closed_page_navigation_to_the_host() {
    use crate::behavior::roving::Nav;
    let shown = items(&[1]);
    let list = list(&shown, Mode::Single, false);
    let mut select = Select::default();
    let page = ListInput::Nav(Nav::PageDown);
    assert_eq!(Input::from_key(page, select.is_open()), None);
    let mut send = |input| {
        select.on(
            Input::from_key(input, select.is_open()).unwrap(),
            list,
            Ms(0),
        )
    };
    assert_eq!(send(ListInput::Activate), Act::Open);
    assert!(matches!(send(page), Act::Show(_)));
    assert_eq!(
        send(ListInput::Activate),
        Act::Choose { at: 3, close: true }
    );
    assert!(!select.is_open());
}
