// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Numeric,
    Alpha,
    Alphanumeric,
}

impl Kind {
    pub fn accepts(self, c: char) -> bool {
        match self {
            Kind::Numeric => c.is_ascii_digit(),
            Kind::Alpha => c.is_ascii_alphabetic(),
            Kind::Alphanumeric => c.is_ascii_alphanumeric(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Back,
    Forward,
    First,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act<'a> {
    Type(&'a str),
    Paste(&'a str),
    Edited(&'a str),
    Erase,
    EraseAll,
    Delete,
    Move(Move),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub changed: bool,
    pub complete: bool,
    pub refused: bool,
    pub focus: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    value: Vec<char>,
    length: usize,
    kind: Kind,
}

struct Typed {
    chars: Vec<char>,
    refused: bool,
}

impl Code {
    pub fn new(length: usize, kind: Kind) -> Code {
        Code {
            value: Vec::new(),
            length: length.max(1),
            kind,
        }
    }

    pub fn length(&self) -> usize {
        self.length
    }

    pub fn value(&self) -> String {
        self.value.iter().collect()
    }

    pub fn slot(&self, index: usize) -> Option<char> {
        self.value.get(index).copied()
    }

    pub fn complete(&self) -> bool {
        self.value.len() == self.length
    }

    pub fn set(&mut self, value: &str) {
        let typed = self.typed(value);
        self.value = typed.chars;
        self.value.truncate(self.length);
    }

    pub fn reach(&self) -> usize {
        self.value.len().min(self.length - 1)
    }

    pub fn land(&self, index: usize) -> usize {
        index.min(self.reach())
    }

    fn typed(&self, raw: &str) -> Typed {
        let mut refused = false;
        let chars = raw
            .chars()
            .filter(|c| !c.is_whitespace())
            .filter(|&c| {
                let ok = self.kind.accepts(c);
                refused |= !ok;
                ok
            })
            .collect();
        Typed { chars, refused }
    }

    fn write(&mut self, index: usize, chars: &[char]) -> (usize, bool) {
        let mut at = index.min(self.value.len());
        let mut overflow = false;
        for &c in chars {
            if at >= self.length {
                overflow = true;
                break;
            }
            match self.value.get_mut(at) {
                Some(slot) => *slot = c,
                None => self.value.push(c),
            }
            at += 1;
        }
        (at, overflow)
    }

    fn remove(&mut self, index: usize) {
        if index < self.value.len() {
            self.value.remove(index);
        }
    }

    pub fn apply(&mut self, index: usize, act: Act) -> Outcome {
        let before = self.value.clone();
        let was_full = self.complete();
        let last = self.length - 1;
        let index = self.land(index);
        let mut refused = false;
        let mut full_paste = false;
        let focus = match act {
            Act::Edited("") | Act::Delete => {
                self.remove(index);
                index
            }
            Act::Type(raw) | Act::Edited(raw) => {
                let typed = self.typed(raw);
                refused = typed.refused;
                match typed.chars.as_slice() {
                    [] => index,
                    [one] if self.slot(index) == Some(*one) => (index + 1).min(last),
                    chars => {
                        let (end, overflow) = self.write(index, chars);
                        refused |= overflow;
                        end.min(last)
                    }
                }
            }
            Act::Paste(raw) => {
                let typed = self.typed(raw);
                refused = typed.refused;
                full_paste = typed.chars.len() >= self.length;
                if typed.chars.is_empty() {
                    index
                } else {
                    let start = if full_paste { 0 } else { index };
                    let (end, overflow) = self.write(start, &typed.chars);
                    refused |= overflow;
                    end.min(last)
                }
            }
            Act::Erase if index < self.value.len() => {
                self.remove(index);
                index.saturating_sub(1)
            }
            Act::Erase => {
                let back = index.saturating_sub(1);
                if index > 0 {
                    self.remove(back);
                }
                back
            }
            Act::EraseAll => {
                self.value.clear();
                0
            }
            Act::Move(Move::Back) => index.saturating_sub(1),
            Act::Move(Move::Forward) => index + 1,
            Act::Move(Move::First) => 0,
            Act::Move(Move::End) => self.reach(),
        };
        let full = self.complete();
        Outcome {
            changed: self.value != before,
            complete: full && (!was_full || full_paste),
            refused,
            focus: self.land(focus),
        }
    }
}
