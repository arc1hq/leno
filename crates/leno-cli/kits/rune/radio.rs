// SPDX-License-Identifier: MIT-0

//! Radio options in a group.

use super::controls::Controls;
use super::theme::SPACE;
use leno_rune::radio;
use rune::{El, Tx, col, el, row};

impl Controls<'_> {
    /// Render one radio option. The handler runs when this option becomes selected.
    pub fn radio<S: 'static>(
        &self,
        key: &str,
        name: &str,
        selected: bool,
        send: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let t = &self.theme;
        let d = self.theme.sizes().choice.mark;
        let ring = row().center().size(d, d).radius(d / 2.0).fill(t.surface);
        let ring = if selected {
            let dot = self.theme.sizes().choice.dot;
            ring.fill(t.accent)
                .child(self.indicator(key, el().size(dot, dot).radius(dot / 2.0).fill(t.on_accent)))
        } else {
            ring.border(1.0, t.choice_edge).group_border(t.choice_hover)
        };
        radio::bind(self.choice(key, name, ring), selected, self.status, send)
    }
}

/// Create a named radio group with one Tab stop and arrow-key selection.
pub fn radio_group(name: &str, items: impl IntoIterator<Item = El>) -> El {
    radio::group(
        col()
            .items_start()
            .gap(SPACE.stack)
            .label(name)
            .children(items),
    )
}
