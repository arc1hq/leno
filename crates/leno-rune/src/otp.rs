//! A short code typed into slots. One text input holds the whole code, so
//! paste, input methods, autofill and screen readers meet a single field. Draw
//! the slots behind it and let [`Model::active`] choose which one looks focused.

use rune::{Autofill, El, InputMode, Key, KeyEvent, TextEdit, Tx, TxHandler};

pub use leno::pattern::otp::{Act, Code, Kind, Move, Outcome};

use crate::listbox::{self, modifiers};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Change(String),
    /// Every slot has just been filled. Follows the change that filled the last one.
    Complete(String),
    Focus(bool),
    Submit,
}

/// What a field takes. `masked` keeps the code out of the clipboard and
/// assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub length: usize,
    pub kind: Kind,
    pub masked: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            length: 6,
            kind: Kind::default(),
            masked: false,
        }
    }
}

impl Rules {
    fn code(self, value: &str) -> Code {
        let mut code = Code::new(self.length, self.kind);
        code.set(value);
        code
    }
}

/// The code so far and the slot that takes the next character.
#[derive(Clone, Debug)]
pub struct Model {
    value: String,
    edit: TextEdit,
    /// The slot under a tap that the editor takes first.
    tap: Option<usize>,
}

impl Default for Model {
    fn default() -> Self {
        Self::new("")
    }
}

impl Model {
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        let mut edit = TextEdit::new(value.as_str());
        edit.set_caret(value.len());
        Self {
            value,
            edit,
            tap: None,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub fn set(&mut self, value: impl Into<String>) {
        *self = Self {
            edit: std::mem::take(&mut self.edit),
            value: value.into(),
            tap: None,
        };
        self.edit.replace_text(self.value.as_str());
        self.edit.set_caret(self.value.len());
    }

    /// Characters the rules refuse are left out.
    pub fn code(&self, rules: Rules) -> Code {
        rules.code(&self.value)
    }

    /// The slot that takes the next character.
    pub fn active(&self, rules: Rules) -> usize {
        self.code(rules).land(self.at())
    }

    fn at(&self) -> usize {
        self.edit.range().0
    }

    fn apply(&mut self, index: usize, act: Act<'_>, rules: Rules) -> Outcome {
        let mut code = self.code(rules);
        let outcome = code.apply(index, act);
        self.show(&code, outcome.focus);
        outcome
    }

    /// Selecting the active character lets the editor replace it, whatever
    /// keyboard or input method types the next one.
    fn show(&mut self, code: &Code, at: usize) {
        self.value = code.value();
        if self.edit.text != self.value {
            self.edit.amend_text(self.value.as_str());
        }
        let to = at + usize::from(code.slot(at).is_some());
        self.edit.set_selection(at, to);
    }

    fn edited(&mut self, rules: Rules) -> Outcome {
        let mut code = self.code(rules);
        let old: Vec<char> = code.value().chars().collect();
        let new: Vec<char> = self.edit.text.chars().collect();
        let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let tail = old.iter().skip(head).rev();
        let tail = tail
            .zip(new.iter().skip(head).rev())
            .take_while(|(a, b)| a == b)
            .count();
        let typed: String = new
            .iter()
            .take(new.len() - tail)
            .skip(head)
            .copied()
            .collect();
        let was_full = code.complete();
        if old.len() - head - tail > 1 {
            let kept = old
                .iter()
                .take(head)
                .chain(old.iter().skip(old.len() - tail));
            code.set(&kept.collect::<String>());
        }
        let act = if typed.is_empty() && old.len() - head - tail != 1 {
            Act::Paste("")
        } else {
            Act::Edited(&typed)
        };
        let mut outcome = code.apply(head, act);
        outcome.changed = code.value() != self.value;
        outcome.complete = code.complete() && (!was_full || (outcome.changed && typed.len() > 1));
        self.show(&code, outcome.focus);
        outcome
    }
}

/// Bind a keyed `text_input` over [`Model::edit`] that covers the slots.
/// `slot` finds the slot under a horizontal offset, given the element's width.
pub fn control<S: 'static>(
    element: El,
    id: &str,
    rules: Rules,
    slot: impl Fn(f32, f32) -> usize + 'static,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let report = {
        let send = send.clone();
        move |s: &mut S, outcome: Outcome, value: String, tx: &mut Tx| {
            if outcome.changed {
                send(s, Event::Change(value.clone()), tx);
            }
            if outcome.complete {
                send(s, Event::Complete(value), tx);
            }
        }
    };
    let act = {
        let (get, report) = (get.clone(), report.clone());
        move |s: &mut S, index: Option<usize>, act: Act<'_>, tx: &mut Tx| {
            let model = get(s);
            let index = index.unwrap_or_else(|| model.at());
            let outcome = model.apply(index, act, rules);
            let value = model.value.clone();
            report(s, outcome, value, tx);
        }
    };
    let (edit, change, keys) = (get.clone(), get.clone(), get.clone());
    let (paste, press, tapped) = (act.clone(), get.clone(), get.clone());
    let enter = get;
    let focus = send.clone();
    let target = id.to_owned();
    let element = if rules.masked {
        element.secure()
    } else {
        element
    };
    element
        .key(id)
        .single_line()
        .autofill(Autofill::OneTimeCode)
        .input_mode(match rules.kind {
            Kind::Numeric => InputMode::Numeric,
            Kind::Alpha | Kind::Alphanumeric => InputMode::Text,
        })
        .on_edit(rune::edit_access(move |s: &mut S| {
            let edit = &mut edit(s).edit;
            edit.set_secure(rules.masked);
            edit
        }))
        .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, tx| {
            let model = change(s);
            if model.edit.is_composing() {
                return;
            }
            let outcome = model.edited(rules);
            let value = model.value.clone();
            report(s, outcome, value, tx);
        }))
        .on_input_paste(move |s: &mut S, content, tx| {
            paste(s, None, Act::Paste(content.text()), tx);
            true
        })
        .on_input_press(move |s: &mut S, at, tx| {
            let model = press(s);
            let code = model.code(rules);
            let point = at.pointer();
            let to = code.land(slot(point.x, point.w));
            if listbox::taps_again(&mut model.edit, at) {
                model.tap = (!model.edit.text.is_empty()).then_some(to);
                return false;
            }
            model.show(&code, to);
            tx.focus(&target, false);
            true
        })
        .chain_on_input_selection_handler(TxHandler::new(move |s: &mut S, _| {
            let model = tapped(s);
            if let Some(to) = model.tap.take() {
                let code = model.code(rules);
                model.show(&code, to);
            }
        }))
        .chain_on_focus_change(move |s: &mut S, inside, tx| {
            if inside {
                let model = enter(s);
                let code = model.code(rules);
                let to = code.land(model.at());
                model.show(&code, to);
            }
            focus(s, Event::Focus(inside), tx);
        })
        .chain_on_submit(move |s: &mut S, tx| send(s, Event::Submit, tx))
        .chain_on_input_key(move |s: &mut S, event, tx| {
            let model = keys(s);
            if model.edit.is_composing() {
                return false;
            }
            let (from, to) = model.edit.range();
            let Some(by) = key(event, to - from > 1) else {
                return false;
            };
            act(s, None, by, tx);
            true
        })
}

/// A code reads left to right in every language, so the arrow keys never swap.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to the editor"
)]
fn key(event: &KeyEvent, several: bool) -> Option<Act<'static>> {
    let mods = modifiers(event.mods);
    let whole = mods.command || mods.alt;
    match event.key {
        Key::Left | Key::Home if whole || event.key == Key::Home => Some(Act::Move(Move::First)),
        Key::Right | Key::End if whole || event.key == Key::End => Some(Act::Move(Move::End)),
        Key::Left => Some(Act::Move(Move::Back)),
        Key::Right => Some(Act::Move(Move::Forward)),
        Key::Up => Some(Act::Move(Move::First)),
        Key::Down => Some(Act::Move(Move::End)),
        Key::Backspace | Key::Delete if whole || several => Some(Act::EraseAll),
        Key::Backspace => Some(Act::Erase),
        Key::Delete => Some(Act::Delete),
        _ => None,
    }
}
