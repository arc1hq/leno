//! Wheels of options, such as hours and minutes, where the one at the center is
//! selected. Keep a [`WheelPicker`] in app state for each wheel, bind it with
//! [`control`], and pass every [`Event`] to [`WheelPicker::on`]. Put wheels that
//! belong together in a [`group`].

use std::cell::{Cell, RefCell};

use leno::{
    Ms,
    behavior::{
        listbox::Focus,
        wheel_picker::{Input, Typed, WheelPicker as Wheel},
    },
};
use rune::{Direction, Drag, El, Key, KeyEvent, Live, Phase, Spring, Tx, WheelEvent, col, el};

pub use leno::behavior::wheel_picker::Nav;

use crate::listbox::{navigation, plain};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A press, by its distance from the center.
    Down(f32),
    Move(f32),
    Up,
    Cancel,
    Key(Nav),
    Type(char),
    /// Turn by whole options.
    Step(isize),
    /// Scroll by a distance, toward later options if positive.
    Scroll(f32),
    /// Pick an option by its index.
    Pick(usize),
}

/// One option to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub index: usize,
    pub label: &'a str,
    pub enabled: bool,
}

/// The state of one wheel.
#[derive(Clone, Debug)]
pub struct WheelPicker {
    id: String,
    labels: Vec<String>,
    off: Vec<usize>,
    wheel: RefCell<Wheel>,
    typed: Typed,
    disabled: bool,
    looping: bool,
    /// The height of a row, once drawn.
    row: Cell<f32>,
    /// The strip of rows moves by this.
    offset: Live<[f32; 2]>,
    /// A wheel that goes around counts its places from the first option again
    /// when it rests. The strip stays where it is, this many places further on.
    round: f32,
    committed: usize,
    /// A scroll that is not a whole row yet.
    rest: f32,
}

impl WheelPicker {
    /// A wheel with one option for each label. The ID must be unique in the
    /// window.
    pub fn new<L: Into<String>>(
        id: impl Into<String>,
        labels: impl IntoIterator<Item = L>,
        selected: usize,
    ) -> Self {
        let labels: Vec<String> = labels.into_iter().map(Into::into).collect();
        let wheel = Wheel::new(labels.len(), selected);
        Self {
            id: id.into(),
            committed: wheel.selected().unwrap_or_default(),
            wheel: RefCell::new(wheel),
            labels,
            off: Vec::new(),
            typed: Typed::default(),
            disabled: false,
            looping: false,
            row: Cell::new(0.0),
            offset: Live::new([0.0, 0.0]),
            round: 0.0,
            rest: 0.0,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The option at the center, or `None` without options. While a released
    /// wheel turns, this is where it will rest.
    pub fn selected(&self) -> Option<usize> {
        self.wheel.borrow().selected()
    }

    /// Turn to an option. This lets go of the wheel, so an app can refuse an
    /// option by setting the one from before.
    pub fn set_selected(&mut self, index: usize, tx: &Tx) {
        let now = Ms::secs(tx.clock());
        self.rest(now);
        let wheel = self.wheel.get_mut();
        wheel.on(Input::Cancel, now);
        wheel.set(index, now);
        self.committed = wheel.selected().unwrap_or_default();
        self.follow();
    }

    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// Replace the options, such as the days when the month changes. Returns the
    /// option it moved to if the selected one is gone.
    pub fn set_labels<L: Into<String>>(
        &mut self,
        labels: impl IntoIterator<Item = L>,
        tx: &Tx,
    ) -> Option<usize> {
        self.labels = labels.into_iter().map(Into::into).collect();
        self.update(tx)
    }

    /// Skip these options. They stay in view.
    pub fn set_disabled_options(&mut self, off: impl Into<Vec<usize>>, tx: &Tx) {
        self.off = off.into();
        self.update(tx);
    }

    fn update(&mut self, tx: &Tx) -> Option<usize> {
        let now = Ms::secs(tx.clock());
        self.rest(now);
        let off = &self.off;
        let wheel = self.wheel.get_mut();
        let moved = wheel.set_options(self.labels.len(), |index| !off.contains(&index), now);
        if moved.is_some() {
            self.committed = wheel.selected().unwrap_or_default();
        }
        self.follow();
        moved
    }

    /// Go around from the last option to the first. A wheel that shows all its
    /// options at once has ends.
    #[must_use]
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        let wheel = self.wheel.get_mut().clone().looping(looping);
        *self.wheel.get_mut() = wheel;
        self
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Disabling a wheel lets go of it.
    pub fn set_disabled(&mut self, disabled: bool, tx: &mut Tx) {
        if disabled {
            self.on(Event::Cancel, tx);
        }
        self.disabled = disabled;
    }

    pub fn is_dragging(&self) -> bool {
        self.wheel.borrow().dragging()
    }

    /// Without animation, a wheel jumps to its place. The default is `true`.
    pub fn set_animated(&self, animated: bool) {
        self.wheel.borrow_mut().set_animated(animated);
    }

    /// Returns true when a new option is committed, which is as soon as it is
    /// known where the wheel will rest. [`Self::selected`] follows a drag.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> bool {
        if self.disabled {
            return false;
        }
        let now = Ms::secs(tx.clock());
        let input = match event {
            Event::Down(at) => {
                tx.focus(self.id.clone(), false);
                Input::Down { at }
            }
            Event::Move(at) => Input::Move { at },
            Event::Up => Input::Up,
            Event::Cancel => Input::Cancel,
            Event::Key(nav) => Input::Key(nav),
            Event::Step(by) => Input::Step(by),
            Event::Pick(index) => Input::Pick(index),
            Event::Scroll(by) => match self.scrolled(by) {
                0 => return false,
                steps => Input::Step(steps),
            },
            Event::Type(c) => match self.find(c, now) {
                Some(index) => Input::Pick(index),
                None => return false,
            },
        };
        self.rest(now);
        let wheel = self.wheel.get_mut();
        wheel.on(input, now);
        self.follow();
        let wheel = self.wheel.get_mut();
        let selected = wheel.selected().unwrap_or_default();
        // A wheel that a hand stopped on its way keeps what it reported.
        let held = matches!(event, Event::Down(_) | Event::Move(_));
        !held && std::mem::replace(&mut self.committed, selected) != selected
    }

    fn scrolled(&mut self, by: f32) -> isize {
        let row = self.row.get();
        if row <= 0.0 || !by.is_finite() {
            return 0;
        }
        // A turn the other way starts over.
        let begun = if self.rest * by < 0.0 { 0.0 } else { self.rest };
        let rows = begun + by / row;
        self.rest = rows.fract();
        #[expect(clippy::cast_possible_truncation, reason = "at most 100 rows")]
        let steps = rows.trunc().clamp(-100.0, 100.0) as isize;
        steps
    }

    fn find(&mut self, c: char, now: Ms) -> Option<usize> {
        let wheel = self.wheel.get_mut();
        let labels: Vec<Option<&str>> = self
            .labels
            .iter()
            .enumerate()
            .map(|(at, label)| wheel.is_enabled(at).then_some(label.as_str()))
            .collect();
        self.typed.key(c, now, &labels, wheel.selected())
    }

    /// Note that a wheel has come to rest since the last event.
    fn rest(&mut self, now: Ms) {
        let wheel = self.wheel.get_mut();
        let Some(turn) = wheel.turn() else {
            return;
        };
        wheel.on(Input::Tick, now);
        if wheel.turn().is_none() {
            self.round += turn.to - wheel.position();
        }
    }

    /// Move the strip along with the wheel.
    fn follow(&mut self) {
        let row = self.row.get();
        let wheel = self.wheel.get_mut();
        let Some(turn) = wheel.turn() else {
            self.offset
                .snap([0.0, -(wheel.position() + self.round) * row]);
            return;
        };
        self.offset.set_with_velocity(
            [0.0, -(turn.to + self.round) * row],
            [0.0, -turn.speed * row],
        );
    }

    fn measure(&self, row: f32, rows: usize) {
        let mut wheel = self.wheel.borrow_mut();
        wheel.measure(row, rows);
        if self.row.replace(row).to_bits() != row.to_bits() {
            let to = wheel.turn().map_or(wheel.position(), |turn| turn.to);
            self.offset.snap([0.0, -(to + self.round) * row]);
        }
    }

    /// The rows from where the wheel is to where it will rest.
    fn strip(&self, height: f32, rows: usize, draw: impl Fn(Row) -> El) -> El {
        let wheel = self.wheel.borrow();
        let center = height * (real(rows) - 1.0) / 2.0;
        let response = wheel.turn().map(|turn| turn.response);
        let spring = response.and_then(|seconds| Spring::try_new(seconds, 0.0));
        let drawn = wheel.on_the_way().filter_map(|option| {
            let place = (wheel.position() + option.offset).round() + self.round;
            let row = Row {
                index: option.index,
                label: self.labels.get(option.index)?,
                enabled: !self.disabled && wheel.is_enabled(option.index),
            };
            Some(
                col()
                    .key(format!("{}-row-{place}", self.id))
                    .pin(Some(0.0), Some(center + place * height), Some(0.0), None)
                    .h(height)
                    .child(draw(row)),
            )
        });
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .live_offset(self.offset.smooth(spring.unwrap_or(Spring::NONE)))
            .instant_changes()
            .a11y_hidden()
            .children(drawn)
    }
}

fn real(rows: usize) -> f32 {
    f32::from(u16::try_from(rows).unwrap_or(u16::MAX))
}

/// Bind a wheel that shows `rows` options of this height, an odd number. Its
/// element gets that height. Give it the name of what it sets, such as “Hour”.
/// `row` draws one option, and `strip` styles the box around all of them, such
/// as with a fade.
///
/// Up and Down turn it by one option, Page Up and Page Down by almost what it
/// shows, Home and End go to the ends, and typing goes to an option.
pub fn control<S: 'static>(
    element: El,
    model: &WheelPicker,
    (height, rows): (f32, usize),
    strip: impl FnOnce(El) -> El,
    row: impl Fn(Row) -> El,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    model.measure(height, rows);
    let view = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_soft(0.0)
        .child(model.strip(height, rows, row));
    let element = element
        .key(model.id.clone())
        .h(height * real(rows))
        .role("spinbutton")
        .focusable(true)
        .child(strip(view));
    let Some(at) = model.selected() else {
        return element.disabled(true);
    };
    let last = model.labels.len().saturating_sub(1);
    let element = element
        .range_value(place(at), place(0), place(last))
        .range_step(1.0)
        .a11y_value(model.labels.get(at).map_or("", String::as_str));
    if model.disabled {
        return element.disabled(true);
    }
    let held = model.wheel.borrow().dragging();
    let (drag, wheel, key) = (send.clone(), send.clone(), send.clone());
    let (step, pick) = (send.clone(), send);
    let count = model.labels.len();
    element
        .touch_drags_at_once()
        .on_drag(move |s: &mut S, event: &mut Drag, tx| {
            let at = event.y - event.h / 2.0;
            let event = match event.phase {
                Phase::Down => Event::Down(at),
                Phase::Move => Event::Move(at),
                Phase::Up if event.cancelled() => Event::Cancel,
                Phase::Up => Event::Up,
            };
            drag(s, event, tx);
        })
        .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
            // Leave a scroll across the wheel to what is around it.
            if event.dy == 0.0 || event.dx.abs() > event.dy.abs() {
                return false;
            }
            let by = match event.ticks {
                Some(ticks) => -ticks * height,
                None => -event.dy,
            };
            wheel(s, Event::Scroll(by), tx);
            true
        })
        .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
            let Some(event) = self::key(event, held) else {
                return false;
            };
            key(s, event, tx);
            true
        })
        .on_step(move |s: &mut S, by, tx| {
            let by = isize::try_from(by).unwrap_or_default();
            step(s, Event::Step(by), tx);
        })
        .on_set_value(move |s: &mut S, value, tx| {
            let index = (0..count).find(|index| (place(*index) - value).abs() < 0.5);
            if let Some(index) = index {
                pick(s, Event::Pick(index), tx);
            }
        })
}

/// An option's place for assistive technology, which counts from one.
fn place(index: usize) -> f64 {
    f64::from(u32::try_from(index).unwrap_or(u32::MAX)) + 1.0
}

fn key(event: &KeyEvent, held: bool) -> Option<Event> {
    if event.key == Key::Escape {
        return held.then_some(Event::Cancel);
    }
    if let Some(nav) = navigation(event, Focus::Real) {
        return Some(Event::Key(nav));
    }
    let Key::Text(text) = &event.key else {
        return None;
    };
    let mut chars = text.chars();
    let c = chars.next().filter(|c| !c.is_control())?;
    (plain(event) && chars.next().is_none()).then_some(Event::Type(c))
}

/// Bind the element around wheels that belong together, such as hours and
/// minutes. Left and Right move between them in the order of `wheels`, mirrored
/// where the text runs from right to left. Give it a key and a name.
pub fn group<S: 'static>(element: El, wheels: &[&WheelPicker]) -> El {
    let ids: Vec<String> = wheels
        .iter()
        .filter(|wheel| !wheel.disabled && wheel.selected().is_some())
        .map(|wheel| wheel.id.clone())
        .collect();
    element
        .role("group")
        .on_key(move |_: &mut S, event: &KeyEvent, tx| {
            let right = event.key == Key::Right;
            if !(right || event.key == Key::Left) || event.mods.shift || !plain(event) {
                return false;
            }
            let later = right != (tx.key_direction() == Direction::Rtl);
            let at = ids.iter().position(|id| tx.focus_within(id));
            let next = at.and_then(|at| {
                if later {
                    at.checked_add(1)
                } else {
                    at.checked_sub(1)
                }
            });
            if let Some(id) = next.and_then(|at| ids.get(at)) {
                tx.focus(id.clone(), true);
            }
            at.is_some()
        })
}
