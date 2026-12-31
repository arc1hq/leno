// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::popup::{Modal, Popup, Reason};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Dialog,
    Alert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Backdrop,
    Popup,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub primary: bool,
    pub began: Part,
    pub ended: Part,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub kind: Kind,
    pub modal: Modal,
    pub pointer_dismissal: bool,
}

impl Rules {
    pub const fn dialog() -> Rules {
        Rules {
            kind: Kind::Dialog,
            modal: Modal::On,
            pointer_dismissal: true,
        }
    }

    pub const fn alert() -> Rules {
        Rules {
            kind: Kind::Alert,
            ..Rules::dialog()
        }
    }

    pub fn modal(self) -> Modal {
        match self.kind {
            Kind::Dialog => self.modal,
            Kind::Alert => Modal::On,
        }
    }

    fn pointer_closes(self, top: bool) -> bool {
        match self.kind {
            Kind::Dialog => top && self.pointer_dismissal,
            Kind::Alert => false,
        }
    }

    pub fn backdrop_press(self, press: Press, top: bool) -> Option<Reason> {
        let on_backdrop =
            press.primary && press.began == Part::Backdrop && press.ended == Part::Backdrop;
        (on_backdrop && self.pointer_closes(top)).then_some(Reason::OutsidePress)
    }

    pub fn focus_out(self, top: bool) -> Option<Reason> {
        match self.modal() {
            Modal::Off => self.pointer_closes(top).then_some(Reason::FocusOut),
            Modal::TrapFocus | Modal::On => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Return<T> {
    Trigger(T),
    Previous,
}

pub fn returns<T: Clone + PartialEq>(popup: &Popup<T>) -> Return<T> {
    let pressed = popup.reason() == Reason::TriggerPress;
    match popup.active().filter(|_| pressed) {
        Some(trigger) => Return::Trigger(trigger.clone()),
        None => Return::Previous,
    }
}

#[cfg(test)]
mod tests;
