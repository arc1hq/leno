// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/chips.md")]

#[cfg(test)]
mod tests;

use crate::behavior::roving::Nav;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Backspace,
    Delete,
    Return,
    Space,
    Up,
    Down,
    Type,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Backspace { empty: bool },
    Left { at_start: bool },
    Chip(usize, Key),
    Remove(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Input,
    Chip(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Remove(usize),
    Focus(Focus),
    Nav(Nav),
    Pass,
}

pub fn on(input: Input, count: usize) -> Vec<Effect> {
    let focus = |at: Option<usize>| Effect::Focus(at.map_or(Focus::Input, Focus::Chip));
    let last = count.checked_sub(1);
    match input {
        Input::Backspace { empty: true } => match last {
            Some(at) => vec![Effect::Remove(at)],
            None => vec![Effect::Pass],
        },
        Input::Left { at_start: true } => match last {
            Some(at) => vec![focus(Some(at))],
            None => vec![Effect::Pass],
        },
        Input::Backspace { empty: false } | Input::Left { at_start: false } => vec![Effect::Pass],
        Input::Remove(at) if at < count => vec![Effect::Remove(at), focus(None)],
        Input::Chip(at, key) if at < count => chip(at, key, count),
        Input::Remove(_) | Input::Chip(..) => Vec::new(),
    }
}

fn chip(at: usize, key: Key, count: usize) -> Vec<Effect> {
    let focus = |at: Option<usize>| Effect::Focus(at.map_or(Focus::Input, Focus::Chip));
    match key {
        Key::Left => vec![focus(at.checked_sub(1))],
        Key::Right => vec![focus(Some(at + 1).filter(|next| *next < count))],
        Key::Backspace | Key::Delete => {
            let next = if at + 1 >= count {
                at.checked_sub(1)
            } else {
                Some(at)
            };
            vec![Effect::Remove(at), focus(next)]
        }
        Key::Return | Key::Space | Key::Type => vec![focus(None)],
        Key::Up => vec![Effect::Nav(Nav::Previous), focus(None)],
        Key::Down => vec![Effect::Nav(Nav::Next), focus(None)],
    }
}
