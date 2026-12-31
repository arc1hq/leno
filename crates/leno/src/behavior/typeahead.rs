// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/typeahead.md")]

#[cfg(test)]
mod tests;

use crate::{Ms, util::fuzzy::fold};

pub const RESET: Ms = Ms(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typeahead {
    typed: String,
    last: Ms,
    timeout: Ms,
    repeat: Option<String>,
}

impl Default for Typeahead {
    fn default() -> Self {
        Self::with_timeout(RESET)
    }
}

impl Typeahead {
    pub fn with_timeout(timeout: Ms) -> Self {
        Self {
            typed: String::new(),
            last: Ms::ZERO,
            timeout,
            repeat: None,
        }
    }

    pub fn running(&self, now: Ms) -> bool {
        !self.typed.is_empty() && now.since(self.last) < self.timeout
    }

    pub fn reset(&mut self) {
        self.typed.clear();
        self.repeat = None;
    }

    pub fn key(
        &mut self,
        c: char,
        now: Ms,
        labels: &[Option<&str>],
        at: Option<usize>,
    ) -> Option<usize> {
        self.key_with(c, now, labels, at, fold)
    }

    pub fn key_with(
        &mut self,
        c: char,
        now: Ms,
        labels: &[Option<&str>],
        at: Option<usize>,
        normalize: impl Fn(&str) -> String,
    ) -> Option<usize> {
        if !self.running(now) {
            self.reset();
        }
        if c.is_control() || (c == ' ' && self.typed.is_empty()) {
            return None;
        }
        let unit = normalize(c.encode_utf8(&mut [0; 4]));
        if unit.is_empty() {
            return None;
        }
        let first = self.typed.is_empty();
        if first {
            self.repeat = Some(unit.clone());
        } else if self.repeat.as_ref() != Some(&unit) {
            self.repeat = None;
        }
        self.typed.push_str(&unit);
        self.last = now;
        let current = at.filter(|&i| i < labels.len());
        let next = current.map_or(0, |i| i + 1);
        let scan = |start: usize, prefix: &str| {
            (start..labels.len()).chain(0..start).find(|&i| {
                labels[i].is_some_and(|label| normalize(label.trim()).starts_with(prefix))
            })
        };
        if first {
            return scan(next, &self.typed);
        }
        scan(current.unwrap_or(0), &self.typed).or_else(|| scan(next, self.repeat.as_deref()?))
    }
}
