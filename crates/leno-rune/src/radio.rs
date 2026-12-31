use rune::{El, Tx};

use super::button::{self, Status};

pub fn group(element: El) -> El {
    element.role("radiogroup").focus_group().focus_follows()
}

pub fn in_toolbar(element: El) -> El {
    element.role("radiogroup")
}

pub fn item<S: 'static>(
    element: El,
    selected: bool,
    send: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    bind(element, selected, Status::Enabled, send)
}

pub fn bind<S: 'static>(
    element: El,
    selected: bool,
    status: Status,
    send: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let radio = element
        .role("radio")
        .checked(selected)
        .focus_selected(selected)
        .press_on_return();
    let radio = if status == Status::Enabled {
        radio
    } else {
        radio.no_focus_follows()
    };
    button::press(radio, status, move |s, tx| {
        if !selected {
            send(s, tx);
        }
    })
}
