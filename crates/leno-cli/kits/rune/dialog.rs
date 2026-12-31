// SPDX-License-Identifier: MIT-0

//! A centered modal with one close action.

use super::panel::{Panel, modal};
use leno_rune::popup::Popup;
use rune::El;

/// Create the controller for [`Panel::dialog`], initially focused on close.
pub fn dialog(id: impl Into<String>) -> Popup {
    modal(leno_rune::dialog::new(id))
}

impl Panel<'_> {
    /// Bind a [`dialog`] controller to a centered modal with one close action.
    pub fn dialog<S: 'static>(
        self,
        popup: &Popup,
        bind: impl Fn(&mut S) -> &mut Popup + Clone + 'static,
    ) -> El {
        self.render(popup, bind, false, None)
    }
}
