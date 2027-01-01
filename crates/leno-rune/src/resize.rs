//! A box that people resize by its edges and corners, or move. Keep a [`Model`]
//! in the state for each box, draw the box at [`Model::rect`], and bind each
//! handle with [`Area::handle`].

use std::rc::Rc;

use leno::{
    Rect,
    behavior::{
        resize::{self as core, Resize},
        roving::{Key as Pressed, KeyEvent as Event_},
    },
    pattern::canvas::Button,
};
use rune::{Drag, El, Key, KeyEvent, Tx};

pub use leno::behavior::{
    movement::Grid,
    resize::{Cursor, Handle, Limits},
};

use crate::gesture::{Gesture, Phase, Proposal, arrow, modifiers, round, say};

pub type Change = core::Change<()>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    /// The step to snap to, the step with Shift, and the zoom as its scale.
    pub grid: Grid,
    /// The smallest and largest size, a box to stay in, and a fixed ratio. Shift
    /// keeps the ratio of the box for one drag.
    pub limits: Limits,
    pub disabled: bool,
}

/// What a handle reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    area: Area,
    handle: Handle,
    input: Input,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Press(Gesture),
    Key(Event_),
}

/// The drag of one box.
#[derive(Clone, Debug, Default)]
pub struct Model(Resize<()>);

pub(crate) fn style(cursor: Cursor) -> rune::Cursor {
    match cursor {
        Cursor::Vertical => rune::Cursor::ResizeNs,
        Cursor::Horizontal => rune::Cursor::ResizeEw,
        Cursor::NorthEastSouthWest => rune::Cursor::ResizeNesw,
        Cursor::NorthWestSouthEast => rune::Cursor::ResizeNwse,
        Cursor::Move => rune::Cursor::Grab,
    }
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where a box at `rect` shows now, with a drag applied.
    pub fn rect(&self, rect: Rect) -> Rect {
        self.0.shown(&(), Some(rect)).unwrap_or(rect)
    }

    /// The handle that a pointer drags.
    pub fn dragging(&self) -> Option<Handle> {
        self.0.draft().map(|draft| draft.handle)
    }

    /// Apply an event to a box that is at `rect`. Returns where it should go.
    pub fn on(&mut self, event: Event, rect: Rect, tx: &mut Tx) -> Option<Proposal<Change>> {
        tx.instant();
        let Event {
            area: Area { name, options, .. },
            handle,
            input,
        } = event;
        self.0.grid = options.grid;
        self.0.limits = options.limits;
        self.0.disabled = options.disabled;
        let change = match input {
            Input::Key(_) if self.0.active() => None,
            Input::Key(key) => self.0.key((), rect, handle, key),
            Input::Press(gesture) => match gesture.phase {
                Phase::Down(Button::Middle) => None,
                Phase::Down(Button::Primary | Button::Touch) => {
                    self.0.begin((), rect, handle, gesture.window);
                    None
                }
                Phase::Move => {
                    if self.0.update(gesture.window, gesture.shift) {
                        self.0.settle();
                    }
                    None
                }
                Phase::Up => self.0.finish(),
                Phase::Cancel => {
                    self.0.cancel();
                    None
                }
                Phase::Escape => {
                    if self.0.draft().is_some() {
                        say("Cancelled.", tx);
                    }
                    self.0.cancel();
                    None
                }
            },
        }?;
        let words = change.message(&name);
        Some(Proposal::new(change, Some(words)))
    }
}

/// The name and options of one box, shared by its handles.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    id: Rc<str>,
    name: Rc<str>,
    options: Options,
}

impl Area {
    pub fn new(id: &str, name: &str, options: Options) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            options,
        }
    }

    pub fn handle_key(&self, handle: Handle) -> String {
        let side = match handle {
            Handle::North => "n",
            Handle::East => "e",
            Handle::South => "s",
            Handle::West => "w",
            Handle::NorthEast => "ne",
            Handle::NorthWest => "nw",
            Handle::SouthEast => "se",
            Handle::SouthWest => "sw",
            Handle::Move => "box",
        };
        format!("{}-{side}", self.id)
    }

    /// Bind a handle of the box that shows at `rect`. Place it over
    /// [`Handle::area`]. [`Handle::Move`] binds the box itself, which the arrow
    /// keys then move.
    pub fn handle<S: 'static>(
        &self,
        element: El,
        handle: Handle,
        rect: Rect,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [x, y, w, h] = rect.map(round);
        let own = self.handle_key(handle);
        let element = element.key(own.clone());
        let element = if handle == Handle::Move {
            element
                .role("group")
                .label(&*self.name)
                .a11y_value(format!("{x}, {y}, {w} by {h}"))
        } else {
            element
                .role("group")
                .role_description("resize handle")
                .label(handle.label())
                .a11y_value(format!("{w} by {h}"))
        };
        if self.options.disabled {
            return element.disabled(true);
        }
        let area = self.clone();
        let event = move |input| Event {
            area: area.clone(),
            handle,
            input,
        };
        let (press, pressed, target) = (send.clone(), event.clone(), own.clone());
        let held = model.dragging() == Some(Handle::Move);
        element
            .focusable(true)
            .cursor(if held && handle == Handle::Move {
                rune::Cursor::Grabbing
            } else {
                style(handle.cursor())
            })
            .on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
                let gesture = Gesture::read(drag, tx);
                if matches!(gesture.phase, Phase::Down(_)) {
                    tx.focus(target.clone(), false);
                }
                press(s, pressed(Input::Press(gesture)), tx);
            })
            .chain_on_key(move |s: &mut S, key: &KeyEvent, tx| {
                let Some(key) = pressed_key(key).filter(|_| tx.focused() == Some(&own)) else {
                    return false;
                };
                if !takes(handle, key) {
                    return false;
                }
                send(s, event(Input::Key(key)), tx);
                true
            })
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn pressed_key(event: &KeyEvent) -> Option<Event_> {
    let key = match &event.key {
        Key::PageUp => Pressed::PageUp,
        Key::PageDown => Pressed::PageDown,
        Key::Home => Pressed::Home,
        Key::End => Pressed::End,
        other => Pressed::Arrow(arrow(other)?),
    };
    let modifiers = modifiers(event.mods);
    (!modifiers.alt && !modifiers.command).then(|| Event_ {
        modifiers,
        ..Event_::new(key)
    })
}

/// Whether a key means something on the handle, even at its limit, where it
/// should not scroll the page either.
fn takes(handle: Handle, key: Event_) -> bool {
    let one_axis = matches!(handle.cursor(), Cursor::Vertical | Cursor::Horizontal);
    match key.key {
        Pressed::Arrow(arrow) => {
            let [dx, dy] = Grid::default().nudge(arrow, false);
            match handle.cursor() {
                Cursor::Vertical => dy != 0.0,
                Cursor::Horizontal => dx != 0.0,
                Cursor::NorthEastSouthWest | Cursor::NorthWestSouthEast | Cursor::Move => true,
            }
        }
        Pressed::PageUp | Pressed::PageDown | Pressed::Home | Pressed::End => one_axis,
        Pressed::Other => false,
    }
}
