//! Bind a host-supplied GPUI element to an action or a controlled boolean value.
//! Supply an ID and an accessible name on the element. GPUI delivers pointer,
//! keyboard and accessibility activation through the same click listener.

use gpui::{
    App, ClickEvent, Div, KeyboardButton, Keystroke, Role, Stateful, Toggled, Window, prelude::*,
};
pub use leno::behavior::choice::{Checked, Choice, Input, Mode};
pub use leno::pattern::checkbox::Group as CheckboxGroup;

pub use leno::Status;

/// Attach a single action. GPUI cancels activation if focus changes mid-press.
pub fn button(
    element: Stateful<Div>,
    status: Status,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    press(element.role(Role::Button), status, true, on_click)
}

fn consume_activation(key: &Keystroke, returns: bool, window: &mut Window, cx: &mut App) {
    if !key.modifiers.modified() && (key.key == "space" || (returns && key.key == "enter")) {
        window.prevent_default();
        cx.stop_propagation();
    }
}

pub(crate) fn activation_keys(element: Stateful<Div>, returns: bool) -> Stateful<Div> {
    element
        .on_key_down(move |event, window, cx| {
            consume_activation(&event.keystroke, returns, window, cx);
        })
        .on_key_up(move |event, window, cx| {
            consume_activation(&event.keystroke, returns, window, cx);
        })
}

fn press(
    element: Stateful<Div>,
    status: Status,
    returns: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let element = match status {
        Status::Disabled => return element.tab_stop(false).aria_description("Disabled"),
        Status::Unavailable => element.aria_description("Unavailable"),
        Status::Busy => element.aria_description("Busy"),
        Status::ReadOnly => element.aria_description("Read only"),
        Status::Enabled => element.on_click(move |click, window, cx| {
            if !returns
                && matches!(click, ClickEvent::Keyboard(key) if key.button == KeyboardButton::Enter)
            {
                return;
            }
            on_click(click, window, cx);
        }),
    };
    let claim_return = returns || matches!(status, Status::Unavailable | Status::Busy);
    activation_keys(element.focusable().tab_stop(true), claim_return)
}

/// A tri-state checkbox. Space toggles the value. Enter remains available to
/// the window's default action. A mixed checkbox requests `true`.
pub fn checkbox(
    element: Stateful<Div>,
    checked: impl Into<Checked>,
    status: Status,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let checked = checked.into();
    let toggled = match checked {
        Checked::Off => Toggled::False,
        Checked::On => Toggled::True,
        Checked::Mixed => Toggled::Mixed,
    };
    press(
        element.role(Role::CheckBox).aria_toggled(toggled),
        status,
        false,
        move |_, window, cx| on_change(&checked.pressed(), window, cx),
    )
}

/// A two-state switch. The host commits or rejects the proposed value.
pub fn switch(
    element: Stateful<Div>,
    on: bool,
    status: Status,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    press(
        element.role(Role::Switch).aria_toggled(on.into()),
        status,
        false,
        move |_, window, cx| on_change(&!on, window, cx),
    )
}

/// A button that stays pressed. The host commits or rejects the proposed value.
pub fn toggle(
    element: Stateful<Div>,
    pressed: bool,
    status: Status,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    press(
        element.role(Role::Button).aria_toggled(pressed.into()),
        status,
        true,
        move |_, window, cx| on_change(&!pressed, window, cx),
    )
}

/// A set of actions with independent focus stops.
pub fn button_group(element: Stateful<Div>) -> Stateful<Div> {
    element.role(Role::Group)
}

/// Suspend the actions of already-bound buttons while the group is disabled.
/// Apply `tab_stop(false)` to each member to skip the group in keyboard traversal.
pub fn disabled_group(element: Stateful<Div>) -> Stateful<Div> {
    button_group(element)
        .aria_description("Disabled")
        .relative()
        .capture_key_down(|event, window, cx| {
            consume_activation(&event.keystroke, true, window, cx);
        })
        .capture_key_up(|event, window, cx| {
            consume_activation(&event.keystroke, true, window, cx);
        })
        .child(gpui::div().absolute().inset_0().block_mouse_except_scroll())
}
