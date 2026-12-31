//! A button that shows and hides a panel. Mount the panel only while it is open.

pub use leno::behavior::disclosure::{Disclosure, Disclosures, Effect, Input};
use rune::{El, Tx};

use super::button::{self, Status};

pub fn panel_key(trigger: &str) -> String {
    format!("{trigger}-panel")
}

/// Bind the trigger. The handler receives the proposed state.
pub fn trigger<S: 'static>(
    element: El,
    key: &str,
    open: bool,
    status: Status,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    let mut element = element.key(key).expanded(open);
    if open {
        element = element.controls(panel_key(key));
    }
    button::bind(element, status, move |s, tx| send(s, !open, tx))
}

/// Name the panel after its trigger.
pub fn panel(element: El, trigger: &str) -> El {
    element
        .key(panel_key(trigger))
        .role("group")
        .labelled_by(trigger)
}
