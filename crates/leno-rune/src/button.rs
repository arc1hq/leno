use rune::{El, Tx, TxHandler};

pub use leno::Status;

pub fn button<S: 'static>(element: El, send: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    bind(element, Status::Enabled, send)
}

pub fn bind<S: 'static>(
    element: El,
    status: Status,
    send: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    press(element.role("button").press_on_return(), status, send)
}

pub(crate) fn press<S: 'static>(
    element: El,
    status: Status,
    send: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let element = element.focusable(true);
    let blocked = || TxHandler::any(|_| {});
    match status {
        Status::Disabled => element.on_press(blocked()).disabled(true),
        Status::Unavailable => element
            .on_press(blocked())
            .aria_disabled(true)
            .press_on_return(),
        Status::Busy => element
            .on_press(blocked())
            .aria_disabled(true)
            .busy(true)
            .press_on_return(),
        Status::ReadOnly => element.on_press(blocked()).read_only(true),
        Status::Enabled => element.on_press(send),
    }
}

#[cfg(test)]
mod tests;
