use rune::{El, Tx};

use super::{button::Status, checkbox};

pub fn switch<S: 'static>(
    element: El,
    on: bool,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    bind(element, on, Status::Enabled, send)
}

pub fn bind<S: 'static>(
    element: El,
    on: bool,
    status: Status,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    checkbox::check(element.role("switch"), on.into(), status, send)
}
