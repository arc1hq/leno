// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/search.md")]

use crate::util::time::Ms;

pub const PAUSE: Ms = Ms(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Escape {
    Clear,
    Leave,
}

pub fn escape(text: &str) -> Escape {
    if text.is_empty() {
        Escape::Leave
    } else {
        Escape::Clear
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    pause: Ms,
    typed: String,
    asked: String,
    shown: String,
    due: Option<Ms>,
}

impl Default for Search {
    fn default() -> Search {
        Search::with_pause(PAUSE)
    }
}

impl Search {
    pub fn with_pause(pause: Ms) -> Search {
        Search {
            pause,
            typed: String::new(),
            asked: String::new(),
            shown: String::new(),
            due: None,
        }
    }

    pub fn typed(&mut self, now: Ms, text: &str) -> Option<Ms> {
        let text = text.trim();
        text.clone_into(&mut self.typed);
        if text.is_empty() || text == self.asked {
            text.clone_into(&mut self.asked);
            self.due = None;
            return None;
        }
        let due = now.after(self.pause);
        self.due = Some(due);
        Some(due)
    }

    pub fn follow(&mut self, now: Ms) {
        if self.due.is_some_and(|due| now >= due) {
            self.asked.clone_from(&self.typed);
            self.due = None;
        }
    }

    pub fn due(&self) -> Option<Ms> {
        self.due
    }

    pub fn pausing(&self) -> bool {
        self.due.is_some()
    }

    pub fn landed(&mut self) {
        self.shown.clone_from(&self.asked);
    }

    pub fn text(&self) -> &str {
        &self.typed
    }

    pub fn asked(&self) -> &str {
        &self.asked
    }

    pub fn shown(&self) -> &str {
        &self.shown
    }
}

#[cfg(test)]
mod tests;
