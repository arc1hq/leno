//! Keep focus on the list or on its search field. Give each control a unique
//! id and each option a stable, distinct Display value within that control.
//! Feed input and modifiers to Listbox::select, or just input to Listbox::on.

use std::fmt::Display;

use leno::behavior::roving::{self, Arrow};
use leno::{Ms, Reason};
use rune::{AutoComplete, El, HasPopup, InputPress, Key, KeyEvent, Mods, TextEdit, Tx};

pub use leno::behavior::choice::{Choice, Mode};
pub use leno::behavior::filter::{Item, Row};
pub use leno::behavior::listbox::{
    Activation, Effect, Filter, Filtered, Focus, Input, Listbox, Policy, Reveal,
};
pub use leno::behavior::roving::{Modifiers, Nav};

mod model;
pub use model::Model;

/// Whether to leave a press to the editor, because it is a tap in a field that has
/// focus. Only the editor brings back a keyboard that was put away. It reports a
/// new selection then, so the whole text is selected first for one to be new. Empty
/// text has none to report.
pub(crate) fn taps_again(edit: &mut TextEdit, press: &InputPress) -> bool {
    let once = press.clicks() == 1 || edit.text.is_empty();
    let taps = press.touch() && edit.focused && once;
    if taps {
        edit.set_selection(0, edit.text.len());
    }
    taps
}

/// Say whether an item is selected. Rune tells the desktop by one setter and
/// the page in a browser by the other.
pub(crate) fn selected(item: El, on: bool) -> El {
    item.focus_selected(on).a11y_selected(on)
}

/// In a browser, Rune exposes whether a cell, a row or a list item is selected only
/// while it has focus. Words have to say it there.
pub(crate) const SAY_SELECTED: bool = cfg!(target_arch = "wasm32");

/// The name of an item that [`SAY_SELECTED`] is about.
pub(crate) fn marked(mut name: String, on: bool, word: &str) -> String {
    if on && SAY_SELECTED {
        name.push_str(", ");
        name.push_str(word);
    }
    name
}

#[cfg(test)]
pub(crate) mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    Input(Input<K>, Modifiers),
    Edit(String),
    SelectAll,
    Focus(bool),
}

pub fn option_key(id: &str, key: impl Display) -> String {
    format!("{id}-option-{key}")
}

pub fn reveal<K: Display>(id: &str, target: &Reveal<K>, tx: &mut Tx) {
    match target {
        Reveal::Start => tx.scroll_to_y(format!("{id}-list"), 0.0),
        Reveal::Head(key) | Reveal::Row(key) => tx.scroll_into_view(option_key(id, key)),
    }
}

/// The key for an element that wraps the first option of a group and its heading.
pub fn head_key(id: &str, key: impl Display) -> String {
    format!("{id}-head-{key}")
}

/// An empty element to draw first in a list that [`reveal_headed`] scrolls.
pub fn start(id: &str) -> El {
    rune::el().key(format!("{id}-start")).a11y_hidden()
}

/// Like [`reveal`], and show the heading above the first option of a group.
/// Wrap both in one element with [`head_key`], and draw [`start`] above them
/// all. Only the list scrolls, and the last of several requests wins.
pub fn reveal_headed<K: Display>(id: &str, target: &Reveal<K>, tx: &mut Tx) {
    let list = format!("{id}-list");
    let target = match target {
        Reveal::Start => format!("{id}-start"),
        Reveal::Head(key) => head_key(id, key),
        Reveal::Row(key) => option_key(id, key),
    };
    tx.scroll_into_view_in(list, target);
}

pub(crate) fn active<K: Display>(element: El, id: &str, key: Option<&K>) -> El {
    if let Some(key) = key {
        element.active_descendant(option_key(id, key))
    } else {
        element
    }
}

/// A list controlled by a separate field or trigger. Mount it only while visible.
pub fn list(element: El, id: &str, mode: Mode) -> El {
    crate::overlay::listed(element)
        .key(format!("{id}-list"))
        .role("listbox")
        .multiselectable(mode == Mode::Multiple)
        .on_background_press(rune::TxHandler::any(Tx::live_only))
        .preserve_focus_on_press(true)
}

/// Bind an element around a [`list`]. Presses on its edge and its bars count as
/// on the list and leave focus where it is.
pub fn frame(element: El) -> El {
    crate::overlay::listed(element)
        .on_background_press(rune::TxHandler::any(Tx::live_only))
        .preserve_focus_on_press(true)
}

/// Anchor the list beneath its controlling field or trigger. For other
/// placements pass an already anchored element to list.
pub fn popup(element: El, id: &str, mode: Mode, gap: f32) -> El {
    let panel = element.anchored_fit(id, rune::Side::Bottom, rune::Align::Start, gap);
    crate::overlay::surface(id, list(panel, id, mode))
}

/// A standalone list. For a searchable list use search and list instead.
pub fn surface<S: 'static, K: Display + 'static>(
    element: El,
    id: &str,
    mode: Mode,
    highlight: Option<&K>,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    let focus = send.clone();
    active(list(element, id, mode), id, highlight)
        .preserve_focus_on_press(false)
        .focusable(true)
        .chain_on_focus_change(move |s, inside, tx| focus(s, Event::Focus(inside), tx))
        .chain_on_key(move |s, ev, tx| {
            let held = modifiers(ev.mods);
            if mode == Mode::Multiple && ev.is_command('a') && !held.alt {
                if !tx.key_repeat() {
                    send(s, Event::SelectAll, tx);
                }
                return true;
            }
            let Some(input) = key(ev, Ms::secs(tx.clock())) else {
                return false;
            };
            if !tx.key_repeat() || !matches!(input, Input::Activate | Input::Space { .. }) {
                send(s, Event::Input(input, held), tx);
            }
            true
        })
}

/// Bind a single-line rune::text_input to a host draft. Filter the rows on
/// Edit, then pass the filtered collection to Listbox for navigation.
pub fn search<S: 'static, K: Display + 'static>(
    element: El,
    id: &str,
    highlight: Option<&K>,
    edit: impl Fn(&mut S) -> &mut TextEdit + Clone + 'static,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    let change = send.clone();
    let focus = send.clone();
    let model = edit.clone();
    active(element, id, highlight)
        .key(id)
        .single_line()
        .role("combobox")
        .has_popup(HasPopup::Listbox)
        .auto_complete(AutoComplete::List)
        .controls(format!("{id}-list"))
        .expanded(true)
        .on_edit(edit.clone())
        .chain_on_input_change_handler(rune::TxHandler::new(move |s: &mut S, tx| {
            let draft = model(s);
            if !draft.is_composing() {
                let text = draft.text.clone();
                change(s, Event::Edit(text), tx);
            }
        }))
        .chain_on_focus_change(move |s, inside, tx| focus(s, Event::Focus(inside), tx))
        .chain_on_input_key(move |s, ev, tx| {
            if edit(s).is_composing() {
                return false;
            }
            let Some(input) = field_key(ev) else {
                return false;
            };
            if !tx.key_repeat() || matches!(input, Input::Nav(_)) {
                send(s, Event::Input(input, modifiers(ev.mods)), tx);
            }
            true
        })
}

pub fn item<S: 'static, K: Display + Clone + 'static>(
    element: El,
    id: &str,
    row: &Item<'_, K>,
    chosen: bool,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    option(element, id, row, chosen, move |s, input, tx| {
        send(s, Event::Input(input, modifiers(tx.mods())), tx);
    })
}

pub(crate) fn option<S: 'static, K: Display + Clone + 'static>(
    element: El,
    id: &str,
    row: &Item<'_, K>,
    chosen: bool,
    send: impl Fn(&mut S, Input<K>, &mut Tx) + Clone + 'static,
) -> El {
    let element = element
        .key(option_key(id, &row.key))
        .role("option")
        .label(row.label)
        .checked(chosen)
        .focusable(false);
    if !row.enabled {
        return element.disabled(true);
    }
    let hover = send.clone();
    let key = row.key.clone();
    let press = key.clone();
    element
        .on_hover_change(move |s, inside, tx| {
            hover(
                s,
                if inside {
                    Input::Point(key.clone())
                } else {
                    Input::Leave
                },
                tx,
            );
        })
        .on_press(move |s: &mut S, tx: &mut Tx| send(s, Input::Press(press.clone()), tx))
}

/// An option of a standalone list that lights only when the pointer moves over
/// it, not when the list scrolls under a resting pointer. Pair it with [`leaves`].
pub fn row<S: 'static, K: Display + Clone + 'static>(
    element: El,
    id: &str,
    row: &Item<'_, K>,
    state: Look,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    let press = send.clone();
    moving(
        element,
        id,
        row,
        state,
        move |s, key, _, tx| {
            send(s, Event::Input(Input::Point(key), Modifiers::default()), tx);
        },
        move |s, key, tx| press(s, Event::Input(Input::Press(key), modifiers(tx.mods())), tx),
    )
}

/// `point` hears of a pointer that moves over an unlit row, with its place in
/// the window.
pub(crate) fn moving<S: 'static, K: Display + Clone + 'static>(
    element: El,
    id: &str,
    row: &Item<'_, K>,
    state: Look,
    point: impl Fn(&mut S, K, [f32; 2], &mut Tx) + 'static,
    press: impl Fn(&mut S, K, &mut Tx) + 'static,
) -> El {
    let element = element
        .key(option_key(id, &row.key))
        .role("option")
        .label(row.label)
        .checked(state.chosen)
        .focusable(false);
    if !row.enabled {
        return element.disabled(true);
    }
    let (pointed, pressed) = (row.key.clone(), row.key.clone());
    element
        .on_pointer_move_local(move |s: &mut S, at, tx| {
            if state.lit {
                tx.live_only();
            } else {
                point(s, pointed.clone(), [at.window_x, at.window_y], tx);
            }
        })
        .on_press(move |s: &mut S, tx: &mut Tx| press(s, pressed.clone(), tx))
}

/// How an option is drawn now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub lit: bool,
    pub chosen: bool,
}

/// Send [`Input::Leave`] when the pointer moves off the list.
pub fn leaves<S: 'static, K: 'static>(
    element: El,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + 'static,
) -> El {
    element.on_hover_change(move |s: &mut S, inside, tx| {
        if inside {
            tx.live_only();
        } else {
            send(s, Event::Input(Input::Leave, Modifiers::default()), tx);
        }
    })
}

pub(crate) fn dismiss_reason(tx: &Tx) -> Reason {
    if tx.focus_visible() {
        Reason::FocusOut
    } else {
        Reason::OutsidePress
    }
}

pub(crate) fn modifiers(mods: Mods) -> Modifiers {
    Modifiers {
        shift: mods.shift,
        command: mods.cmd || mods.ctrl || mods.logo,
        alt: mods.alt,
    }
}

pub(crate) fn plain(ev: &KeyEvent) -> bool {
    let mods = modifiers(ev.mods);
    !mods.command && !mods.alt
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
pub(crate) fn navigation(ev: &KeyEvent, focus: Focus) -> Option<Nav> {
    let key = match ev.key {
        Key::Up => roving::Key::Arrow(Arrow::Up),
        Key::Down => roving::Key::Arrow(Arrow::Down),
        Key::Home => roving::Key::Home,
        Key::End => roving::Key::End,
        Key::PageUp => roving::Key::PageUp,
        Key::PageDown => roving::Key::PageDown,
        _ => return None,
    };
    focus.navigation(roving::KeyEvent {
        modifiers: modifiers(ev.mods),
        ..roving::KeyEvent::new(key)
    })
}

/// Navigation from a text field, where Ctrl-N and Ctrl-P move as well.
pub(crate) fn text_navigation(ev: &KeyEvent) -> Option<Nav> {
    let mods = ev.mods;
    if mods.ctrl && !(mods.alt || mods.shift || mods.logo) {
        // Away from macOS, Ctrl with a letter arrives as a command.
        let is = |letter: char| {
            ev.is_command(letter)
                || matches!(&ev.key, Key::Text(text) if text.eq_ignore_ascii_case(letter.encode_utf8(&mut [0; 4])))
        };
        if is('n') {
            return Some(Nav::Next);
        }
        if is('p') {
            return Some(Nav::Previous);
        }
    }
    navigation(ev, Focus::Virtual)
}

pub(crate) fn field_key<K>(ev: &KeyEvent) -> Option<Input<K>> {
    if ev.key == Key::Enter && plain(ev) {
        return Some(Input::Activate);
    }
    navigation(ev, Focus::Virtual).map(Input::Nav)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
pub(crate) fn key<K>(ev: &KeyEvent, now: Ms) -> Option<Input<K>> {
    if let Some(nav) = navigation(ev, Focus::Real) {
        return Some(Input::Nav(nav));
    }
    if !plain(ev) {
        return None;
    }
    match &ev.key {
        Key::Enter => Some(Input::Activate),
        Key::Text(text) if text == " " => Some(Input::Space { now }),
        Key::Text(text) => {
            let mut chars = text.chars();
            let c = chars.next()?;
            (!c.is_control() && chars.next().is_none()).then_some(Input::Type { c, now })
        }
        _ => None,
    }
}
