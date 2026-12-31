// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

use crate::behavior::choice::{Checked, Choice, Input};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Next {
    #[default]
    All,
    None,
    Partial,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<V> {
    checked: Choice<V>,
    partial: Vec<V>,
    next: Next,
}

impl<V: Clone + PartialEq> Default for Group<V> {
    fn default() -> Group<V> {
        Group::new(Vec::new())
    }
}

impl<V: Clone + PartialEq> Group<V> {
    pub fn new(checked: Vec<V>) -> Group<V> {
        let checked = Choice::multiple(checked);
        Group {
            partial: checked.value().to_vec(),
            checked,
            next: Next::All,
        }
    }

    pub fn checked(&self) -> &[V] {
        self.checked.value()
    }

    pub fn is_checked(&self, value: &V) -> bool {
        self.checked.is_chosen(value)
    }

    pub fn parent(&self, all: &[V]) -> Checked {
        self.checked.checked(all)
    }

    pub fn press(&mut self, value: &V) {
        self.checked.on(Input::Press(value.clone()));
        self.partial = self.checked().to_vec();
        self.next = Next::All;
    }

    pub fn press_parent(&mut self, all: &[V], disabled: &[V]) {
        let mut nothing = Vec::new();
        let mut everything = Vec::with_capacity(all.len());
        for value in all {
            if everything.contains(value) {
                continue;
            }
            if disabled.contains(value) {
                if !self.is_checked(value) {
                    continue;
                }
                nothing.push(value.clone());
            }
            everything.push(value.clone());
        }
        self.partial = everything
            .iter()
            .filter(|v| disabled.contains(v) || self.partial.contains(v))
            .cloned()
            .collect();
        let next = if self.partial == everything || self.partial == nothing {
            self.next = Next::All;
            if self.checked().len() == everything.len()
                && everything.iter().all(|v| self.is_checked(v))
            {
                nothing
            } else {
                everything
            }
        } else {
            let (checked, next) = match self.next {
                Next::All => (everything, Next::None),
                Next::None => (nothing, Next::Partial),
                Next::Partial => (self.partial.clone(), Next::All),
            };
            self.next = next;
            checked
        };
        self.checked.on(Input::Set(next));
    }
}
