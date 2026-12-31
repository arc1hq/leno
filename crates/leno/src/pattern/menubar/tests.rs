use super::{Effect, Input, Menubar};
use crate::pattern::menu::Opened;

const ENABLED: [bool; 4] = [true, true, false, true];

#[test]
fn arrows_move_focus_while_every_menu_is_closed() {
    let mut bar = Menubar::new();
    assert_eq!(bar.on(Input::Next, &ENABLED), [Effect::Focus(1)]);
    assert_eq!(bar.on(Input::Next, &ENABLED), [Effect::Focus(3)]);
    assert_eq!(bar.on(Input::Next, &ENABLED), [Effect::Focus(0)]);
    assert_eq!(bar.on(Input::Last, &ENABLED), [Effect::Focus(3)]);
    assert_eq!(bar.stop(&ENABLED), Some(3));
}

#[test]
fn hover_switches_only_from_an_open_menu() {
    let mut bar = Menubar::new();
    assert_eq!(bar.on(Input::Hover(1), &ENABLED), []);
    bar.on(Input::Press(0), &ENABLED);
    assert_eq!(bar.on(Input::Hover(0), &ENABLED), []);
    assert_eq!(bar.on(Input::Hover(2), &ENABLED), []);
    assert_eq!(
        bar.on(Input::Hover(1), &ENABLED),
        [Effect::Close(0), Effect::Open(1, Opened::Pointer)]
    );
}

#[test]
fn a_second_press_closes_and_keeps_focus() {
    let mut bar = Menubar::new();
    bar.on(Input::Press(1), &ENABLED);
    let effects = bar.on(Input::Press(1), &ENABLED);
    assert_eq!(effects, [Effect::Close(1), Effect::Focus(1)]);
    assert_eq!(bar.open(), None);
}

#[test]
fn after_a_menu_closes_itself_arrows_move_focus_again() {
    let mut bar = Menubar::new();
    bar.on(Input::Press(1), &ENABLED);
    bar.on(Input::Closed, &ENABLED);
    assert_eq!(bar.on(Input::Previous, &ENABLED), [Effect::Focus(0)]);
    assert_eq!(
        bar.on(Input::Open(Opened::Last), &ENABLED),
        [Effect::Open(0, Opened::Last)]
    );
}

#[test]
fn a_disabled_stop_moves_to_the_first_enabled_trigger() {
    let mut bar = Menubar::new();
    bar.on(Input::Focus(1), &ENABLED);
    assert_eq!(bar.stop(&[false, false, true]), Some(2));
    assert_eq!(bar.stop(&[false]), None);
    assert_eq!(bar.on(Input::Next, &[false]), []);
    assert_eq!(bar.on(Input::Open(Opened::First), &[]), []);
}

#[test]
fn a_lone_menu_stays_open() {
    let mut bar = Menubar::new();
    bar.on(Input::Press(0), &[true]);
    assert_eq!(bar.on(Input::Next, &[true]), []);
    assert_eq!(bar.open(), Some(0));
}
