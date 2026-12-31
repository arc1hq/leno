use rune::{El, Tx};

use super::button::{self, Status};

/// Bind a button that stays pressed. The handler receives the proposed state.
pub fn toggle<S: 'static>(
    element: El,
    pressed: bool,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    bind(element, pressed, Status::Enabled, send)
}

pub fn bind<S: 'static>(
    element: El,
    pressed: bool,
    status: Status,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    button::bind(element.checked(pressed), status, move |s, tx| {
        send(s, !pressed, tx);
    })
}

/// Share one Tab stop between toggles. Arrow keys, Home and End move focus without pressing.
pub fn group(element: El) -> El {
    element.role("group").focus_group().no_focus_follows()
}
