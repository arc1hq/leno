// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Part, Value};
use crate::util::date::{DateTime, Names, Time};
use crate::util::fuzzy::fold;

/// Marks that set the direction of text, which people cannot see or type.
pub const MARKS: [char; 3] = ['\u{200e}', '\u{200f}', '\u{61c}'];

/// The zeros of the scripts that write numbers with digits of their own. Each
/// is followed by the other nine.
const ZEROS: [char; 19] = [
    '0', '\u{660}', '\u{6f0}', '\u{966}', '\u{9e6}', '\u{a66}', '\u{ae6}', '\u{b66}', '\u{be6}',
    '\u{c66}', '\u{ce6}', '\u{d66}', '\u{e50}', '\u{ed0}', '\u{f20}', '\u{1040}', '\u{17e0}',
    '\u{1810}', '\u{ff10}',
];

/// The same digit from 0 to 9.
pub fn digit(c: char) -> Option<char> {
    let value = ZEROS.iter().find_map(|zero| {
        let value = u32::from(c).checked_sub(u32::from(*zero))?;
        (value < 10).then_some(value)
    });
    value.and_then(|value| char::from_digit(value, 10))
}

pub fn same_start(name: &str, c: char) -> bool {
    let letter = fold(c.encode_utf8(&mut [0; 4]));
    !letter.is_empty() && fold(name).starts_with(&letter)
}

/// How a part reads in text. `padded` fills it with zeros.
pub fn shown(part: Part, value: u16, padded: bool, names: &Names) -> String {
    match part {
        Part::Period => names.periods[usize::from(value.min(1))].to_string(),
        Part::Year if padded => format!("{value:04}"),
        Part::Month | Part::Day | Part::Hour | Part::Minute | Part::Second if padded => {
            format!("{value:02}")
        }
        Part::Year | Part::Month | Part::Day | Part::Hour | Part::Minute | Part::Second => {
            value.to_string()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Text(String),
    Part { part: Part, padded: bool },
}

/// The parts of a field, their order and the text between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    tokens: Vec<Token>,
    twelve: bool,
    rtl: bool,
}

const fn part(part: Part) -> Token {
    Token::Part { part, padded: true }
}

fn text(text: &str) -> Token {
    Token::Text(text.to_owned())
}

impl Format {
    /// Read a pattern such as `dd.MM.yyyy` or `M/d/y, h:mm a`, as Unicode CLDR
    /// lists them for every language.
    ///
    /// | Letters | Part |
    /// | --- | --- |
    /// | `y`, `M`, `d` | Year, month and day, which come together |
    /// | `H` | Hour from 0 to 23 |
    /// | `h` and `a` | Hour from 1 to 12, and AM or PM |
    /// | `m`, `s` | Minute and second |
    ///
    /// A doubled letter pads its number with zeros. Years always have all their
    /// digits. Put other Latin letters in `'quotes'`. Nothing for a pattern
    /// with an unknown letter, or with parts that make no date or time.
    pub fn new(pattern: &str) -> Option<Format> {
        let mut tokens = Vec::new();
        let mut twelve = false;
        let mut literal = String::new();
        let mut chars = pattern.chars().filter(|c| !MARKS.contains(c)).peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.next_if_eq(&'\'').is_some() {
                    literal.push('\'');
                    continue;
                }
                loop {
                    match chars.next()? {
                        '\'' if chars.next_if_eq(&'\'').is_some() => literal.push('\''),
                        '\'' => break,
                        c => literal.push(c),
                    }
                }
                continue;
            }
            if !c.is_ascii_alphabetic() {
                literal.push(c);
                continue;
            }
            let mut width = 1;
            while chars.next_if_eq(&c).is_some() {
                width += 1;
            }
            let part = match c {
                'y' => Part::Year,
                // Longer ones are month names.
                'M' | 'L' if width <= 2 => Part::Month,
                'd' => Part::Day,
                'H' | 'h' => Part::Hour,
                'm' => Part::Minute,
                's' => Part::Second,
                'a' => Part::Period,
                _ => return None,
            };
            twelve |= c == 'h';
            if !literal.is_empty() {
                tokens.push(Token::Text(std::mem::take(&mut literal)));
            }
            tokens.push(Token::Part {
                part,
                // AM and PM have no width.
                padded: width > 1 || part == Part::Period,
            });
        }
        if !literal.is_empty() {
            tokens.push(Token::Text(literal));
        }
        let mut format = Format::of(tokens, twelve);
        // A time reads from the left in every language.
        format.rtl = pattern.contains(['\u{200f}', '\u{61c}']) && !format.has(Part::Hour);
        format.is_whole().then_some(format)
    }

    fn is_whole(&self) -> bool {
        let has = |part| self.has(part);
        let count = self.parts().count();
        let repeated = self
            .parts()
            .enumerate()
            .any(|(at, part)| self.parts().take(at).any(|other| other == part));
        let date = has(Part::Year) && has(Part::Month) && has(Part::Day);
        let no_date = !has(Part::Year) && !has(Part::Month) && !has(Part::Day);
        let nested = (has(Part::Hour) || !has(Part::Minute) && !has(Part::Period))
            && (has(Part::Minute) || !has(Part::Second));
        count > 0 && !repeated && (date || no_date) && nested && has(Part::Period) == self.twelve
    }

    fn of(tokens: Vec<Token>, twelve: bool) -> Format {
        Format {
            tokens,
            twelve,
            rtl: false,
        }
    }

    /// `MM/dd/yyyy`, as people write it in the United States.
    pub fn date() -> Format {
        let tokens = vec![
            part(Part::Month),
            text("/"),
            part(Part::Day),
            text("/"),
            part(Part::Year),
        ];
        Format::of(tokens, false)
    }

    /// `yyyy-MM-dd`, as ISO 8601 writes it.
    pub fn iso_date() -> Format {
        let tokens = vec![
            part(Part::Year),
            text("-"),
            part(Part::Month),
            text("-"),
            part(Part::Day),
        ];
        Format::of(tokens, false)
    }

    /// `HH:mm`, on a 24 hour clock.
    pub fn time_24() -> Format {
        let tokens = vec![part(Part::Hour), text(":"), part(Part::Minute)];
        Format::of(tokens, false)
    }

    /// `hh:mm a`.
    pub fn time() -> Format {
        let tokens = vec![
            part(Part::Hour),
            text(":"),
            part(Part::Minute),
            text(" "),
            part(Part::Period),
        ];
        Format::of(tokens, true)
    }

    /// `MM/dd/yyyy, hh:mm a`.
    pub fn date_time() -> Format {
        let mut tokens = Format::date().tokens;
        tokens.push(text(", "));
        tokens.extend(Format::time().tokens);
        Format::of(tokens, true)
    }

    /// The same with seconds after the minutes, behind a colon. Nothing changes
    /// without minutes, or with seconds already there.
    #[must_use]
    pub fn with_seconds(mut self) -> Format {
        let minute = |token: &Token| {
            matches!(
                token,
                Token::Part {
                    part: Part::Minute,
                    ..
                }
            )
        };
        if !self.has(Part::Second)
            && let Some(at) = self.tokens.iter().position(minute)
        {
            let rest = self.tokens.split_off(at + 1);
            self.tokens.extend([text(":"), part(Part::Second)]);
            self.tokens.extend(rest);
        }
        self
    }

    /// Draw the parts from right to left and swap the Left and Right keys. Dates
    /// in Arabic ask for it with a mark in their pattern. Draw all others from
    /// left to right, also in a layout that is mirrored.
    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    pub(super) fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// The parts that people edit, in order.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        self.tokens.iter().filter_map(|token| match token {
            Token::Text(_) => None,
            Token::Part { part, .. } => Some(*part),
        })
    }

    pub fn has(&self, part: Part) -> bool {
        self.parts().any(|other| other == part)
    }

    pub(super) fn first(&self) -> Part {
        self.parts().next().unwrap_or(Part::Year)
    }

    pub(super) fn last(&self) -> Part {
        self.parts().last().unwrap_or(Part::Year)
    }

    pub(super) fn twelve(&self) -> bool {
        self.twelve
    }

    /// Whether a typed character leaves its part, as a slash does.
    pub(super) fn separates(&self, c: char) -> bool {
        c.is_whitespace()
            || "/.,:-\u{2013}".contains(c)
            || self.tokens.iter().any(|token| match token {
                Token::Text(text) => text.contains(c),
                Token::Part { .. } => false,
            })
    }

    /// A value with exactly the parts shown here. A date on its own starts at
    /// midnight. A time on its own is no date.
    pub fn fit(&self, value: Value) -> Option<Value> {
        let time = value.time().map(|time| {
            let minute = if self.has(Part::Minute) {
                time.minute()
            } else {
                0
            };
            let second = if self.has(Part::Second) {
                time.second()
            } else {
                0
            };
            Time::new(time.hour(), minute, second).unwrap_or(time)
        });
        match (self.has(Part::Day), self.has(Part::Hour)) {
            (true, true) => value.date().map(|date| {
                Value::DateTime(DateTime {
                    date,
                    time: time.unwrap_or_default(),
                })
            }),
            (true, false) => value.date().map(Value::Date),
            (false, _) => time.map(Value::Time),
        }
    }
}
