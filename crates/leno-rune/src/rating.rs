//! Pick a score by pointing at stars. Keep a [`Rating`] in app state for what
//! the pointer previews, and the score next to it. Pass every [`Input`] to
//! [`Rating::on`], and save the score it returns.

use crate::slider::{key, narrow};
use leno::pattern::rating as pattern;
pub use leno::pattern::rating::{Change, Input, Key, Row, Scale, fill, value_text};
use rune::{Drag, El, KeyEvent, Phase, PointerEvent, Tx};

#[derive(Clone, Debug)]
pub struct Rating {
    key: String,
    /// Puts the first star at the right.
    pub rtl: bool,
    pub disabled: bool,
    inner: pattern::Rating,
}

impl Rating {
    pub fn new(key: impl Into<String>, scale: Scale) -> Self {
        Self {
            key: key.into(),
            rtl: false,
            disabled: false,
            inner: pattern::Rating::new(scale),
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn scale(&self) -> Scale {
        self.inner.scale()
    }

    /// Replace the scale. A different one ends a press and drops the preview.
    pub fn set_scale(&mut self, scale: Scale) {
        self.inner.set_scale(scale);
    }

    /// The score to draw: the one under the pointer, or else the saved one.
    /// [`fill`] says how much of each star it covers.
    pub fn shown(&self, value: Option<f32>) -> f32 {
        if self.disabled {
            return pattern::Rating::new(self.scale()).shown(value);
        }
        self.inner.shown(value)
    }

    /// The score under the pointer, such as to name it beside the stars. Nothing while
    /// they show the saved one.
    pub fn previewing(&self) -> Option<f32> {
        self.inner.previewing().filter(|_| !self.disabled)
    }

    /// Returns a score other than `value`, to save or ignore.
    pub fn on(&mut self, input: Input, value: Option<f32>, tx: &mut Tx) -> Option<Change> {
        if self.disabled {
            self.inner = pattern::Rating::new(self.scale());
            return None;
        }
        if matches!(input, Input::Down { .. }) {
            tx.focus(self.key.clone(), false);
        }
        self.inner.on(input, value)
    }
}

/// Bind the row of stars. They must share its width evenly, so put the space
/// between two stars inside them. Give the element an accessible name. `words`
/// say the saved score, such as [`value_text`].
pub fn control<S: 'static>(
    element: El,
    rating: &Rating,
    value: Option<f32>,
    words: impl Into<String>,
    send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
) -> El {
    let scale = rating.scale();
    let element = element
        .key(rating.key.clone())
        .role("slider")
        .focusable(true)
        .range_value(value.unwrap_or(0.0).into(), 0.0, scale.max().into())
        .range_step(scale.step().into())
        .a11y_value(words);
    if rating.disabled {
        return element.disabled(true);
    }
    let rtl = rating.rtl;
    let row = move |width, height| Row {
        bounds: [0.0, 0.0, width, height],
        rtl,
    };
    let clearable = scale.is_clearable();
    let (hover, leave, drag) = (send.clone(), send.clone(), send.clone());
    let (press, step, set) = (send.clone(), send.clone(), send);
    element
        .on_pointer_move_local(move |s: &mut S, p: PointerEvent, tx| {
            if !p.pressing {
                let (at, row) = ([p.x, p.y], row(p.w, p.h));
                hover(s, Input::Hover { at, row }, tx);
            }
        })
        .on_hover_change(move |s: &mut S, inside, tx| {
            if !inside {
                leave(s, Input::Leave, tx);
            }
        })
        .on_drag(move |s: &mut S, event: &mut Drag, tx| {
            let at = [event.x, event.y];
            let input = match event.phase {
                Phase::Down => Input::Down {
                    at,
                    row: row(event.w, event.h),
                },
                Phase::Move => Input::Move(at),
                Phase::Up if event.cancelled() => Input::Cancel,
                Phase::Up => Input::Up(at),
            };
            drag(s, input, tx);
        })
        .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| {
            let plain = event.mods == rune::Mods::default();
            let clears = matches!(event.key, rune::Key::Delete | rune::Key::Backspace);
            let input = if clears && plain && clearable {
                Some(Input::Clear)
            } else {
                key(event, rtl).map(Input::Key)
            };
            let Some(input) = input else {
                return false;
            };
            press(s, input, tx);
            true
        })
        .on_step(move |s: &mut S, by, tx| {
            let key = if by > 0 { Key::More } else { Key::Less };
            step(s, Input::Key(key), tx);
        })
        .on_set_value(move |s: &mut S, value, tx| set(s, Input::Set(narrow(value)), tx))
}
