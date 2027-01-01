use leno::{
    Point, Rect,
    behavior::roving::{Arrow, Modifiers},
    pattern::canvas::Button,
};
use rune::{Drag, El, Key, LiveRegion, Mods, PointerButton, Tx, el};

/// Rune follows one press at a time, so every press has the same ID.
pub(crate) const ID: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Down(Button),
    Move,
    Up,
    /// The system took the pointer away.
    Cancel,
    Escape,
}

/// One step of a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gesture {
    pub phase: Phase,
    /// The pointer in the element's own points.
    pub at: Point,
    /// The pointer in the window, which a moving element does not change.
    pub window: Point,
    pub shift: bool,
    /// Shift, or the key that adds to a selection on this system.
    pub add: bool,
    pub alt: bool,
}

impl Gesture {
    pub fn read(drag: &Drag, tx: &Tx) -> Self {
        let phase = match drag.phase {
            rune::Phase::Down if tx.button() == PointerButton::Middle => {
                Phase::Down(Button::Middle)
            }
            rune::Phase::Down if drag.touch() => Phase::Down(Button::Touch),
            rune::Phase::Down => Phase::Down(Button::Primary),
            rune::Phase::Move => Phase::Move,
            rune::Phase::Up if drag.escaped() => Phase::Escape,
            rune::Phase::Up if drag.cancelled() => Phase::Cancel,
            rune::Phase::Up => Phase::Up,
        };
        let mods = tx.mods();
        Self {
            phase,
            at: [drag.x, drag.y],
            window: drag.window_point(),
            shift: mods.shift,
            add: mods.shift || mods.cmd,
            alt: mods.alt,
        }
    }
}

/// An empty element as large as the element `id` around it. Rune reports a size only when
/// it changes, so an element stays silent when the app replaces its model. This one is new,
/// and reports once.
pub(crate) fn cover(id: &str) -> El {
    el().key(format!("{id}-size"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .a11y_hidden()
}

/// Measures the surface `id` for a model without a size.
pub(crate) fn sizer<S: 'static>(
    id: &str,
    surface: Rect,
    send: impl Fn(&mut S, [f32; 2], &mut Tx) + 'static,
) -> Option<El> {
    (surface[2] <= 0.0 && surface[3] <= 0.0)
        .then(|| cover(id).on_layout_tx(move |s: &mut S, [_, _, w, h], tx| send(s, [w, h], tx)))
}

/// A change that people asked for. Apply it and call [`accept`](Self::accept),
/// or drop it to refuse.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Proposal<T> {
    change: T,
    words: Option<String>,
}

impl<T> Proposal<T> {
    pub(crate) fn new(change: T, words: Option<String>) -> Self {
        Self { change, words }
    }

    pub fn change(&self) -> &T {
        &self.change
    }

    /// Take the change and announce it.
    pub fn accept(self, tx: &mut Tx) -> T {
        if let Some(words) = self.words {
            say(words, tx);
        }
        self.change
    }
}

pub(crate) fn say(words: impl Into<String>, tx: &mut Tx) {
    tx.announce(words, LiveRegion::Polite);
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "every other Rune key is no arrow"
)]
pub(crate) fn arrow(key: &Key) -> Option<Arrow> {
    Some(match key {
        Key::Left => Arrow::Left,
        Key::Right => Arrow::Right,
        Key::Up => Arrow::Up,
        Key::Down => Arrow::Down,
        _ => return None,
    })
}

pub(crate) fn is_space(key: &Key) -> bool {
    matches!(key, Key::Text(text) if text == " ")
}

pub(crate) fn modifiers(mods: Mods) -> Modifiers {
    Modifiers {
        shift: mods.shift,
        command: mods.cmd || mods.ctrl || mods.logo,
        alt: mods.alt,
    }
}

/// An element key inside another. Slashes separate keys in a Rune path.
pub(crate) fn inner(id: &str, kind: &str, key: &str) -> String {
    format!("{id}-{kind}-{}", key.replace('~', "~0").replace('/', "~1"))
}

/// Undo the escapes of [`inner`].
pub(crate) fn plain(key: &str) -> String {
    key.replace("~1", "/").replace("~0", "~")
}

/// At most one decimal, for speech.
pub(crate) fn round(n: f32) -> f32 {
    (n * 10.0).round() / 10.0 + 0.0
}
