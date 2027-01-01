use std::cell::{Cell, RefCell};

use gpui::{IntoElement, Role, SharedString, Window, accesskit::Live, div, prelude::*};

/// Speaks through a live region, since GPUI has no call for it.
#[derive(Default)]
pub(crate) struct Announcer {
    words: RefCell<SharedString>,
    /// A new node makes the same words speak again.
    serial: Cell<u64>,
}

impl Announcer {
    pub fn say(&self, words: impl Into<SharedString>, window: &mut Window) {
        self.put(words);
        window.refresh();
    }

    /// Like [`say`](Self::say), while a frame is being drawn or is already due.
    pub fn put(&self, words: impl Into<SharedString>) {
        self.words.replace(words.into());
        self.serial.set(self.serial.get() + 1);
    }

    pub fn node(&self) -> Option<impl IntoElement + use<>> {
        self.speak(Role::Status, Live::Polite)
    }

    /// A node that interrupts what a screen reader says.
    pub fn urgent(&self) -> Option<impl IntoElement + use<>> {
        self.speak(Role::Alert, Live::Assertive)
    }

    fn speak(&self, role: Role, live: Live) -> Option<impl IntoElement + use<>> {
        let words = self.words.borrow().clone();
        (!words.is_empty()).then(|| {
            div()
                .id(("announcement", self.serial.get()))
                .absolute()
                .role(role)
                .aria_label(words.clone())
                .aria_value(words)
                .a11y_synthetic_children(move |tree| tree.parent_node().set_live(live))
        })
    }
}
