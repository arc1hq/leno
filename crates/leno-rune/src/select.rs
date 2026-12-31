//! The trigger keeps focus. Mount the anchored surface while Select::is_open,
//! and pass the inputs to Select::on with Ms::secs(tx.clock()).

use crate::listbox::{self, Input as ListInput};
use leno::{Ms, Reason};
use rune::{El, HasPopup, Key as RuneKey, KeyEvent, Tx};

pub use leno::behavior::choice::Mode;
pub use leno::pattern::select::{Act, Input, Item, Key, List, Opened, Select};

#[cfg(test)]
mod tests;

/// Synchronize an open list before rendering a new option order. Use unique
/// application keys, including for rows with identical labels. Cancel a
/// pointer press over a replaced option and reveal a moved highlight.
/// Rune has no hover target during touch, so changing the key order while
/// the field owns focus cancels the pending touch. A list without enabled
/// options closes until explicitly opened again.
pub fn reconcile<K: PartialEq>(
    model: &mut Select,
    id: &str,
    old_keys: &[K],
    new_keys: &[K],
    list: List<'_>,
    tx: &mut Tx,
) -> Option<usize> {
    if !model.is_open() {
        return None;
    }
    if !list.items.iter().any(|item| item.enabled) {
        model.close(Reason::Disabled);
        return None;
    }
    if old_keys != new_keys {
        let replaced = tx.is_hovered(&format!("{id}-list"))
            && old_keys.iter().enumerate().any(|(at, key)| {
                new_keys.get(at) != Some(key) && tx.is_hovered(&listbox::option_key(id, at))
            });
        if replaced || (tx.hovered().is_none() && tx.focus_within(id)) {
            tx.cancel_pointer();
        }
    }
    let before = model.highlight();
    let at = model.reconcile(old_keys, new_keys, list)?;
    if Some(at) != before {
        listbox::reveal(id, &listbox::Reveal::Row(at), tx);
    }
    Some(at)
}

pub fn trigger<S: 'static>(
    element: El,
    id: &str,
    select: &Select,
    send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
) -> El {
    let expanded = select.is_open();
    let press = send.clone();
    let blur = send.clone();
    let target = id.to_owned();
    listbox::active(element, id, select.active().as_ref())
        .key(id)
        .role("combobox")
        .focusable(true)
        .has_popup(HasPopup::Listbox)
        .expanded(expanded)
        .controls(format!("{id}-list"))
        .on_press(move |s: &mut S, tx: &mut Tx| {
            tx.focus(&target, false);
            press(s, Input::Press, tx);
        })
        .chain_on_focus_change(move |s, focused, tx| {
            if !focused && expanded {
                let reason = listbox::dismiss_reason(tx);
                blur(s, Input::Dismiss(reason), tx);
            }
        })
        .chain_on_key(move |s, ev, tx| {
            let Some(input) = key(ev, expanded, Ms::secs(tx.clock())) else {
                return false;
            };
            if !tx.key_repeat()
                || !matches!(ev.key, RuneKey::Enter | RuneKey::Escape)
                    && !matches!(&ev.key, RuneKey::Text(t) if t == " ")
            {
                send(s, input, tx);
            }
            true
        })
}

fn key(ev: &KeyEvent, open: bool, now: Ms) -> Option<Input> {
    if open && ev.key == RuneKey::Escape && listbox::plain(ev) {
        return Some(Input::Dismiss(Reason::EscapeKey));
    }
    Input::from_key(listbox::key(ev, now)?, open)
}

pub use crate::listbox::{list as surface, popup};

pub fn item<S: 'static>(
    element: El,
    id: &str,
    at: usize,
    row: Item<'_>,
    send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
) -> El {
    let entry = listbox::Item::new(at, row.label).enabled(row.enabled);
    listbox::option(element, id, &entry, row.chosen, move |s, input, tx| {
        send(s, Input::List(input), tx);
        if matches!(input, ListInput::Point(_)) {
            send(s, Input::Rest(at), tx);
        }
    })
}
