// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! Read, format and step a number that people can also type.
//!
//! Keep the value in the host and the draft text in its editor. Block text that
//! [`Number::allows`] rejects while typing, then call [`Number::settle`] on blur
//! or Return and show [`Number::format`] of the result.
//!
//! ```
//! use leno::pattern::number::{Number, Step};
//!
//! let price = Number::new().range(0.0, 500.0).step(0.5).decimals(2);
//! assert!(price.allows("12."));
//! let value = price.settle("12.345", None);
//! assert_eq!(value, Some(12.35));
//! let value = price.step_by(value, Step::Up);
//! assert_eq!(value.map(|value| price.format(value)), Some("12.50".into()));
//! assert_eq!(price.settle("900", value), Some(500.0));
//! ```

#[cfg(test)]
mod tests;

/// Digits kept after the point when no count is set. It hides binary rounding.
const NOISE: usize = 10;
const SLACK: f64 = 1e-6;
const GROUP: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    PageUp,
    PageDown,
    Min,
    Max,
}

/// The limits and format of a field. Unbounded until [`range`](Self::range) is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    min: f64,
    max: f64,
    step: f64,
    page: f64,
    decimals: Option<u8>,
    grouped: bool,
}

impl Default for Number {
    fn default() -> Self {
        Self::new()
    }
}

impl Number {
    pub const fn new() -> Self {
        Self {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            page: 10.0,
            decimals: None,
            grouped: false,
        }
    }

    /// Either limit may be infinite. A `max` below `min` moves up to it.
    #[must_use]
    pub const fn range(mut self, min: f64, max: f64) -> Self {
        self.min = if min.is_nan() { f64::NEG_INFINITY } else { min };
        self.max = if max.is_nan() { f64::INFINITY } else { max };
        self.max = self.max.max(self.min);
        self
    }

    /// The distance between stops, counted from `min` when there is one. Page
    /// steps grow to ten of these.
    #[must_use]
    pub const fn step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
            self.page = step * 10.0;
        }
        self
    }

    /// The distance of a page step. Call it after [`step`](Self::step).
    #[must_use]
    pub const fn page(mut self, page: f64) -> Self {
        if page.is_finite() && page > 0.0 {
            self.page = page;
        }
        self
    }

    /// Always show this many digits after the point, and round to them.
    #[must_use]
    pub const fn decimals(mut self, decimals: u8) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Separate thousands with commas.
    #[must_use]
    pub const fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    /// How far one step goes.
    pub const fn increment(self) -> f64 {
        self.step
    }

    pub const fn min(self) -> Option<f64> {
        if self.min.is_finite() {
            Some(self.min)
        } else {
            None
        }
    }

    pub const fn max(self) -> Option<f64> {
        if self.max.is_finite() {
            Some(self.max)
        } else {
            None
        }
    }

    pub fn format(self, value: f64) -> String {
        let text = if let Some(decimals) = self.decimals {
            format!("{value:.*}", usize::from(decimals))
        } else {
            let text = format!("{value:.NOISE$}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        let (sign, digits) = match text.strip_prefix('-') {
            Some(digits) if digits.bytes().any(|c| matches!(c, b'1'..=b'9')) => ("-", digits),
            Some(digits) => ("", digits),
            None => ("", text.as_str()),
        };
        if !self.grouped {
            return format!("{sign}{digits}");
        }
        let (whole, rest) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
        let mut out = String::from(sign);
        for (at, digit) in whole.chars().enumerate() {
            if at > 0 && (whole.len() - at).is_multiple_of(GROUP) {
                out.push(',');
            }
            out.push(digit);
        }
        out.push_str(rest);
        out
    }

    /// Whether text could still become a number while someone types it.
    pub fn allows(self, text: &str) -> bool {
        let text = text.trim();
        let digits = match text.strip_prefix(['-', '\u{2212}']) {
            Some(_) if self.min >= 0.0 => return false,
            Some(digits) => digits,
            None => text.strip_prefix('+').unwrap_or(text),
        };
        let mut points = 0;
        digits.chars().all(|c| {
            points += usize::from(c == '.');
            c.is_ascii_digit() || c == ',' || (c == '.' && points == 1 && self.decimals != Some(0))
        })
    }

    /// The number in the text, before limits apply. Commas and spaces are skipped.
    pub fn parse(self, text: &str) -> Option<f64> {
        read(text).filter(|value| value.is_finite())
    }

    /// The value to keep when editing ends. Empty text clears it, and text that
    /// is not a number restores `before`.
    pub fn settle(self, text: &str, before: Option<f64>) -> Option<f64> {
        if text.trim().is_empty() {
            return None;
        }
        // Too many digits for a number still say which limit is meant.
        let value = read(text).map(|value| self.fit(value));
        value.filter(|value| value.is_finite()).or(before)
    }

    /// Move to the next stop in a direction. An empty field starts from zero, or
    /// from the limit nearest to it.
    pub fn step_by(self, value: Option<f64>, step: Step) -> Option<f64> {
        let Some(from) = value.filter(|value| value.is_finite()) else {
            return Some(match step {
                Step::Min => self.min().unwrap_or_else(|| self.fit(0.0)),
                Step::Max => self.max().unwrap_or_else(|| self.fit(0.0)),
                Step::Up | Step::Down | Step::PageUp | Step::PageDown => self.fit(0.0),
            });
        };
        let to = match step {
            Step::Up => self.next(from, self.step, true),
            Step::Down => self.next(from, self.step, false),
            Step::PageUp => self.next(from, self.page, true),
            Step::PageDown => self.next(from, self.page, false),
            Step::Min => self.min().unwrap_or(from),
            Step::Max => self.max().unwrap_or(from),
        };
        Some(self.fit(to))
    }

    /// Whether a step would change the value. Use it to disable a button at a limit.
    pub fn can(self, value: Option<f64>, step: Step) -> bool {
        let to = self.step_by(value, step);
        to.map(f64::to_bits) != value.map(f64::to_bits)
    }

    fn next(self, from: f64, by: f64, up: bool) -> f64 {
        let origin = self.min().unwrap_or(0.0);
        let finest = self.decimals.map_or(0.0, |d| 0.1_f64.powi(i32::from(d)));
        let by = by.max(finest);
        let stops = (from - origin) / by;
        let near = stops.round();
        let on_stop = (stops - near).abs() < SLACK;
        let to = match (on_stop, up) {
            (true, true) => near + 1.0,
            (true, false) => near - 1.0,
            (false, true) => stops.ceil(),
            (false, false) => stops.floor(),
        };
        // The last stop may fall short of the limit, which stays reachable.
        let to = origin + to * by;
        // Rounding to the decimals may land where it began.
        if self.fit(to).to_bits() == self.fit(from).to_bits() {
            return to + if up { by } else { -by };
        }
        to
    }

    fn fit(self, value: f64) -> f64 {
        let digits = self.decimals.map_or(NOISE, usize::from);
        let rounded = format!("{value:.digits$}").parse().unwrap_or(value);
        let fitted = rounded.clamp(self.min, self.max);
        // Negative zero would otherwise differ from zero.
        fitted + 0.0
    }
}

/// The number in plain text, which is infinite when it has too many digits.
fn read(text: &str) -> Option<f64> {
    let plain: String = text
        .chars()
        .filter(|c| *c != ',' && !c.is_whitespace())
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    let digits = plain.strip_prefix(['-', '+']).unwrap_or(&plain);
    let numeric = digits.bytes().all(|c| c.is_ascii_digit() || c == b'.');
    plain.parse().ok().filter(|_| numeric)
}
