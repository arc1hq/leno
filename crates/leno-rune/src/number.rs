//! A field that holds a number people can type or step. Keep a [`Model`] in
//! application state and pass the same [`Number`] to it and to these bindings.

use std::time::Duration;

use leno::behavior::roving::Modifiers;
use rune::{Autofill, El, InputMode, Key, KeyEvent, Phase, TextEdit, Tx, TxHandler};

pub use leno::pattern::number::{Number, Step};

use crate::listbox::modifiers;

#[cfg(test)]
mod tests;

const DELAY: Duration = Duration::from_millis(500);
const INTERVAL: Duration = Duration::from_millis(60);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The settled value, once per change. Typing settles on Return and blur.
    Change(Option<f64>),
    Focus(bool),
    Submit,
}

/// The value and the text that is being typed.
#[derive(Clone, Debug)]
pub struct Model {
    edit: TextEdit,
    value: Option<f64>,
    accepted: String,
}

impl Model {
    /// Show `value` as `number` formats it.
    pub fn new(value: Option<f64>, number: Number) -> Self {
        let text = shown(value, number);
        Self {
            edit: TextEdit::new(text.as_str()),
            value,
            accepted: text,
        }
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    /// Replace the value and any text in progress.
    pub fn set(&mut self, value: Option<f64>, number: Number) {
        self.value = value;
        self.accepted = shown(value, number);
        self.edit.replace_text(self.accepted.as_str());
        self.edit.set_caret(self.accepted.len());
    }

    /// The value the field would keep if editing ended now.
    pub fn draft(&self, number: Number) -> Option<f64> {
        if self.edit.text == shown(self.value, number) {
            self.value
        } else {
            number.settle(&self.edit.text, self.value)
        }
    }

    fn filter(&mut self, number: Number) {
        if self.edit.is_composing() {
            return;
        }
        if number.allows(&self.edit.text) {
            self.accepted.clone_from(&self.edit.text);
        } else {
            self.edit.amend_text(self.accepted.as_str());
        }
    }

    fn settle(&mut self, to: Option<f64>, number: Number) -> Option<Event> {
        let changed = to.map(f64::to_bits) != self.value.map(f64::to_bits);
        if changed || self.edit.text != shown(to, number) {
            self.set(to, number);
        }
        changed.then_some(Event::Change(to))
    }

    fn step(&mut self, step: Step, number: Number) -> Option<Event> {
        let from = self.draft(number);
        let to = if number.can(from, step) {
            number.step_by(from, step)
        } else {
            from
        };
        self.settle(to, number)
    }
}

fn shown(value: Option<f64>, number: Number) -> String {
    value.map_or_else(String::new, |value| number.format(value))
}

/// Bind a keyed `text_input` over [`Model::edit`]. Arrow keys step, Shift with
/// an arrow key and the Page keys step a page.
pub fn control<S: 'static>(
    element: El,
    model: &Model,
    number: Number,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let edit = get.clone();
    let filter = get.clone();
    let step = {
        let (get, send) = (get.clone(), send.clone());
        move |s: &mut S, step, tx: &mut Tx| {
            if let Some(event) = get(s).step(step, number) {
                send(s, event, tx);
            }
        }
    };
    let keys = step.clone();
    let composing = get.clone();
    let settle = {
        let send = send.clone();
        move |s: &mut S, tx: &mut Tx| {
            let model = get(s);
            let to = model.draft(number);
            if let Some(event) = model.settle(to, number) {
                send(s, event, tx);
            }
        }
    };
    let leave = settle.clone();
    let focus = send.clone();
    let value = model.draft(number);
    element
        .single_line()
        .role("spinbutton")
        .autofill(Autofill::Off)
        .input_mode(InputMode::Decimal)
        .range_value(
            value.unwrap_or(f64::NAN),
            number.min().unwrap_or(f64::NEG_INFINITY),
            number.max().unwrap_or(f64::INFINITY),
        )
        .range_step(number.increment())
        .a11y_value(model.edit.text.as_str())
        .on_edit(rune::edit_access(move |s: &mut S| &mut edit(s).edit))
        .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, _| {
            filter(s).filter(number);
        }))
        .chain_on_focus_change(move |s: &mut S, inside, tx| {
            if !inside {
                leave(s, tx);
            }
            focus(s, Event::Focus(inside), tx);
        })
        .chain_on_submit(move |s: &mut S, tx| {
            settle(s, tx);
            send(s, Event::Submit, tx);
        })
        .chain_on_input_key(move |s: &mut S, event, tx| {
            if composing(s).edit.is_composing() {
                return false;
            }
            let Some(by) = key(event) else {
                return false;
            };
            keys(s, by, tx);
            true
        })
        .on_step(move |s: &mut S, by, tx| {
            let paged = by.unsigned_abs() > 1;
            step(
                s,
                match (by > 0, paged) {
                    (true, false) => Step::Up,
                    (true, true) => Step::PageUp,
                    (false, false) => Step::Down,
                    (false, true) => Step::PageDown,
                },
                tx,
            );
        })
}

/// A button that steps once when pressed and repeats while held. It stays out
/// of the Tab order and leaves focus where it is.
pub fn stepper<S: 'static>(
    element: El,
    step: Step,
    model: &Model,
    number: Number,
    get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let element = element
        .role("button")
        .focusable(false)
        .preserve_focus_on_press(true);
    if !number.can(model.draft(number), step) {
        return element.disabled(true);
    }
    let take = {
        move |s: &mut S, tx: &mut Tx| {
            if let Some(event) = get(s).step(step, number) {
                send(s, event, tx);
            }
        }
    };
    let press = take.clone();
    element
        .on_drag(move |s: &mut S, drag, tx| match drag.phase {
            Phase::Down => {
                take(s, tx);
                tx.drag_repeat_after(DELAY);
            }
            Phase::Move if tx.drag_repeat() => {
                take(s, tx);
                tx.drag_repeat_after(INTERVAL);
            }
            Phase::Move | Phase::Up => {}
        })
        .on_press(move |s: &mut S, tx: &mut Tx| {
            // The pointer already stepped on the way down.
            if tx.press_point().is_none() {
                press(s, tx);
            }
        })
        .focusable(false)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to the editor"
)]
fn key(event: &KeyEvent) -> Option<Step> {
    let Modifiers {
        shift,
        command,
        alt,
    } = modifiers(event.mods);
    if command || alt {
        return None;
    }
    match event.key {
        Key::Up if shift => Some(Step::PageUp),
        Key::Down if shift => Some(Step::PageDown),
        Key::Up => Some(Step::Up),
        Key::Down => Some(Step::Down),
        Key::PageUp => Some(Step::PageUp),
        Key::PageDown => Some(Step::PageDown),
        _ => None,
    }
}
