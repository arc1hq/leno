// SPDX-License-Identifier: MIT-0

//! An anchored panel that leaves the page usable.

use super::panel::Panel;
use leno_rune::popup::Popup;
use rune::{Align, El, Side};

/// Create the controller for [`Panel::popover`], centered below its trigger.
pub fn popover(id: impl Into<String>) -> Popup {
    leno_rune::popover::new(id).placement(Side::Bottom, Align::Center, 4.0)
}

impl Panel<'_> {
    /// Bind a [`popover`] controller to an anchored, non-modal panel.
    pub fn popover<S: 'static>(
        self,
        popup: &Popup,
        bind: impl Fn(&mut S) -> &mut Popup + Clone + 'static,
    ) -> El {
        self.render(popup, bind, true, None)
    }
}
