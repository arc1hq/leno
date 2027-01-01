//! An image with a frame around the part to keep. Keep a [`Model`] and the crop
//! in the state, bind the surface with [`Area::surface`], and draw the image and
//! the frame where the [`Cropper`] from [`Area::shown`] says.
//!
//! The surface is one Tab stop and takes every press, so draw the frame and its
//! handles without binding them.

use std::rc::Rc;

use leno::{
    Point,
    pattern::image_cropper::{Cursor, Input, Key as Pressed},
};
use rune::{Drag, El, Key, KeyEvent, MagnifyEvent, PointerButton, PointerEvent, Tx, WheelEvent};

pub use leno::pattern::image_cropper::{Change, Crop, Cropper, Options, Reason, Unit, Zoom};

use crate::{
    gesture::{Gesture, Phase, Proposal, arrow, is_space, modifiers, say, sizer},
    resize::style,
    viewport::wheel,
};

const KEYS: &str = "Arrow keys move the frame, and with Alt resize it. Plus and minus zoom.";

/// What the surface reports. Pass it to [`Model::on`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    options: Options,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Input(Input),
    Press(Gesture),
    Hover(Point),
}

/// The zoom and the drag of one image.
#[derive(Clone, Debug)]
pub struct Model {
    core: Cropper,
    pointer: Point,
    cursor: Cursor,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self {
            core: Cropper::new(Options::new([0; 2])),
            pointer: [0.0; 2],
            cursor: Cursor::Arrow,
        }
    }

    /// Apply an event to your crop. Returns the crop that people asked for, which
    /// you apply or refuse.
    pub fn on(&mut self, event: Event, crop: Crop, tx: &mut Tx) -> Option<Proposal<Change>> {
        tx.instant();
        self.core.options = event.options;
        let input = match event.kind {
            Kind::Input(input) => input,
            Kind::Hover(at) => {
                self.pointer = at;
                let before = self.cursor;
                self.cursor = self.core.cursor(at, crop);
                if before == self.cursor {
                    tx.live_only();
                }
                return None;
            }
            Kind::Press(Gesture {
                phase, at, shift, ..
            }) => {
                self.pointer = at;
                match phase {
                    Phase::Down(button) => {
                        // A drag that never ended, such as one that was disabled.
                        self.core.on(Input::Cancel, crop);
                        Input::Down { at, button }
                    }
                    Phase::Move => Input::Move { at, even: shift },
                    Phase::Up => Input::Up,
                    Phase::Cancel => Input::Cancel,
                    Phase::Escape => Input::Key(Pressed::Escape, modifiers(rune::Mods::NONE)),
                }
            }
        };
        let mut reply = self.core.on(input, crop);
        let shown = reply.change.map_or(crop, |change| change.crop);
        self.cursor = self.core.cursor(self.pointer, shown);
        if reply.change.is_none()
            && let Some(words) = reply.say.take()
        {
            say(words, tx);
        }
        Some(Proposal::new(reply.change?, reply.say))
    }
}

/// The name and options of one image cropper.
#[derive(Clone, Debug)]
pub struct Area {
    id: Rc<str>,
    name: Rc<str>,
    options: Options,
}

impl Area {
    /// The surface gets `id` as its element key.
    pub fn new(id: &str, name: &str, options: Options) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            options,
        }
    }

    fn input(&self, input: Input) -> Event {
        self.event(Kind::Input(input))
    }

    fn event(&self, kind: Kind) -> Event {
        Event {
            options: self.options,
            kind,
        }
    }

    /// Zoom from the app, such as from a slider or a button.
    pub fn zoom(&self, zoom: Zoom) -> Event {
        self.input(Input::Zoom(zoom))
    }

    /// Ask for the largest crop, and show the whole image.
    pub fn reset(&self) -> Event {
        self.input(Input::Reset)
    }

    /// What shows now: where the image and the frame are, the zoom, and whether a
    /// drag goes on.
    pub fn shown(&self, model: &Model) -> Cropper {
        let mut core = model.core.clone();
        core.options = self.options;
        core
    }

    /// Bind the surface. Elements on it that take presses keep them.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        crop: Crop,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let shown = self.shown(model);
        let (area, size) = (self.clone(), send.clone());
        let (first, measured) = (self.clone(), send.clone());
        let sizer = sizer(&self.id, shown.surface(), move |s: &mut S, [w, h], tx| {
            measured(s, first.input(Input::Surface([0.0, 0.0, w, h])), tx);
        });
        let element = element
            .children(sizer)
            .key(&*self.id)
            .role("group")
            .role_description("image cropper")
            .label(&*self.name)
            .a11y_value(shown.crop(crop).to_string())
            .clip_soft(0.0)
            .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                size(s, area.input(Input::Surface([0.0, 0.0, w, h])), tx);
            });
        if self.options.disabled {
            return element.disabled(true);
        }
        let element = element
            .description(KEYS)
            .focusable(true)
            .cursor(shape(model.cursor));
        self.keys(self.pointers(element, send.clone()), shown, send)
    }

    fn pointers<S: 'static>(
        &self,
        element: El,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [roll, pinch, press, hover] = std::array::from_fn(|_| (self.clone(), send.clone()));
        element
            .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
                let (area, send) = &roll;
                let (delta, _) = wheel(&event);
                let input = Input::Wheel {
                    delta,
                    unit: Unit::Pixel,
                    at: [event.x, event.y],
                };
                send(s, area.input(input), tx);
                true
            })
            .on_magnify(move |s: &mut S, event: MagnifyEvent, tx| {
                let (area, send) = &pinch;
                let input = Input::Magnify {
                    factor: 1.0 + event.delta,
                    at: [event.x, event.y],
                };
                send(s, area.input(input), tx);
                true
            })
            .pointer_buttons([PointerButton::Middle])
            .on_drag(move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
                let (area, send) = &press;
                let gesture = Gesture::read(drag, tx);
                if matches!(gesture.phase, Phase::Down(_)) {
                    tx.focus(&*area.id, false);
                }
                send(s, area.event(Kind::Press(gesture)), tx);
            })
            .on_pointer_move_local(move |s: &mut S, event: PointerEvent, tx| {
                let (area, send) = &hover;
                send(s, area.event(Kind::Hover([event.x, event.y])), tx);
            })
    }

    fn keys<S: 'static>(
        &self,
        element: El,
        shown: Cropper,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [key, up, blur] = std::array::from_fn(|_| (self.clone(), send.clone()));
        element
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let (area, send) = &key;
                if tx.focused() != Some(&*area.id) {
                    return false;
                }
                let modifiers = modifiers(event.mods);
                let Some(key) = pressed(&event.key).filter(|key| shown.takes(*key, modifiers))
                else {
                    return false;
                };
                send(s, area.input(Input::Key(key, modifiers)), tx);
                true
            })
            .on_key_up(move |s: &mut S, event: &KeyEvent, tx| {
                let (area, send) = &up;
                let space = is_space(&event.key);
                if space {
                    send(s, area.input(Input::SpaceUp), tx);
                }
                space
            })
            .chain_on_focus_change(move |s: &mut S, focused, tx| {
                let (area, send) = &blur;
                if !focused {
                    send(s, area.input(Input::SpaceUp), tx);
                }
            })
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn pressed(key: &Key) -> Option<Pressed> {
    Some(match key {
        Key::Home => Pressed::Home,
        Key::Escape => Pressed::Escape,
        Key::Text(text) if text == " " => Pressed::Space,
        Key::Text(text) => Pressed::Char(text.chars().next()?),
        other => Pressed::Arrow(arrow(other)?),
    })
}

fn shape(cursor: Cursor) -> rune::Cursor {
    match cursor {
        Cursor::Arrow => rune::Cursor::Default,
        Cursor::Grab => rune::Cursor::Grab,
        Cursor::Grabbing => rune::Cursor::Grabbing,
        Cursor::Cross => rune::Cursor::Crosshair,
        Cursor::Resize(cursor) => style(cursor),
    }
}
