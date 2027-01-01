//! A box that people draw over a surface to select what it touches. Keep a
//! [`Model`] in the state, bind the surface with [`surface`], and draw
//! [`Model::rect`]. Give people another way to select with the keyboard, such
//! as a [`listbox`](crate::listbox).

use leno::{
    Rect,
    behavior::lasso::{Effect, Input, Lasso},
    pattern::canvas::Button,
};
use rune::{Drag, El, Tx};

use crate::gesture::{self, Gesture, Phase, Proposal, say};

/// What the surface reports. Pass it to [`Model::on`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event(Gesture);

/// The box of one surface.
#[derive(Clone, Debug, Default)]
pub struct Model(Lasso<String>);

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// The box being drawn, relative to the surface.
    pub fn rect(&self) -> Option<Rect> {
        self.0.draft().map(|draft| draft.rect)
    }

    /// What the box would select, or `None` when there is no box.
    pub fn touches(&self, key: &str) -> Option<bool> {
        let draft = self.0.draft()?;
        Some(draft.keys.iter().any(|at| at == key))
    }

    /// Apply an event. Each item is a key and its rectangle relative to the
    /// surface, and takes its own presses. Shift, or Command on a Mac and
    /// Control elsewhere, adds to `selected`. Returns the new selection.
    pub fn on(
        &mut self,
        event: Event,
        items: &[(String, Rect)],
        selected: &[String],
        tx: &mut Tx,
    ) -> Option<Proposal<Vec<String>>> {
        tx.instant();
        let Gesture { phase, at, add, .. } = event.0;
        let pointer = gesture::ID;
        let input = match phase {
            Phase::Down(Button::Primary) => {
                let over = |(_, rect): &(String, Rect)| {
                    (0..2).all(|i| at[i] >= rect[i] && at[i] < rect[i] + rect[i + 2])
                };
                if !items.iter().any(over) {
                    let items = items.iter().cloned();
                    self.0.begin(pointer, [0.0; 2], at, items, selected, add);
                }
                return None;
            }
            Phase::Down(Button::Middle | Button::Touch) => return None,
            Phase::Move => Input::Move { pointer, at },
            Phase::Up => Input::Up(pointer),
            Phase::Cancel => Input::Cancel(pointer),
            Phase::Escape => Input::Escape,
        };
        let keys = match self.0.on(input) {
            Effect::Select(keys) => keys,
            Effect::Click if !add && !selected.is_empty() => Vec::new(),
            Effect::Cancelled if phase == Phase::Escape => {
                say("Cancelled.", tx);
                return None;
            }
            Effect::Click
            | Effect::Pass
            | Effect::Capture(_)
            | Effect::Drawing
            | Effect::Cancelled
            | Effect::Rejected => return None,
        };
        let words = match keys.len() {
            0 => "Nothing selected.".to_owned(),
            count => format!("{count} selected."),
        };
        Some(Proposal::new(keys, Some(words)))
    }
}

/// Bind the surface. Elements on it that take presses keep them.
pub fn surface<S: 'static>(element: El, send: impl Fn(&mut S, Event, &mut Tx) + 'static) -> El {
    element.on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
        let gesture = Gesture::read(drag, tx);
        send(s, Event(gesture), tx);
    })
}
