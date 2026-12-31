//! Bind a keyed Rune `text_input` to the host's editor. Change notifications
//! observe the updated model, including paste, undo and committed IME text.

use rune::{El, TextEdit, Tx};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Change,
    Focus(bool),
    Submit,
}

pub fn control<S: 'static>(
    element: El,
    edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    bind(element.single_line().on_edit(edit), send)
}

pub fn textarea<S: 'static>(
    element: El,
    edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    bind(element.return_inserts_newline(true).on_edit(edit), send)
}

fn bind<S: 'static>(element: El, send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static) -> El {
    let change = send.clone();
    let focus = send.clone();
    element
        .chain_on_input_change_handler(rune::TxHandler::new(move |s: &mut S, tx| {
            change(s, Event::Change, tx);
        }))
        .chain_on_focus_change(move |s: &mut S, inside, tx| focus(s, Event::Focus(inside), tx))
        .chain_on_submit(move |s: &mut S, tx| send(s, Event::Submit, tx))
}

/// Mask the editor's text. Set `shown` to draw it while keeping it out of the
/// clipboard, the undo history and assistive technology.
pub fn password<S: 'static>(
    element: El,
    shown: bool,
    edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let secret = rune::edit_access(move |s: &mut S| {
        let model = edit(s);
        model.set_secure(true);
        model
    });
    control(element.secure().revealed(shown), secret, send)
}

/// A button that proposes the opposite of `shown`. A press leaves focus and
/// the caret in the editor.
pub fn reveal<S: 'static>(
    element: El,
    shown: bool,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    crate::button::button(
        element.preserve_focus_on_press(true),
        move |s: &mut S, tx| {
            if !tx.key_repeat() {
                send(s, !shown, tx);
            }
        },
    )
}

/// Render only for a filled, writable field. `target` is its Rune key.
pub fn clear<S: 'static>(
    element: El,
    target: impl Into<String>,
    edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let target = target.into();
    crate::button::button(
        element.preserve_focus_on_press(true),
        move |s: &mut S, tx| {
            tx.focus(target.clone(), false);
            let model = edit(s);
            if !model.text.is_empty() {
                model.clear();
                send(s, Event::Change, tx);
            }
        },
    )
}

#[cfg(test)]
pub(super) mod support;
#[cfg(test)]
mod tests;
