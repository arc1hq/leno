// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Arrow, Axis, Nav};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Arrow(Arrow),
    Home,
    End,
    PageUp,
    PageDown,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub command: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub modifiers: Modifiers,
    pub rtl: bool,
    pub prevented: bool,
}

impl KeyEvent {
    pub fn new(key: Key) -> Self {
        Self {
            key,
            modifiers: Modifiers::default(),
            rtl: false,
            prevented: false,
        }
    }

    pub fn ignored(self) -> bool {
        self.prevented || self.modifiers.alt
    }

    pub fn nav(self, axis: Axis) -> Option<Nav> {
        if self.ignored() || self.modifiers.command {
            return None;
        }
        match self.key {
            Key::Arrow(arrow) => axis.nav(arrow.inline(self.rtl)),
            Key::Home => Some(Nav::First),
            Key::End => Some(Nav::Last),
            Key::PageUp | Key::PageDown | Key::Other => None,
        }
    }
}

impl Arrow {
    #[must_use]
    pub fn inline(self, rtl: bool) -> Self {
        match self {
            Self::Left if rtl => Self::Right,
            Self::Right if rtl => Self::Left,
            Self::Up | Self::Down | Self::Left | Self::Right => self,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub selection: Option<(usize, usize)>,
    pub length: usize,
    pub rtl: bool,
    pub uses_up_down: bool,
}

impl Field {
    pub fn keeps_key(self, key: Key) -> bool {
        match key {
            Key::Home | Key::End => true,
            Key::Arrow(Arrow::Up | Arrow::Down) => self.uses_up_down,
            Key::Arrow(arrow @ (Arrow::Left | Arrow::Right)) => {
                self.selection.is_some_and(|(start, end)| {
                    start != end
                        || if arrow.inline(self.rtl) == Arrow::Left {
                            start > 0
                        } else {
                            end < self.length
                        }
                })
            }
            Key::PageUp | Key::PageDown | Key::Other => false,
        }
    }
}
