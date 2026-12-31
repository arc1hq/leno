// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/focus.md")]

use crate::behavior::popup::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Initial {
    First,
    Popup,
    Stay,
}

pub fn initial(opened: Reason, focusable: bool) -> Initial {
    match opened {
        Reason::TriggerPress | Reason::Imperative | Reason::None if focusable => Initial::First,
        Reason::TriggerPress | Reason::Imperative | Reason::None => Initial::Popup,
        Reason::TriggerHover
        | Reason::TriggerFocus
        | Reason::OutsidePress
        | Reason::EscapeKey
        | Reason::ClosePress
        | Reason::FocusOut
        | Reason::ItemPress
        | Reason::Swipe
        | Reason::Disabled => Initial::Stay,
    }
}

pub fn moves_in(opened: Reason) -> bool {
    initial(opened, true) != Initial::Stay
}
