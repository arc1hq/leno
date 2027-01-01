//! A surface that people pan and zoom. Keep a [`Model`] in the state, bind the
//! surface with [`surface`], and put a [`world`] in it with everything that
//! moves and zooms.

use leno::{
    Point, Rect,
    behavior::{
        roving::Arrow,
        viewport::{Effect, Viewport},
    },
};
use rune::{Cursor, Drag, El, Key, KeyEvent, Live, MagnifyEvent, PointerButton, Tx, WheelEvent};

pub use leno::behavior::viewport::{Change, Fit, Input, Padding, Transform, Unit};

use crate::gesture::{self, Gesture, Phase, arrow, is_space, say, sizer};

/// What the surface reports. Pass it to [`Model::on`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event(Kind);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Size(Point),
    Press(Gesture),
    Input(Input),
    Space(bool),
    Inside(Rect),
}

/// What one surface shows.
#[derive(Clone, Debug)]
pub struct Model {
    core: Viewport,
    offset: Live<Point>,
    zoom: Live<f32>,
    space: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self {
            core: Viewport::new([0.0; 4]),
            offset: Live::new([0.0; 2]),
            zoom: Live::new(1.0),
            space: false,
        }
    }

    /// Zoom between these factors. The default is from 0.1 to 4.
    #[must_use]
    pub fn limits(mut self, min: f32, max: f32) -> Self {
        self.core.set_limits(min, max);
        self
    }

    /// The offset, the zoom and the conversions. Points on the screen count from
    /// the top left of the surface.
    pub fn view(&self) -> &Viewport {
        &self.core
    }

    /// Change the view from the app, such as with [`Input::Fit`] or
    /// [`Input::Reveal`].
    pub fn send(&mut self, input: Input, tx: &mut Tx) -> Option<Change> {
        tx.instant();
        let effect = self.core.on(input);
        let Transform { offset, zoom } = self.core.transform();
        self.offset.set(offset);
        self.zoom.set(zoom);
        let Effect::Changed(change) = effect else {
            return None;
        };
        if let Some(percent) = change.announce_percent() {
            say(format!("{percent}%"), tx);
        }
        Some(change)
    }

    /// Returns a view that the surface already shows, such as to save it.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> Option<Change> {
        let id = gesture::ID;
        let input = match event.0 {
            Kind::Size([w, h]) => {
                self.core.set_surface([0.0, 0.0, w, h]);
                return None;
            }
            Kind::Space(held) => {
                self.space = held;
                Input::Space {
                    held,
                    claimed: false,
                }
            }
            Kind::Inside(rect) => Input::reveal(rect),
            Kind::Input(input) => input,
            Kind::Press(Gesture { phase, at, .. }) => match phase {
                Phase::Down(button) => Input::Down {
                    id,
                    at,
                    middle: button == leno::pattern::canvas::Button::Middle,
                    over_item: false,
                },
                Phase::Move => Input::Move { id, at },
                Phase::Up => Input::Up(id),
                Phase::Cancel | Phase::Escape => Input::Cancel(id),
            },
        };
        self.send(input, tx)
    }
}

/// How far a wheel went, positive to the right and down, and whether it zooms.
pub(crate) fn wheel(event: &WheelEvent) -> (Point, bool) {
    let zoom = event.mods.cmd || event.mods.ctrl;
    ([-event.dx, -event.dy], zoom)
}

/// Bind the surface. Elements on it that take presses keep them.
pub fn surface<S: 'static>(
    element: El,
    id: &str,
    name: &str,
    model: &Model,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let percent = (model.core.transform().zoom * 100.0).round();
    let cursor = if model.core.held() {
        Cursor::Grabbing
    } else if model.space {
        Cursor::Grab
    } else {
        Cursor::Default
    };
    let own = id.to_owned();
    let [size, first, roll, pinch, press, key, up, blur] = std::array::from_fn(|_| send.clone());
    let sizer = sizer(id, model.core.surface(), move |s: &mut S, size, tx| {
        first(s, Event(Kind::Size(size)), tx);
    });
    element
        .children(sizer)
        .key(id)
        .role("group")
        .label(name)
        .a11y_value(format!("{percent}%"))
        .clip_soft(0.0)
        .focusable(true)
        .cursor(cursor)
        .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| size(s, Event(Kind::Size([w, h])), tx))
        .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
            let (delta, zoom) = wheel(&event);
            let input = Input::Wheel {
                delta,
                unit: Unit::Pixel,
                zoom,
                at: [event.x, event.y],
            };
            roll(s, Event(Kind::Input(input)), tx);
            true
        })
        .on_magnify(move |s: &mut S, event: MagnifyEvent, tx| {
            let input = Input::Magnify {
                factor: 1.0 + event.delta,
                at: [event.x, event.y],
            };
            pinch(s, Event(Kind::Input(input)), tx);
            true
        })
        .pointer_buttons([PointerButton::Middle])
        .on_drag({
            let own = own.clone();
            move |s: &mut S, drag: &mut Drag, tx: &mut Tx| {
                let gesture = Gesture::read(drag, tx);
                if matches!(gesture.phase, Phase::Down(_)) {
                    tx.focus(own.clone(), false);
                }
                press(s, Event(Kind::Press(gesture)), tx);
            }
        })
        .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
            // Keys typed into a field on the surface belong to the field.
            let kind = input(event).filter(|_| tx.focused() == Some(&own));
            let taken = kind.is_some();
            if let Some(kind) = kind {
                key(s, Event(kind), tx);
            }
            taken
        })
        .on_key_up(move |s: &mut S, event: &KeyEvent, tx| {
            let space = is_space(&event.key);
            if space {
                up(s, Event(Kind::Space(false)), tx);
            }
            space
        })
        .chain_on_focus_change(move |s: &mut S, focused, tx| {
            if !focused {
                blur(s, Event(Kind::Space(false)), tx);
            }
        })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn input(event: &KeyEvent) -> Option<Kind> {
    let mods = event.mods;
    if mods.cmd || mods.ctrl || mods.logo || mods.alt {
        return None;
    }
    if is_space(&event.key) {
        return Some(Kind::Space(true));
    }
    let page = |back, forward| Input::Arrow {
        arrow: if mods.shift { back } else { forward },
        page: true,
    };
    Some(Kind::Input(match &event.key {
        Key::PageUp => page(Arrow::Left, Arrow::Up),
        Key::PageDown => page(Arrow::Right, Arrow::Down),
        Key::Text(text) => {
            let key = text.chars().next().filter(|c| "+=-_0".contains(*c))?;
            Input::Key { key, at: None }
        }
        other => Input::Arrow {
            arrow: arrow(other)?,
            page: mods.shift,
        },
    }))
}

/// The layer that pans and zooms. Place its children in the units of your data.
pub fn world(element: El, model: &Model) -> El {
    layer(element, &model.offset, &model.zoom)
}

pub(crate) fn layer(element: El, offset: &Live<Point>, zoom: &Live<f32>) -> El {
    element
        .unmirrored()
        .absolute(0.0, 0.0)
        .size(1.0, 1.0)
        .origin(0.0, 0.0)
        .live_offset(offset)
        .live_scale(zoom)
}

/// Place an element of the [`world`]. It comes into view when a key moves focus
/// into it.
pub fn item<S: 'static>(
    element: El,
    rect: Rect,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let [x, y, w, h] = rect;
    element
        // Canvas coordinates go from left to right on every page.
        .unmirrored()
        .pin(Some(x), Some(y), None, None)
        .size(w, h)
        .on_focus_within_change(move |s: &mut S, within, tx| {
            if within && tx.focus_visible() {
                send(s, Event(Kind::Inside(rect)), tx);
            }
        })
}
