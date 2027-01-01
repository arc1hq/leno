//! A date, a time or both, typed one part at a time. Each part is a spin button
//! inside one group. Keep a [`Model`] in application state. In the view make a
//! [`DateField`], draw [`Model::pieces`], and bind each part, the group and the
//! box around it. An invisible editor over each part takes text from every
//! keyboard, input method and the clipboard.

use std::{cell::Cell, rc::Rc, time::Duration};

use leno::{
    Status,
    behavior::roving::{self, Arrow},
    pattern::date_field::{self as core, Input, Outcome},
};
use rune::{Autofill, ClipboardContent, Color, El, InputCause, InputMode, Key, KeyEvent};
use rune::{TextEdit, TextStyle, Tx, TxHandler, row, text_input};

pub use leno::pattern::date_field::{Format, Part, Piece, Problem, Rules, Segment, Value, Way};
pub use leno::util::date::{Date, DateTime, ENGLISH, Names, Time};

use crate::listbox::{self, modifiers};

#[cfg(test)]
mod tests;

/// Follows the text in every editor, unseen. Without it a 1 typed over a 1 would
/// not count as a change, and 11 could not be typed.
const MARK: char = '\u{200b}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The new value. To refuse it, [`Model::set`] the old one.
    Change(Option<Value>),
    /// Focus entered or left the field. It stays quiet between two parts.
    Focus(bool),
    /// Return was pressed. It follows the change it settled.
    Submit,
}

/// The parts of one field and the one that keys go to.
#[derive(Clone, Debug)]
pub struct Model {
    field: core::DateField,
    /// What each part holds, always selected as a whole, so that any keyboard
    /// replaces it.
    edits: [TextEdit; 7],
    inside: bool,
    /// A field that is being corrected keeps its error, and one that is being
    /// filled in has none yet.
    revealed: bool,
}

impl Model {
    pub fn new(format: Format, value: Option<Value>) -> Self {
        let mut model = Self {
            field: core::DateField::new(format, value),
            edits: std::array::from_fn(|_| TextEdit::new("")),
            inside: false,
            revealed: true,
        };
        model.show(&ENGLISH);
        model
    }

    /// Nothing while a part is empty. A part that may take another digit holds
    /// its change back until the next key settles it.
    pub fn value(&self) -> Option<Value> {
        self.field.value()
    }

    /// Replace the value and any text in progress.
    pub fn set(&mut self, value: Option<Value>) {
        let next = core::DateField::new(self.format().clone(), value);
        let same = next.value() == self.value() && next.text(&ENGLISH) == self.field.text(&ENGLISH);
        if !same {
            let active = self.field.active();
            self.field = next;
            self.field.activate(active);
            self.revealed = true;
        }
        for edit in &mut self.edits {
            edit.cancel_composition();
        }
        self.show(&ENGLISH);
    }

    pub fn format(&self) -> &Format {
        self.field.format()
    }

    /// Change the format and keep the value as far as it fits.
    pub fn set_format(&mut self, format: Format) {
        self.field.set_format(format);
        self.show(&ENGLISH);
    }

    /// Whether no part holds anything.
    pub fn is_empty(&self) -> bool {
        self.field.is_empty() && self.marked().is_none()
    }

    /// Whether focus is on one of the parts.
    pub fn is_focused(&self) -> bool {
        self.inside
    }

    /// Why the value is not valid, once it is time to say so: after focus left
    /// the field or Return was pressed, and from then on until it is right. A paste
    /// that was no date or time says so at once.
    pub fn problem(&self, rules: &Rules) -> Option<Problem> {
        let problem = self.field.problem(rules)?;
        let shown = self.revealed || problem == Problem::Unreadable;
        (shown && rules.status == Status::Enabled).then_some(problem)
    }

    /// The parts and the text between them, to draw in this order. A part is
    /// active only while it has focus.
    pub fn pieces(&self, names: &Names) -> Vec<Piece> {
        let mut pieces = self.field.pieces(names);
        for piece in &mut pieces {
            if let Piece::Segment(segment) = piece {
                if segment.active
                    && let Some(marked) = self.marked()
                {
                    marked.clone_into(&mut segment.text);
                    segment.empty = false;
                }
                segment.active &= self.inside;
            }
        }
        pieces
    }

    /// Text an input method is still composing for the active part.
    fn marked(&self) -> Option<&str> {
        let edit = self.edits.get(self.field.active() as usize)?;
        let (text, _) = edit.preedit()?;
        (!text.is_empty()).then_some(text)
    }

    fn edit(&self, part: Part) -> Option<&TextEdit> {
        self.edits.get(part as usize)
    }

    /// Put into each editor what its part holds.
    fn show(&mut self, names: &Names) {
        for piece in self.field.pieces(names) {
            let Piece::Segment(segment) = piece else {
                continue;
            };
            let edit = self.edits.get_mut(segment.part as usize);
            let Some(edit) = edit.filter(|edit| !edit.is_composing()) else {
                continue;
            };
            let text = if segment.empty {
                String::new()
            } else {
                format!("{}{MARK}", segment.text)
            };
            if edit.text != text {
                edit.replace_text(text.as_str());
            }
            // A screen reader takes the value of a text field from what it
            // displays, so "November" stands in for 11.
            let spoken = (!segment.empty).then_some(segment.value_text);
            edit.set_replacements(spoken.map(|spoken| (0..text.len(), spoken)));
            edit.set_selection(0, text.len());
        }
    }

    fn on(&mut self, input: Input<'_>, rules: &Rules) -> Outcome {
        // A refused paste shows by itself, and says nothing about the value.
        let invalid = |field: &core::DateField| {
            let problem = field.problem(rules);
            problem.is_some_and(|problem| problem != Problem::Unreadable)
        };
        let wrong = invalid(&self.field);
        let outcome = self.field.on(input, rules);
        self.revealed = match input {
            Input::Blur | Input::Commit => true,
            Input::Key(_)
            | Input::Type(_)
            | Input::Backspace
            | Input::Delete
            | Input::Clear
            | Input::Paste(_)
            | Input::Focus(_)
            | Input::Enter(_) => self.revealed && wrong && invalid(&self.field),
        };
        self.show(rules.words());
        outcome
    }
}

type Get<S> = Rc<dyn Fn(&mut S) -> &mut Model>;
type Send<S> = Rc<dyn Fn(&mut S, Event, &mut Tx)>;

/// The key of the editor of one part, such as `due-month`.
pub fn key(id: &str, part: Part) -> String {
    let part = match part {
        Part::Year => "year",
        Part::Month => "month",
        Part::Day => "day",
        Part::Hour => "hour",
        Part::Minute => "minute",
        Part::Second => "second",
        Part::Period => "period",
    };
    format!("{id}-{part}")
}

/// Binds the elements of one field in one render.
pub struct DateField<S> {
    id: String,
    rules: Rules,
    get: Get<S>,
    send: Send<S>,
    before: Option<Rc<Self>>,
    after: Option<Rc<Self>>,
}

impl<S> Clone for DateField<S> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            rules: self.rules.clone(),
            get: self.get.clone(),
            send: self.send.clone(),
            before: self.before.clone(),
            after: self.after.clone(),
        }
    }
}

impl<S: 'static> DateField<S> {
    /// `id` is the key of the group. Focus it to focus the first part. `get`
    /// must return the model that the view draws.
    pub fn new(
        id: impl Into<String>,
        rules: Rules,
        get: impl Fn(&mut S) -> &mut Model + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            rules,
            get: Rc::new(get),
            send: Rc::new(send),
            before: None,
            after: None,
        }
    }

    /// Let a start and an end read as one control: typing, arrows and Backspace
    /// go from one to the other, and a pasted range fills both.
    pub fn pair(start: &mut Self, end: &mut Self) {
        let after = Rc::new(end.clone());
        end.before = Some(Rc::new(start.clone()));
        start.after = Some(after);
    }

    fn enter(&self, s: &mut S, way: Way, tx: &mut Tx) {
        if self.rules.status != Status::Disabled {
            let model = (self.get)(s);
            model.on(Input::Enter(way), &self.rules);
            tx.focus(key(&self.id, model.field.active()), false);
        }
    }

    /// Paste a date, or both dates of a range into a start and an end.
    fn paste(&self, s: &mut S, text: &str, tx: &mut Tx) {
        let beside = self.before.as_ref().or(self.after.as_ref());
        let open = |field: &Self| field.rules.status == Status::Enabled;
        let beside = beside.filter(|beside| open(self) && open(beside));
        let ends = beside.and_then(|beside| {
            let format = (self.get)(s).format();
            let ends = format.read_range(text, self.rules.words(), self.rules.today)?;
            Some((beside, ends))
        });
        let Some((beside, (start, end))) = ends else {
            self.act(s, Input::Paste(text), tx);
            return;
        };
        let (own, other) = if self.before.is_some() {
            (end, start)
        } else {
            (start, end)
        };
        beside.run(s, Input::Paste(&other.to_string()), tx);
        // Nobody is in that field, so it may say what is wrong.
        beside.run(s, Input::Blur, tx);
        self.act(s, Input::Paste(&own.to_string()), tx);
    }

    fn run(&self, s: &mut S, input: Input<'_>, tx: &mut Tx) -> Outcome {
        let model = (self.get)(s);
        let outcome = model.on(input, &self.rules);
        let value = model.value();
        if outcome.changed {
            (self.send)(s, Event::Change(value), tx);
        }
        outcome
    }

    /// Run an input and move focus along with it.
    fn act(&self, s: &mut S, input: Input<'_>, tx: &mut Tx) -> bool {
        let outcome = self.run(s, input, tx);
        self.follow(s, outcome, tx);
        outcome.handled
    }

    fn follow(&self, s: &mut S, outcome: Outcome, tx: &mut Tx) {
        let beside = outcome.leave.and_then(|way| {
            let beside = match way {
                Way::Back => self.before.as_ref(),
                Way::Ahead => self.after.as_ref(),
            };
            Some((way, beside?))
        });
        if let Some((way, beside)) = beside {
            beside.enter(s, way, tx);
        } else if let Some(part) = outcome.focus {
            tx.focus(key(&self.id, part), false);
        }
    }

    /// The group around the parts. Give it an accessible name.
    pub fn control(&self, element: El) -> El {
        let this = self.clone();
        element
            .key(self.id.clone())
            .role("group")
            .chain_on_focus_within_change(move |s: &mut S, inside, tx| {
                (this.get)(s).inside = inside;
                if !inside {
                    this.act(s, Input::Blur, tx);
                }
                (this.send)(s, Event::Focus(inside), tx);
            })
    }

    /// Bind the face of one part, which assistive technology does not see. The
    /// text inside is yours to draw, and [`Segment::widest`] tells how much
    /// room to keep for it. `font` is only for the place of the caret that an
    /// input method asks for.
    pub fn segment(&self, model: &Model, segment: &Segment, font: TextStyle, face: El) -> El {
        let part = segment.part;
        let Some(edit) = model.edit(part) else {
            return face;
        };
        let clear = Color::TRANSPARENT;
        let numeric = part != Part::Period;
        let editor = text_input(edit, font)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .color(clear)
            .caret_color(clear)
            .selection_color(clear)
            .key(key(&self.id, part))
            .role("spinbutton")
            .label(segment.name.as_str())
            .range_value(
                segment.value.map_or(f64::NAN, f64::from),
                f64::from(segment.min),
                f64::from(segment.max),
            )
            .range_step(1.0)
            .a11y_value(segment.value_text.as_str())
            .description(if segment.empty {
                segment.value_text.as_str()
            } else {
                ""
            })
            .single_line()
            .autofill(Autofill::Off)
            .input_mode(if numeric {
                InputMode::Numeric
            } else {
                InputMode::Text
            })
            .drag_selection(false)
            .accepts_text_drop(false)
            .disabled(self.rules.status == Status::Disabled)
            .read_only(!matches!(
                self.rules.status,
                Status::Enabled | Status::Disabled
            ));
        row()
            .child(face.a11y_hidden())
            .child(self.edits(part, editor))
    }

    fn edits(&self, part: Part, editor: El) -> El {
        // A model has an editor for every part.
        let model = self.get.clone();
        let (change, paste, copy) = (self.clone(), self.clone(), self.clone());
        let (press, select, focus) = (self.clone(), self.clone(), self.clone());
        let (submit, keys, step) = (self.clone(), self.clone(), self.clone());
        editor
            .on_edit(rune::edit_access(move |s: &mut S| {
                let [year, month, day, hour, minute, second, period] = &mut model(s).edits;
                match part {
                    Part::Year => year,
                    Part::Month => month,
                    Part::Day => day,
                    Part::Hour => hour,
                    Part::Minute => minute,
                    Part::Second => second,
                    Part::Period => period,
                }
            }))
            .chain_on_input_change_handler(TxHandler::new(move |s: &mut S, tx| {
                change.edited(s, part, tx);
            }))
            .on_input_paste(move |s: &mut S, content, tx| {
                paste.paste(s, content.text(), tx);
                true
            })
            .on_input_copy(move |s: &mut S, _, _| {
                let text = (copy.get)(s).field.text(copy.rules.words());
                text.map(ClipboardContent::new)
            })
            .on_input_press(move |s: &mut S, at, tx| {
                let edit = (press.get)(s).edits.get_mut(part as usize);
                // A second tap brings back an on-screen keyboard.
                if edit.is_some_and(|edit| listbox::taps_again(edit, at)) {
                    return false;
                }
                tx.focus(key(&press.id, part), false);
                true
            })
            .chain_on_input_selection_handler(TxHandler::new(move |s: &mut S, _| {
                (select.get)(s).show(select.rules.words());
            }))
            .chain_on_focus_change(move |s: &mut S, inside, tx| {
                if inside {
                    let part_key = key(&focus.id, part);
                    let first = (focus.get)(s).format().parts().next();
                    if focus.before.is_none() && first == Some(part) {
                        // All the way, with the padding before it.
                        tx.scroll_to_x(part_key, 0.0);
                    } else {
                        tx.scroll_into_view(part_key);
                    }
                    focus.act(s, Input::Focus(part), tx);
                }
            })
            .chain_on_submit(move |s: &mut S, tx| {
                submit.act(s, Input::Commit, tx);
                (submit.send)(s, Event::Submit, tx);
            })
            .chain_on_input_key(move |s: &mut S, event, tx| {
                let model = (keys.get)(s);
                if model.edit(part).is_some_and(TextEdit::is_composing) {
                    return false;
                }
                let rtl = model.format().is_rtl();
                pressed(event, rtl).is_some_and(|input| keys.act(s, input, tx))
            })
            .on_step(move |s: &mut S, by, tx| {
                let paged = by.unsigned_abs() > 1;
                let to = match (by > 0, paged) {
                    (true, false) => roving::Key::Arrow(Arrow::Up),
                    (true, true) => roving::Key::PageUp,
                    (false, false) => roving::Key::Arrow(Arrow::Down),
                    (false, true) => roving::Key::PageDown,
                };
                step.act(s, Input::Focus(part), tx);
                step.act(s, Input::Key(roving::KeyEvent::new(to)), tx);
            })
    }

    /// The editor of a part took text or lost it.
    fn edited(&self, s: &mut S, part: Part, tx: &mut Tx) {
        let model = (self.get)(s);
        let Some(edit) = model.edit(part).filter(|edit| !edit.is_composing()) else {
            return;
        };
        let text = edit.text.replace(MARK, "");
        let input = match tx.input_cause() {
            // The paste handler has read it.
            Some(InputCause::Paste) => return,
            Some(InputCause::Cut) => Input::Clear,
            _ if text.is_empty() => Input::Backspace,
            _ => Input::Type(&text),
        };
        let outcome = self.run(s, input, tx);
        if tx.input_cause() != Some(InputCause::ImeCommit) {
            self.follow(s, outcome, tx);
            return;
        }
        // Focus that goes elsewhere ends a composition first and moves right
        // after. A read from within a read comes a frame later, when it is clear
        // whether focus is still here to be moved on.
        let (this, id) = (self.clone(), self.id.clone());
        tx.wake_after(Duration::ZERO);
        tx.read_layout(self.id.clone(), move |_: &mut S, _, tx| {
            tx.read_layout(id, move |s: &mut S, _, tx| {
                let edit = (this.get)(s).edit(part);
                if edit.is_some_and(|edit| edit.focused) {
                    this.follow(s, outcome, tx);
                }
            });
        });
    }

    /// Bind the box around one field, or around a start and an end. A press
    /// lands on the nearest part, also in the padding and between two parts. A box
    /// too narrow for its parts scrolls to the one with focus.
    pub fn beside(fields: &[&Self], models: &[&Model], element: El) -> El {
        let parts = fields.iter().zip(models).flat_map(|(field, model)| {
            let usable = field.rules.status != Status::Disabled;
            let parts = model.format().parts().filter(move |_| usable);
            parts.map(|part| key(&field.id, part))
        });
        let parts: Rc<[String]> = parts.collect();
        let Some(first) = parts.first().cloned() else {
            return element.clip_x();
        };
        element
            .scroll_x()
            .chain_on_focus_within_change(move |_: &mut S, inside, tx| {
                if !inside {
                    tx.scroll_to_x(first.clone(), 0.0);
                }
            })
            .cursor(rune::Cursor::Text)
            .preserve_focus_on_press(true)
            .on_background_press(move |_: &mut S, tx: &mut Tx| {
                let Some(point) = tx.press_point().map(|at| at.window()) else {
                    return;
                };
                let near: Rc<Cell<Option<(f32, usize)>>> = Rc::default();
                for (at, part) in parts.iter().enumerate() {
                    let (near, parts) = (near.clone(), parts.clone());
                    tx.read_layout(part.clone(), move |_: &mut S, rect, tx| {
                        if let Some([left, top, width, height]) = rect {
                            let x = (left - point.x).max(point.x - left - width).max(0.0);
                            let y = (top - point.y).max(point.y - top - height).max(0.0);
                            if near.get().is_none_or(|(far, _)| x + y < far) {
                                near.set(Some((x + y, at)));
                            }
                        }
                        let nearest = near.get().filter(|_| at + 1 == parts.len());
                        if let Some(part) = nearest.and_then(|(_, at)| parts.get(at)) {
                            tx.focus(part.clone(), false);
                        }
                    });
                }
            })
    }

    /// A button that empties every part of one field, or of a start and an end,
    /// and gives focus to the first one. Render it only for a filled field that
    /// takes edits.
    pub fn clear(fields: &[&Self], element: El) -> El {
        let fields: Vec<Self> = fields.iter().copied().cloned().collect();
        crate::button::button(
            element.preserve_focus_on_press(true),
            move |s: &mut S, tx| {
                for field in &fields {
                    field.run(s, Input::Clear, tx);
                }
                if let Some(first) = fields.first() {
                    first.enter(s, Way::Ahead, tx);
                }
            },
        )
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to the editor"
)]
fn pressed(event: &KeyEvent, rtl: bool) -> Option<Input<'static>> {
    let modifiers = modifiers(event.mods);
    let whole = modifiers.command || modifiers.alt;
    let key = match event.key {
        Key::Left => roving::Key::Arrow(Arrow::Left),
        Key::Right => roving::Key::Arrow(Arrow::Right),
        Key::Up => roving::Key::Arrow(Arrow::Up),
        Key::Down => roving::Key::Arrow(Arrow::Down),
        Key::Home => roving::Key::Home,
        Key::End => roving::Key::End,
        Key::PageUp => roving::Key::PageUp,
        Key::PageDown => roving::Key::PageDown,
        Key::Backspace | Key::Delete if whole => return Some(Input::Clear),
        Key::Backspace => return Some(Input::Backspace),
        Key::Delete => return Some(Input::Delete),
        _ => return None,
    };
    Some(Input::Key(roving::KeyEvent {
        modifiers,
        rtl,
        ..roving::KeyEvent::new(key)
    }))
}
