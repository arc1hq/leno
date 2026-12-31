// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Effect, Input, Listbox};
use crate::behavior::choice::{self, Choice, Mode};
use crate::behavior::collection::Collection;
use crate::behavior::roving::{Arrow, Key, KeyEvent, Modifiers, Nav};

const PAGE: isize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Real,
    Virtual,
}

impl Focus {
    pub fn navigation(self, event: KeyEvent) -> Option<Nav> {
        if event.ignored() {
            let groups = self == Self::Virtual && !event.prevented;
            return match event.key {
                Key::Arrow(Arrow::Down) if groups => Some(Nav::NextGroup),
                Key::Arrow(Arrow::Up) if groups => Some(Nav::PreviousGroup),
                Key::Arrow(_) | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Other => {
                    None
                }
            };
        }
        match event.key {
            Key::Arrow(Arrow::Down) if event.modifiers.command => Some(Nav::Last),
            Key::Arrow(Arrow::Up) if event.modifiers.command => Some(Nav::First),
            Key::Arrow(Arrow::Down) => Some(Nav::Next),
            Key::Arrow(Arrow::Up) => Some(Nav::Previous),
            Key::PageUp => Some(Nav::PageUp),
            Key::PageDown => Some(Nav::PageDown),
            Key::Home if self == Self::Real => Some(Nav::First),
            Key::End if self == Self::Real => Some(Nav::Last),
            Key::Home | Key::End | Key::Arrow(Arrow::Left | Arrow::Right) | Key::Other => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    First,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<K> {
    Input(Input<K>),
    Focused(K),
    Blur,
    Place(Edge),
    Move(isize),
    RowsChanged,
}

impl<K> From<Input<K>> for Event<K> {
    fn from(input: Input<K>) -> Self {
        Self::Input(input)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FocusTarget<K> {
    Option(K),
    ListIfLost,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Highlight<K> {
    #[default]
    Unchanged,
    Cleared,
    At {
        key: K,
        index: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update<K> {
    pub effects: Vec<Effect<K>>,
    pub highlight: Highlight<K>,
    pub focus: Option<FocusTarget<K>>,
    pub end_reached: bool,
    pub selection_changed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activation {
    #[default]
    ByMode,
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub activation: Activation,
    pub deselectable: bool,
}

impl<K: Clone + PartialEq> Listbox<K> {
    #[must_use]
    pub fn with_focus(mut self, focus: Focus) -> Self {
        self.focus = focus;
        self
    }

    pub fn active_descendant<'r>(&self, rows: &'r Collection<'_, K>) -> Option<&'r K> {
        self.lit(rows).filter(|_| self.focus == Focus::Virtual)
    }

    pub fn update(&mut self, event: impl Into<Event<K>>, rows: &Collection<'_, K>) -> Update<K> {
        let event = event.into();
        let previous = self.lit.clone();
        let lost = previous.as_ref().is_some_and(|k| rows.reaches(k).is_none());
        if lost {
            self.lit = None;
            self.pointed = false;
        }
        let move_focus = self.focus == Focus::Real && !matches!(event, Event::Focused(_));
        let effects = match event {
            Event::Input(Input::Nav(Nav::PageDown)) => self.move_by(PAGE, rows),
            Event::Input(Input::Nav(Nav::PageUp)) => self.move_by(-PAGE, rows),
            Event::Move(step) => self.move_by(step, rows),
            Event::Input(input) => self.on(input, rows),
            Event::Focused(key) => {
                if self.focus == Focus::Real && rows.reaches(&key).is_some() {
                    self.set_lit(key);
                }
                Vec::new()
            }
            Event::Blur => {
                self.typeahead.reset();
                self.hold(None);
                Vec::new()
            }
            Event::Place(edge) => self.place(edge, rows),
            Event::RowsChanged => self
                .placed
                .map_or_else(Vec::new, |edge| self.place(edge, rows)),
        };
        let mut result = Update {
            effects,
            highlight: Highlight::Unchanged,
            focus: None,
            end_reached: false,
            selection_changed: false,
        };
        if previous == self.lit {
            return result;
        }
        if let Some(index) = self.at(rows)
            && let Some(key) = rows.key(index)
        {
            result.highlight = Highlight::At {
                key: key.clone(),
                index,
            };
            result.end_reached = Some(index) == rows.last();
            if move_focus {
                result.focus = Some(FocusTarget::Option(key.clone()));
            }
        } else {
            result.highlight = Highlight::Cleared;
            if lost && move_focus {
                result.focus = Some(FocusTarget::ListIfLost);
            }
        }
        result
    }

    fn move_by(&mut self, step: isize, rows: &Collection<'_, K>) -> Vec<Effect<K>> {
        self.placed = None;
        if step == 0 {
            return Vec::new();
        }
        let direction = if step > 0 { Nav::Next } else { Nav::Previous };
        if step.unsigned_abs() == 1 {
            return self.on(Input::Nav(direction), rows);
        }
        let Some(at) = self.at(rows) else {
            return self.on(Input::Nav(direction), rows);
        };
        let can = |index: &usize| rows.reachable(*index);
        let offset = step.unsigned_abs() - 1;
        let to = if step > 0 {
            (at + 1..rows.len())
                .filter(can)
                .nth(offset)
                .or_else(|| rows.last())
        } else {
            (0..at)
                .rev()
                .filter(can)
                .nth(offset)
                .or_else(|| rows.first())
        };
        self.go(to, rows)
    }

    fn place(&mut self, edge: Edge, rows: &Collection<'_, K>) -> Vec<Effect<K>> {
        let to = match edge {
            Edge::First => rows.first(),
            Edge::Last => rows.last(),
        };
        self.placed = Some(edge);
        if to == self.at(rows) {
            return Vec::new();
        }
        self.go(to, rows)
    }

    pub fn select(
        &mut self,
        input: Input<K>,
        rows: &Collection<'_, K>,
        choice: &mut Choice<K>,
        policy: Policy,
        modifiers: Modifiers,
        accept: impl FnOnce(&[K]) -> bool,
    ) -> Update<K> {
        let input = if self.focus == Focus::Virtual && matches!(input, Input::Space { .. }) {
            Input::Activate
        } else {
            input
        };
        let from = self.lit(rows).cloned();
        let navigating = matches!(input, Input::Nav(_));
        let searching = matches!(input, Input::Type { .. } | Input::Space { .. });
        let multiple = choice.mode() == Mode::Multiple;
        let extending = modifiers.shift && multiple;
        let looping = self.rove.looping;
        if navigating && extending {
            self.rove.looping = false;
        }
        let mut result = self.update(input, rows);
        self.rove.looping = looping;
        let activating = result
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Activate(_)));
        let moved = result
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Reveal(_)));
        let automatic = match policy.activation {
            Activation::ByMode => !multiple,
            Activation::Automatic => true,
            Activation::Manual => false,
        };
        let Some(to) = self.lit(rows).cloned() else {
            return result;
        };
        if modifiers.alt {
            return result;
        }
        let order;
        let action = if extending && (activating || (navigating && moved)) {
            order = rows
                .items()
                .iter()
                .map(|item| item.key.clone())
                .collect::<Vec<_>>();
            choice::Input::Extend {
                to,
                order: &order,
                from: from.filter(|_| navigating),
                additive: !automatic || modifiers.command,
            }
        } else if activating {
            if (multiple && (!automatic || modifiers.command)) || (!multiple && policy.deselectable)
            {
                choice::Input::Press(to)
            } else {
                choice::Input::Choose(to)
            }
        } else if moved && (navigating || searching) && automatic && !modifiers.command {
            choice::Input::Choose(to)
        } else {
            return result;
        };
        result.selection_changed = choice.on_if(action, |k| rows.reaches(k).is_some(), accept);
        result
    }
}
