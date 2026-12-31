//! One pair of stable keys connects a label and its control in both directions.

use rune::{El, TxHandler};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label<'a> {
    pub key: &'a str,
    pub target: &'a str,
}

impl Label<'_> {
    pub fn root(&self, element: El) -> El {
        let target = self.target.to_owned();
        element
            .key(self.key)
            .preserve_focus_on_press(true)
            .on_background_press(TxHandler::any(move |tx| tx.focus(target.clone(), false)))
    }

    pub fn control(&self, element: El) -> El {
        element.key(self.target).labelled_by(self.key)
    }
}

#[cfg(test)]
mod tests;
