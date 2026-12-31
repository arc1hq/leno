use rune::{El, Tx};

pub use leno::behavior::choice::Checked;
pub use leno::pattern::checkbox::Group;

use super::button::{self, Status};

pub fn checkbox<S: 'static>(
    element: El,
    checked: impl Into<Checked>,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    bind(element, checked, Status::Enabled, send)
}

pub fn bind<S: 'static>(
    element: El,
    checked: impl Into<Checked>,
    status: Status,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    check(element.role("checkbox"), checked.into(), status, send)
}

pub(crate) fn check<S: 'static>(
    element: El,
    checked: Checked,
    status: Status,
    send: impl Fn(&mut S, bool, &mut Tx) + 'static,
) -> El {
    let element = match checked {
        Checked::Mixed => element.checked_mixed(),
        Checked::On | Checked::Off => element.checked(checked.is_on()),
    };
    button::press(element, status, move |s, tx| send(s, checked.pressed(), tx))
}

pub fn group(element: El) -> El {
    element.role("group")
}

pub fn item<S: 'static, K: Clone + PartialEq + 'static>(
    element: El,
    group: &Group<K>,
    value: K,
    status: Status,
    send: impl Fn(&mut S, K, &mut Tx) + 'static,
) -> El {
    bind(
        element,
        group.is_checked(&value),
        status,
        move |s, _, tx| {
            send(s, value.clone(), tx);
        },
    )
}

pub fn parent<S: 'static, K: Clone + PartialEq>(
    element: El,
    group: &Group<K>,
    all: &[K],
    status: Status,
    send: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    bind(element, group.parent(all), status, move |s, _, tx| {
        send(s, tx);
    })
}
