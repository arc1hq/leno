// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

use crate::Ms;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Loading,
    Loaded,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Avatar {
    status: Status,
    delay: Ms,
}

impl Avatar {
    pub const fn new(status: Status) -> Avatar {
        Avatar {
            status,
            delay: Ms::ZERO,
        }
    }

    #[must_use]
    pub fn delay(mut self, delay: Ms) -> Avatar {
        self.delay = delay;
        self
    }

    pub fn waits(self) -> bool {
        self.delay > Ms::ZERO
    }

    pub fn fallback_after(self) -> Option<Ms> {
        match self.status {
            Status::Loaded => None,
            Status::Idle | Status::Loading | Status::Error => Some(self.delay),
        }
    }
}

/// Letters that stand in for a picture: the first of the first and last word.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace().filter_map(|word| {
        word.chars()
            .find(|letter| letter.is_alphanumeric())
            .map(char::to_uppercase)
    });
    let first = words.next();
    let last = words.next_back();
    first.into_iter().chain(last).flatten().collect()
}
