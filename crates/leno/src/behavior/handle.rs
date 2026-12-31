// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/handle.md")]

use crate::behavior::popup::{Change, Popup, Reason};

#[derive(Clone, Debug, PartialEq)]
pub struct Handle<T, P> {
    popup: Popup<T>,
    triggers: Vec<(T, P)>,
}

impl<T, P> Default for Handle<T, P> {
    fn default() -> Handle<T, P> {
        Handle {
            popup: Popup::default(),
            triggers: Vec::new(),
        }
    }
}

impl<T: Clone + PartialEq, P> Handle<T, P> {
    pub fn new() -> Handle<T, P> {
        Handle::default()
    }

    pub fn popup(&self) -> &Popup<T> {
        &self.popup
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn active(&self) -> Option<&T> {
        self.popup.active()
    }

    pub fn register(&mut self, id: T, payload: P) {
        match self.triggers.iter_mut().find(|(known, _)| *known == id) {
            Some(entry) => entry.1 = payload,
            None => self.triggers.push((id, payload)),
        }
    }

    pub fn payload(&self) -> Option<&P> {
        self.popup.active().and_then(|id| self.payload_of(id))
    }

    pub fn payload_of(&self, id: &T) -> Option<&P> {
        self.triggers
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, payload)| payload)
    }

    pub fn ask_open(&self, id: T, reason: Reason) -> Option<Change<T>> {
        self.payload_of(&id)?;
        self.popup.ask_open(id, reason)
    }

    pub fn ask_close(&self, reason: Reason) -> Option<Change<T>> {
        self.popup.ask_close(reason)
    }

    pub fn apply(&mut self, change: Change<T>) {
        self.popup.apply(change);
    }

    pub fn open(&mut self, id: T, reason: Reason) -> Option<Change<T>> {
        let change = self.ask_open(id, reason)?;
        self.popup.apply(change.clone());
        Some(change)
    }

    pub fn open_with(&mut self, id: T, payload: P, reason: Reason) -> Option<Change<T>> {
        self.register(id.clone(), payload);
        self.open(id, reason)
    }

    pub fn close(&mut self, reason: Reason) -> Option<Change<T>> {
        self.popup.close(reason)
    }
}

#[cfg(test)]
mod tests;
