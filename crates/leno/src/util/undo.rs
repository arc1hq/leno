// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/undo.md")]

use crate::Ms;
use std::collections::VecDeque;

pub const LIMIT: usize = 100;
pub const PAUSE: Ms = Ms(500);

/// The current state, the ones before it and the ones that were undone.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoStack<T> {
    past: VecDeque<T>,
    current: T,
    future: Vec<T>,
    limit: usize,
    pause: Ms,
    open: Option<(&'static str, Ms)>,
}

impl<T: Default> Default for UndoStack<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> UndoStack<T> {
    pub fn new(initial: T) -> Self {
        Self {
            past: VecDeque::new(),
            current: initial,
            future: Vec::new(),
            limit: LIMIT,
            pause: PAUSE,
            open: None,
        }
    }

    /// How many steps back to keep.
    #[must_use]
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// How long a pause ends a group.
    #[must_use]
    pub fn pause(mut self, pause: Ms) -> Self {
        self.pause = pause;
        self
    }

    pub fn current(&self) -> &T {
        &self.current
    }

    /// Change the current state without a new step, such as where the caret was
    /// before the next edit.
    pub fn current_mut(&mut self) -> &mut T {
        &mut self.current
    }

    /// Record an edit as a step of its own.
    pub fn record(&mut self, state: T) {
        self.future.clear();
        self.past
            .push_back(std::mem::replace(&mut self.current, state));
        while self.past.len() > self.limit {
            self.past.pop_front();
        }
        self.open = None;
    }

    /// Record an edit that joins the step before it while edits of the same
    /// `group` come without a pause.
    pub fn record_in(&mut self, group: &'static str, state: T, now: Ms) {
        let joins = self
            .open
            .is_some_and(|(open, at)| open == group && now.since(at) < self.pause);
        if joins {
            self.current = state;
        } else {
            self.record(state);
        }
        self.open = Some((group, now));
    }

    /// End the group, so the next edit is a new step.
    pub fn seal(&mut self) {
        self.open = None;
    }

    /// Step back and return the state to show.
    pub fn undo(&mut self) -> Option<&T> {
        self.open = None;
        let state = self.past.pop_back()?;
        self.future
            .push(std::mem::replace(&mut self.current, state));
        Some(&self.current)
    }

    /// Step forward again and return the state to show.
    pub fn redo(&mut self) -> Option<&T> {
        self.open = None;
        let state = self.future.pop()?;
        self.past
            .push_back(std::mem::replace(&mut self.current, state));
        Some(&self.current)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Rewrite every state, for a change that is not an edit, such as a file
    /// that finished loading.
    pub fn update(&mut self, mut change: impl FnMut(&mut T)) {
        self.past.iter_mut().for_each(&mut change);
        change(&mut self.current);
        self.future.iter_mut().for_each(change);
    }

    /// Forget every step and start from `state`.
    pub fn reset(&mut self, state: T) {
        self.past.clear();
        self.future.clear();
        self.current = state;
        self.open = None;
    }
}

#[cfg(test)]
mod tests;
