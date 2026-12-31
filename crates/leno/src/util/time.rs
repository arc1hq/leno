use std::time::Duration;

const HALF_MS: f64 = 0.000_5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ms(pub u64);

impl Ms {
    pub const ZERO: Ms = Ms(0);
    pub const MINUTE: Ms = Ms(60_000);

    pub fn secs(seconds: f64) -> Ms {
        let span = Duration::try_from_secs_f64(seconds + HALF_MS).unwrap_or_default();
        Ms(u64::try_from(span.as_millis()).unwrap_or(u64::MAX))
    }

    pub fn as_secs(self) -> f64 {
        Duration::from(self).as_secs_f64()
    }

    #[must_use]
    pub const fn after(self, span: Ms) -> Ms {
        Ms(self.0.saturating_add(span.0))
    }

    #[must_use]
    pub const fn since(self, earlier: Ms) -> Ms {
        Ms(self.0.saturating_sub(earlier.0))
    }

    #[must_use]
    pub const fn before(self, span: Ms) -> Ms {
        Ms(self.0.saturating_sub(span.0))
    }
}

impl From<Ms> for Duration {
    fn from(ms: Ms) -> Duration {
        Duration::from_millis(ms.0)
    }
}
