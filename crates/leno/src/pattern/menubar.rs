// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
//! Move between the menus of a bar and keep at most one of them open.
//!
//! ```
//! use leno::pattern::menubar::{Effect, Input, Menubar};
//! use leno::pattern::menu::Opened;
//!
//! let enabled = [true, false, true];
//! let mut bar = Menubar::new();
//! assert_eq!(bar.on(Input::Press(0), &enabled), [Effect::Open(0, Opened::Pointer)]);
//! let events = bar.on(Input::Next, &enabled);
//! assert_eq!(events, [Effect::Close(0), Effect::Open(2, Opened::First)]);
//! ```

#[cfg(test)]
mod tests;

use crate::behavior::collection::{Collection, Item};
use crate::behavior::roving::{Nav, Rove, step};
use crate::pattern::menu::Opened;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Press(usize),
    /// The pointer reached a trigger. It switches menus only while one is open.
    Hover(usize),
    Focus(usize),
    Next,
    Previous,
    First,
    Last,
    Open(Opened),
    /// The open menu closed itself, after a choice, Escape or an outside press.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Open(usize, Opened),
    Close(usize),
    Focus(usize),
}

/// The trigger in the Tab order and the open menu. Pass every call the enabled
/// state of each trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Menubar {
    at: Option<usize>,
    open: Option<usize>,
}

impl Menubar {
    pub const fn new() -> Self {
        Self {
            at: None,
            open: None,
        }
    }

    pub const fn open(&self) -> Option<usize> {
        self.open
    }

    /// The trigger that takes Tab.
    pub fn stop(&self, enabled: &[bool]) -> Option<usize> {
        self.at
            .filter(|at| on(enabled, *at))
            .or_else(|| enabled.iter().position(|enabled| *enabled))
    }

    pub fn on(&mut self, input: Input, enabled: &[bool]) -> Vec<Effect> {
        match input {
            Input::Press(at) | Input::Hover(at) | Input::Focus(at) if !on(enabled, at) => {
                Vec::new()
            }
            Input::Press(at) if self.open == Some(at) => {
                self.open = None;
                vec![Effect::Close(at), Effect::Focus(at)]
            }
            Input::Press(at) => self.switch(at, Opened::Pointer),
            Input::Hover(at) if self.open.is_some_and(|open| open != at) => {
                self.switch(at, Opened::Pointer)
            }
            Input::Hover(_) => Vec::new(),
            Input::Focus(at) => {
                self.at = Some(at);
                Vec::new()
            }
            Input::Next => self.go(Nav::Next, enabled),
            Input::Previous => self.go(Nav::Previous, enabled),
            Input::First => self.go(Nav::First, enabled),
            Input::Last => self.go(Nav::Last, enabled),
            Input::Open(how) => self
                .stop(enabled)
                .map_or_else(Vec::new, |at| self.switch(at, how)),
            Input::Closed => {
                self.open = None;
                Vec::new()
            }
        }
    }

    fn go(&mut self, nav: Nav, enabled: &[bool]) -> Vec<Effect> {
        let rows: Collection<'_, usize> = enabled
            .iter()
            .enumerate()
            .map(|(at, enabled)| Item::new(at).enabled(*enabled))
            .collect();
        let from = self.open.or_else(|| self.stop(enabled));
        let Some(to) = step(&rows, from, nav, Rove::default()).filter(|to| Some(*to) != from)
        else {
            return Vec::new();
        };
        if self.open.is_some() {
            return self.switch(to, Opened::First);
        }
        self.at = Some(to);
        vec![Effect::Focus(to)]
    }

    fn switch(&mut self, to: usize, how: Opened) -> Vec<Effect> {
        self.at = Some(to);
        let close = self.open.replace(to).filter(|from| *from != to);
        close
            .map(Effect::Close)
            .into_iter()
            .chain([Effect::Open(to, how)])
            .collect()
    }
}

fn on(enabled: &[bool], at: usize) -> bool {
    enabled.get(at).copied().unwrap_or(false)
}
