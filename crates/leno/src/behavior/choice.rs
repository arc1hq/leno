// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/choice.md")]

//! For single and multiple choice, range gestures and bulk actions, see the
//! [selection guide](crate::behavior::selection).

#[cfg(test)]
mod tests;

use crate::behavior::selection::{RangeAnchor, Selection};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Checked {
    #[default]
    Off,
    On,
    Mixed,
}

impl Checked {
    pub fn is_on(self) -> bool {
        self == Checked::On
    }

    pub fn pressed(self) -> bool {
        match self {
            Checked::Off | Checked::Mixed => true,
            Checked::On => false,
        }
    }
}

impl From<bool> for Checked {
    fn from(on: bool) -> Checked {
        if on { Checked::On } else { Checked::Off }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Single,
    Multiple,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<'a, K> {
    Press(K),
    Choose(K),
    Extend {
        to: K,
        order: &'a [K],
        from: Option<K>,
        additive: bool,
    },
    Range(K, &'a [K]),
    All(&'a [K]),
    None(&'a [K]),
    Flip(&'a [K]),
    Clear,
    Set(Vec<K>),
    Keep(&'a [K]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice<K> {
    mode: Mode,
    required: bool,
    picked: Selection<K>,
    anchor: Option<RangeAnchor<K>>,
    limit: Option<usize>,
}

impl<K: Clone + PartialEq> Choice<K> {
    pub fn new(mode: Mode, value: Vec<K>) -> Choice<K> {
        let mut choice = Choice {
            mode,
            required: false,
            picked: Selection::default(),
            anchor: None,
            limit: None,
        };
        choice.on(Input::Set(value));
        choice
    }

    pub fn single(value: Option<K>) -> Choice<K> {
        Choice::new(Mode::Single, value.into_iter().collect())
    }

    pub fn multiple(value: Vec<K>) -> Choice<K> {
        Choice::new(Mode::Multiple, value)
    }

    #[must_use]
    pub fn required(mut self) -> Choice<K> {
        self.required = true;
        self
    }

    #[must_use]
    pub fn limited_to(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn anchor(&self) -> Option<&K> {
        self.anchor.as_ref().map(|anchor| &anchor.key)
    }

    pub fn set_anchor(&mut self, key: Option<K>) {
        self.anchor = key.map(|key| RangeAnchor {
            key,
            base: self.value().to_vec(),
        });
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn value(&self) -> &[K] {
        self.picked.picked()
    }

    pub fn first(&self) -> Option<&K> {
        self.value().first()
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    pub fn is_chosen<Q: ?Sized>(&self, key: &Q) -> bool
    where
        K: PartialEq<Q>,
    {
        self.value().iter().any(|k| k == key)
    }

    pub fn checked(&self, listed: &[K]) -> Checked {
        let on = listed.iter().filter(|k| self.picked.contains(k)).count();
        match on {
            0 => Checked::Off,
            on if on == listed.len() => Checked::On,
            _ => Checked::Mixed,
        }
    }

    pub fn after(&self, input: Input<'_, K>) -> Vec<K> {
        self.propose(input, |_| true)
            .as_ref()
            .unwrap_or(self)
            .value()
            .to_vec()
    }

    pub fn on(&mut self, input: Input<'_, K>) -> bool {
        self.on_if(input, |_| true, |_| true)
    }

    pub fn on_if(
        &mut self,
        input: Input<'_, K>,
        selectable: impl Fn(&K) -> bool,
        accept: impl FnOnce(&[K]) -> bool,
    ) -> bool {
        let Some(next) = self.propose(input, selectable) else {
            return false;
        };
        let changed = next.value() != self.value();
        if changed && !accept(next.value()) {
            return false;
        }
        *self = next;
        changed
    }

    fn propose(&self, input: Input<'_, K>, selectable: impl Fn(&K) -> bool) -> Option<Self> {
        let external = matches!(input, Input::Set(_) | Input::Keep(_));
        let mut next = self.clone();
        next.apply(input, selectable);
        (external || self.permits(next.value().len())).then_some(next)
    }

    pub(crate) fn permits(&self, count: usize) -> bool {
        if count == 0 && self.required && !self.is_empty() {
            return false;
        }
        count <= self.value().len() || self.limit.is_none_or(|limit| count <= limit)
    }

    fn apply(&mut self, input: Input<'_, K>, selectable: impl Fn(&K) -> bool) {
        match input {
            Input::Press(key) => {
                if !selectable(&key) {
                    return;
                }
                if self.mode == Mode::Single && !self.is_chosen(&key) {
                    self.picked.clear();
                }
                self.picked.toggle(&key);
                self.set_anchor(Some(key));
            }
            Input::Choose(key) => self.choose(key, selectable),
            Input::Range(to, order) => self.extend(to, order, None, true, selectable),
            Input::Extend {
                to,
                order,
                from,
                additive,
            } => {
                self.extend(to, order, from, additive, selectable);
            }
            Input::All(listed) | Input::Flip(listed) | Input::None(listed) => {
                if self.mode == Mode::Single && !matches!(input, Input::None(_)) {
                    return;
                }
                let keys: Vec<_> = listed.iter().filter(|k| selectable(k)).cloned().collect();
                if keys.is_empty() {
                    return;
                }
                let remove = matches!(input, Input::None(_))
                    || (matches!(input, Input::Flip(_)) && self.picked.holds_all(&keys));
                let mut value = self.value().to_vec();
                if remove {
                    value.retain(|key| !keys.contains(key));
                } else {
                    for key in keys {
                        if !value.contains(&key) {
                            value.push(key);
                        }
                    }
                }
                if value != self.value() {
                    self.anchor = None;
                    self.picked = Selection::from_unique(value);
                }
            }
            Input::Clear => {
                self.picked.clear();
                self.anchor = None;
            }
            Input::Set(mut value) => {
                if self.mode == Mode::Single {
                    value.truncate(1);
                }
                let kept = Selection::of(value);
                if kept.len() != self.value().len()
                    || kept.picked().iter().any(|k| !self.is_chosen(k))
                {
                    self.anchor = None;
                }
                self.picked = kept;
            }
            Input::Keep(listed) => {
                self.picked.keep(listed);
                if let Some(anchor) = &mut self.anchor {
                    if listed.contains(&anchor.key) {
                        anchor.base.retain(|k| listed.contains(k));
                    } else {
                        self.anchor = None;
                    }
                }
            }
        }
    }

    fn choose(&mut self, key: K, selectable: impl Fn(&K) -> bool) {
        if selectable(&key) {
            self.picked = Selection::from_unique(vec![key.clone()]);
            self.set_anchor(Some(key));
        }
    }

    fn extend(
        &mut self,
        to: K,
        order: &[K],
        from: Option<K>,
        additive: bool,
        selectable: impl Fn(&K) -> bool,
    ) {
        if self.mode == Mode::Single {
            self.choose(to, selectable);
            return;
        }
        if !order.contains(&to) {
            return;
        }
        if self.anchor().is_none_or(|key| !order.contains(key)) {
            self.set_anchor(Some(
                from.filter(|k| order.contains(k))
                    .unwrap_or_else(|| to.clone()),
            ));
        }
        if let Some(anchor) = &self.anchor
            && let Some(next) = anchor.extend(order, &to, additive, selectable)
        {
            self.picked = Selection::from_unique(next);
        }
    }
}

pub fn choose<K: Clone + PartialEq>(value: &[K], item: &K, mode: Mode) -> Vec<K> {
    let choice = Choice::new(mode, value.to_vec());
    let choice = match mode {
        Mode::Single => choice.required(),
        Mode::Multiple => choice,
    };
    choice.after(Input::Press(item.clone()))
}

pub fn label<'a, K: PartialEq + 'a>(
    value: &[K],
    items: impl IntoIterator<Item = (&'a K, &'a str)>,
) -> Option<String> {
    let chosen: Vec<&str> = items
        .into_iter()
        .filter(|(key, _)| value.contains(key))
        .map(|(_, label)| label)
        .collect();
    (!chosen.is_empty()).then(|| chosen.join(", "))
}

pub fn retain<K: Clone + PartialEq>(value: &[K], items: &[K]) -> Vec<K> {
    value
        .iter()
        .filter(|key| items.contains(key))
        .cloned()
        .collect()
}
