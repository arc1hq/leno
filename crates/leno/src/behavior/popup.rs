// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/popup.md")]

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reason {
    TriggerHover,
    TriggerFocus,
    TriggerPress,
    OutsidePress,
    EscapeKey,
    ClosePress,
    FocusOut,
    Swipe,
    Imperative,
    ItemPress,
    Disabled,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modal {
    #[default]
    Off,
    TrapFocus,
    On,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change<T> {
    pub open: bool,
    pub trigger: Option<T>,
    pub reason: Reason,
    pub switch: bool,
    pub instant: bool,
}

impl<T> Change<T> {
    #[must_use]
    pub fn instant(mut self) -> Self {
        self.instant = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Popup<T> {
    open: bool,
    active: Option<T>,
    reason: Reason,
    instant: bool,
}

impl<T> Default for Popup<T> {
    fn default() -> Popup<T> {
        Popup {
            open: false,
            active: None,
            reason: Reason::None,
            instant: false,
        }
    }
}

impl<T: Clone + PartialEq> Popup<T> {
    pub fn closed() -> Popup<T> {
        Popup::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn active(&self) -> Option<&T> {
        self.active.as_ref()
    }

    pub fn open_from(&self, trigger: &T) -> bool {
        self.open && self.active.as_ref() == Some(trigger)
    }

    pub fn reason(&self) -> Reason {
        self.reason
    }

    pub fn instant(&self) -> bool {
        self.instant
    }

    pub fn ask_open(&self, trigger: T, reason: Reason) -> Option<Change<T>> {
        if self.open_from(&trigger) {
            return None;
        }
        Some(Change {
            open: true,
            trigger: Some(trigger),
            reason,
            switch: self.open,
            instant: false,
        })
    }

    pub fn ask_close(&self, reason: Reason) -> Option<Change<T>> {
        if !self.open {
            return None;
        }
        Some(Change {
            open: false,
            trigger: self.active.clone(),
            reason,
            switch: false,
            instant: false,
        })
    }

    pub fn ask_press(&self, trigger: T, patient: bool) -> Option<Change<T>> {
        if !self.open_from(&trigger) {
            return self.ask_open(trigger, Reason::TriggerPress);
        }
        if patient {
            return self.ask_keep(Reason::TriggerPress);
        }
        self.ask_close(Reason::TriggerPress)
    }

    pub fn ask_keep(&self, reason: Reason) -> Option<Change<T>> {
        if !self.open || self.reason == reason {
            return None;
        }
        Some(Change {
            open: true,
            trigger: self.active.clone(),
            reason,
            switch: false,
            instant: true,
        })
    }

    pub fn apply(&mut self, change: Change<T>) {
        self.open = change.open;
        if change.trigger.is_some() {
            self.active = change.trigger;
        }
        self.reason = change.reason;
        self.instant = change.instant;
    }

    pub fn open(&mut self, trigger: T, reason: Reason) -> Option<Change<T>> {
        self.applied(self.ask_open(trigger, reason))
    }

    pub fn close(&mut self, reason: Reason) -> Option<Change<T>> {
        self.applied(self.ask_close(reason))
    }

    fn applied(&mut self, change: Option<Change<T>>) -> Option<Change<T>> {
        let change = change?;
        self.apply(change.clone());
        Some(change)
    }
}
