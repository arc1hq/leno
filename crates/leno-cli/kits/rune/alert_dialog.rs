// SPDX-License-Identifier: MIT-0

//! A modal that asks for a decision.

use super::button::ButtonKind;
use super::panel::{Panel, modal};
use leno_rune::{Reason, button, popup::Popup};
use rune::{El, Tx};

/// Create the controller for [`Panel::alert_dialog`]. Focus starts on cancel.
pub fn alert_dialog(id: impl Into<String>) -> Popup {
    modal(leno_rune::alert_dialog::new(id))
}

impl Panel<'_> {
    /// Bind an [`alert_dialog`] controller to a confirmation prompt.
    /// Only activating the destructive action calls `confirm`, after closing.
    pub fn alert_dialog<S: 'static>(
        self,
        popup: &Popup,
        bind: impl Fn(&mut S) -> &mut Popup + Clone + 'static,
        confirm_key: &str,
        confirm_label: &str,
        confirm: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let get = bind.clone();
        let action = popup.is_open().then(|| {
            button::button(
                self.action(confirm_key, confirm_label, ButtonKind::Danger),
                move |s: &mut S, tx| {
                    get(s).close(Reason::ClosePress, tx);
                    confirm(s, tx);
                },
            )
        });
        self.render(popup, bind, false, action)
    }
}
