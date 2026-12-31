// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/inline-edit.md")]

use crate::behavior::focus_recovery::{Active, focus_lost};
use crate::util::time::Ms;

pub const PAUSE: Ms = Ms(1_000);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blur {
    #[default]
    Commit,
    Cancel,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    SelectAll,
    Type(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Return,
    Tab,
    Blur,
    Imperative,
    Pause,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key<'a> {
    pub key: &'a str,
    pub composing: bool,
    pub key_code: u16,
    pub shift: bool,
}

impl Key<'_> {
    pub fn start(self, modified: bool) -> Option<Start> {
        if modified || self.composing || self.key_code == 229 {
            return None;
        }
        if matches!(self.key, "Enter" | "F2") {
            return Some(Start::SelectAll);
        }
        let mut chars = self.key.chars();
        let c = chars.next()?;
        (chars.next().is_none() && c != ' ' && !c.is_control()).then_some(Start::Type(c))
    }

    pub fn input(self, multiline: bool) -> Option<Input> {
        if self.composing || self.key_code == 229 {
            return None;
        }
        match self.key {
            "Enter" if !(multiline && self.shift) => Some(Input::Return),
            "Tab" => Some(Input::Tab),
            "Escape" => Some(Input::Escape),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Type(String),
    Return,
    Tab,
    Commit,
    Escape,
    Blur,
    Tick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Save(String),
    Wake(Ms),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    SelectAll,
    CaretAtEnd,
    Input,
    RestoreIfLost,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub effects: Vec<Effect>,
    pub focus: Option<Focus>,
    pub finished: bool,
}

impl Outcome {
    pub fn restore<E>(
        &self,
        active: Active,
        origin: Option<E>,
        holder: Option<E>,
        connected: impl Fn(&E) -> bool,
    ) -> Option<E> {
        if self.focus != Some(Focus::RestoreIfLost) || !focus_lost(active) {
            return None;
        }
        origin
            .filter(&connected)
            .or_else(|| holder.filter(connected))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Editing {
        base: String,
        draft: String,
        due: Option<Ms>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineEdit {
    pause: Option<Ms>,
    blur: Blur,
    state: State,
}

impl InlineEdit {
    pub fn new() -> InlineEdit {
        InlineEdit::default()
    }

    #[must_use]
    pub fn saves_after(mut self, pause: Ms) -> InlineEdit {
        self.pause = Some(pause);
        self
    }

    #[must_use]
    pub fn on_blur(mut self, blur: Blur) -> Self {
        self.blur = blur;
        self
    }

    pub fn begin(&mut self, value: &str) {
        self.start(value, Start::SelectAll, false);
    }

    pub fn start(&mut self, value: &str, start: Start, disabled: bool) -> Option<Focus> {
        if disabled || self.editing() {
            return None;
        }
        let (draft, focus) = match start {
            Start::SelectAll => (value.to_owned(), Focus::SelectAll),
            Start::Type(c) => (c.to_string(), Focus::CaretAtEnd),
        };
        self.state = State::Editing {
            base: value.to_owned(),
            draft,
            due: None,
        };
        Some(focus)
    }

    pub fn on(&mut self, now: Ms, input: Input) -> Vec<Effect> {
        self.on_if(now, input, |_, _| true).effects
    }

    pub fn on_if(
        &mut self,
        now: Ms,
        input: Input,
        accept: impl FnOnce(&str, Reason) -> bool,
    ) -> Outcome {
        let State::Editing { base, draft, due } = &mut self.state else {
            return Outcome::default();
        };
        let mut result = Outcome::default();
        let reason = match input {
            Input::Type(text) => {
                *draft = text;
                *due = self
                    .pause
                    .filter(|_| draft != base)
                    .map(|pause| now.after(pause));
                result.effects.extend(due.map(Effect::Wake));
                return result;
            }
            Input::Tick => {
                if due.is_none_or(|due| now < due) {
                    return result;
                }
                *due = None;
                Some(Reason::Pause)
            }
            Input::Escape => None,
            Input::Return => Some(Reason::Return),
            Input::Tab => Some(Reason::Tab),
            Input::Commit => Some(Reason::Imperative),
            Input::Blur => match self.blur {
                Blur::Commit => Some(Reason::Blur),
                Blur::Cancel => None,
                Blur::Ignore => return result,
            },
        };
        if let Some(reason) = reason
            && draft != base
        {
            *due = None;
            if !accept(draft, reason) {
                if !matches!(reason, Reason::Blur | Reason::Pause) {
                    result.focus = Some(Focus::Input);
                }
                return result;
            }
            result.effects.push(Effect::Save(draft.clone()));
            if reason == Reason::Pause {
                base.clone_from(draft);
            }
        }
        if reason != Some(Reason::Pause) {
            self.state = State::Idle;
            result.finished = true;
            if input != Input::Blur {
                result.focus = Some(Focus::RestoreIfLost);
            }
        }
        result
    }

    pub fn editing(&self) -> bool {
        matches!(self.state, State::Editing { .. })
    }

    pub fn draft(&self) -> Option<&str> {
        match &self.state {
            State::Editing { draft, .. } => Some(draft),
            State::Idle => None,
        }
    }

    pub fn base(&self) -> Option<&str> {
        match &self.state {
            State::Editing { base, .. } => Some(base),
            State::Idle => None,
        }
    }

    pub fn due(&self) -> Option<Ms> {
        match self.state {
            State::Editing { due, .. } => due,
            State::Idle => None,
        }
    }
}

#[cfg(test)]
mod tests;
