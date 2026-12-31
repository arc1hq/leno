use crate::listbox::{self, Input as List};
use leno::{Ms, Reason};
use rune::{El, HasPopup, Key, KeyEvent, Tx};

pub use leno::pattern::menu::{Act, Input, Kind, Menu, Opened, Row};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Open(Opened),
    Input(Input),
    Dismiss(Reason),
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "pass unrelated Rune keys through"
)]
pub fn trigger<S: 'static>(
    element: El,
    expanded: bool,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let press = send.clone();
    element
        .role("button")
        .focusable(true)
        .has_popup(HasPopup::Menu)
        .expanded(expanded)
        .on_press(move |s: &mut S, tx: &mut Tx| press(s, Event::Open(Opened::Pointer), tx))
        .chain_on_key(move |s: &mut S, event: &KeyEvent, tx: &mut Tx| {
            if !listbox::plain(event) {
                return false;
            }
            let how = match &event.key {
                Key::Down | Key::Enter => Opened::First,
                Key::Up => Opened::Last,
                Key::Text(text) if text == " " => Opened::First,
                _ => return false,
            };
            dispatch_key(s, Event::Open(how), tx, &send);
            true
        })
}

pub fn surface<S: 'static>(
    element: El,
    depth: usize,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let dismiss = send.clone();
    element
        .role("menu")
        .focusable(true)
        .modal_tx(true, move |s: &mut S, tx| {
            dismiss(s, Event::Dismiss(Reason::OutsidePress), tx);
        })
        .chain_on_key(move |s: &mut S, event: &KeyEvent, tx: &mut Tx| {
            let Some(action) = key(
                event,
                depth,
                Ms::secs(tx.clock()),
                tx.key_direction() == rune::Direction::Rtl,
            ) else {
                return false;
            };
            dispatch_key(s, action, tx, &send);
            true
        })
}

pub(crate) fn dispatch_key<S>(
    s: &mut S,
    action: Event,
    tx: &mut Tx,
    send: &impl Fn(&mut S, Event, &mut Tx),
) {
    if tx.key_repeat()
        && matches!(
            action,
            Event::Open(_)
                | Event::Dismiss(Reason::EscapeKey)
                | Event::Input(Input::List(_, List::Activate | List::Space { .. }))
        )
    {
        return;
    }
    send(s, action, tx);
}

pub fn item<S: 'static>(
    element: El,
    depth: usize,
    at: usize,
    row: &Row,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let item = action(element, depth, at, row, send.clone());
    if !row.enabled {
        return item;
    }
    item.on_hover_change(move |s: &mut S, inside, tx| {
        let event = if inside { List::Point(at) } else { List::Leave };
        send(s, Event::Input(Input::List(depth, event)), tx);
    })
}

pub(crate) fn action<S: 'static>(
    element: El,
    depth: usize,
    at: usize,
    row: &Row,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let item = match row.kind {
        Kind::Separator => return element.role("separator"),
        Kind::Label => return element.role("heading").label(row.label.clone()),
        Kind::Checkbox => element.role("menuitemcheckbox").checked(row.checked),
        Kind::Radio => element.role("menuitemradio").checked(row.checked),
        Kind::Submenu(_) | Kind::Content { .. } => {
            element.role("menuitem").has_popup(HasPopup::Menu)
        }
        Kind::Item => element.role("menuitem"),
    }
    .label(row.label.clone());
    if !row.enabled {
        return item.disabled(true);
    }
    item.on_press(move |s: &mut S, tx: &mut Tx| {
        send(s, Event::Input(Input::List(depth, List::Press(at))), tx);
    })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "delegate list navigation, activation and typeahead to the listbox"
)]
pub(crate) fn key(event: &KeyEvent, depth: usize, now: Ms, rtl: bool) -> Option<Event> {
    if !listbox::plain(event) {
        return None;
    }
    Some(match event.key {
        Key::Escape => Event::Dismiss(Reason::EscapeKey),
        Key::Tab => Event::Dismiss(Reason::FocusOut),
        Key::Left | Key::Right => {
            let open = (event.key == Key::Right) != rtl;
            Event::Input(if open { Input::Open } else { Input::Back })
        }
        _ => Event::Input(Input::List(depth, listbox::key(event, now)?)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listbox::tests::{key, runtime};
    use rune::{Direction, col};

    #[test]
    fn surface_respects_rtl_and_host_shortcuts() {
        let mut rt = runtime(Vec::<Event>::new(), |_, _| {
            let panel = col()
                .key("options")
                .label("Options")
                .size(140., 60.)
                .dir(Direction::Rtl)
                .on_key(|_: &mut Vec<Event>, event, _| event.key == Key::Home);
            surface(panel, 1, |s: &mut Vec<Event>, event, _| s.push(event))
        });
        rt.update(|_, tx| tx.focus("options", true));
        rt.frame(0.);
        key(&mut rt, Key::Left);
        key(&mut rt, Key::Right);
        key(&mut rt, Key::Home);
        key(&mut rt, Key::Down);
        assert_eq!(
            rt.state,
            [
                Event::Input(Input::Open),
                Event::Input(Input::Back),
                Event::Input(Input::List(1, List::Nav(crate::listbox::Nav::Next))),
            ]
        );
    }
}
