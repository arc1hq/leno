// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

const PERCENT: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Indeterminate,
    Progressing,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    value: Option<f64>,
    min: f64,
    max: f64,
}

impl Progress {
    pub const fn new(value: Option<f64>) -> Progress {
        Progress {
            value,
            min: 0.0,
            max: PERCENT,
        }
    }

    #[must_use]
    pub const fn range(mut self, min: f64, max: f64) -> Progress {
        self.min = if min.is_finite() { min } else { 0.0 };
        self.max = if max.is_finite() { max } else { PERCENT };
        self
    }

    pub const fn min(self) -> f64 {
        self.min
    }

    pub const fn max(self) -> f64 {
        self.max
    }

    pub fn value(self) -> Option<f64> {
        let value = self.value.filter(|value| value.is_finite())?;
        Some(
            value
                .max(self.min.min(self.max))
                .min(self.max.max(self.min)),
        )
    }

    pub fn status(self) -> Status {
        match self.value() {
            None => Status::Indeterminate,
            Some(value) if self.min > self.max && value > self.max => Status::Progressing,
            Some(value) if self.min <= self.max && value < self.max => Status::Progressing,
            Some(_) => Status::Complete,
        }
    }

    pub fn fraction(self) -> Option<f64> {
        let value = self.value()?;
        let span = self.max - self.min;
        if span == 0.0 {
            return Some(0.0);
        }
        let fraction = if span.is_finite() {
            (value - self.min) / span
        } else {
            (value * 0.5 - self.min * 0.5) / (self.max * 0.5 - self.min * 0.5)
        };
        Some(fraction.clamp(0.0, 1.0))
    }

    pub fn value_text(self, format: Option<&dyn Fn(f64) -> String>) -> Option<String> {
        match format {
            Some(format) => self.value().map(format),
            None => self
                .fraction()
                .map(|fraction| format!("{:.0}%", (fraction * PERCENT).round())),
        }
    }
}
