// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use std::{fmt, str::FromStr};

use super::{Date, NotIso, digits};

/// The half of the day on a 12 hour clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    Am,
    Pm,
}

/// A time of day to the second. Text is ISO 8601, such as `14:30:00`, and the
/// seconds may be missing when reading.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
}

impl Time {
    pub const MIDNIGHT: Time = Time {
        hour: 0,
        minute: 0,
        second: 0,
    };

    /// Nothing for a time that does not exist. Hours run from 0 to 23.
    pub fn new(
        hour: impl TryInto<u8>,
        minute: impl TryInto<u8>,
        second: impl TryInto<u8>,
    ) -> Option<Time> {
        let time = Time {
            hour: hour.try_into().ok()?,
            minute: minute.try_into().ok()?,
            second: second.try_into().ok()?,
        };
        (time.hour < 24 && time.minute < 60 && time.second < 60).then_some(time)
    }

    pub const fn hour(self) -> u8 {
        self.hour
    }

    pub const fn minute(self) -> u8 {
        self.minute
    }

    pub const fn second(self) -> u8 {
        self.second
    }

    /// The hour from 1 to 12 and its half of the day.
    pub const fn hour12(self) -> (u8, Period) {
        let hour = match self.hour % 12 {
            0 => 12,
            hour => hour,
        };
        let period = if self.hour < 12 {
            Period::Am
        } else {
            Period::Pm
        };
        (hour, period)
    }

    /// Seconds since midnight.
    pub fn seconds(self) -> u32 {
        (u32::from(self.hour) * 60 + u32::from(self.minute)) * 60 + u32::from(self.second)
    }

    pub fn from_seconds(seconds: u32) -> Option<Time> {
        Time::new(seconds / 3600, seconds / 60 % 60, seconds % 60)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

impl fmt::Debug for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Time {
    type Err = NotIso;

    fn from_str(text: &str) -> Result<Time, NotIso> {
        let read = |part: &str| digits(part, 2).ok_or(NotIso);
        let parts: Vec<&str> = text.split(':').collect();
        let time = match parts.as_slice() {
            [hour, minute] => Time::new(read(hour)?, read(minute)?, 0),
            [hour, minute, second] => {
                // A fraction of a second is dropped.
                let (second, rest) = second.split_once('.').unwrap_or((second, "0"));
                if rest.is_empty() || rest.bytes().any(|byte| !byte.is_ascii_digit()) {
                    return Err(NotIso);
                }
                Time::new(read(hour)?, read(minute)?, read(second)?)
            }
            _ => None,
        };
        time.ok_or(NotIso)
    }
}

/// A day and a time of day, without a time zone. Text is ISO 8601, such as
/// `2026-10-16T14:30:00`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub date: Date,
    pub time: Time,
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.date, self.time)
    }
}

impl fmt::Debug for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for DateTime {
    type Err = NotIso;

    fn from_str(text: &str) -> Result<DateTime, NotIso> {
        let (date, time) = text.split_once(['T', ' ']).ok_or(NotIso)?;
        Ok(DateTime {
            date: date.parse()?,
            time: time.parse()?,
        })
    }
}
