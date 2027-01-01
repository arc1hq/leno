//! An infinite surface with items that people arrange, resize and link. Keep a
//! [`Model`] in the state, bind the surface with [`Area::surface`], and put an
//! [`Area::world`] in it with an [`Area::item`] for each of the items that
//! [`visible`](leno::pattern::canvas::Canvas::visible) returns.
//!
//! The surface is one Tab stop and sends each press to one behavior, so draw
//! its handles and ports without binding them. Controls inside an item keep
//! their own presses and keys.

use std::rc::Rc;

use leno::{
    Point,
    behavior::roving::Modifiers,
    pattern::canvas::{Input, Key as Pressed, Press},
};
use rune::{
    Drag, El, Key, KeyEvent, Live, MagnifyEvent, PointerButton, PointerEvent, Tx, WheelEvent,
    a11y::Action, el,
};

pub use leno::pattern::canvas::{
    Canvas as Core, Cursor, Curve, Fit, Grid, Guide, Handle, Limits, Mode, Options, Padding, Reach,
    Target, Transform, Unit, Zoom,
};
pub use leno::{Side, behavior::connect::Role as PortRole};

use crate::{
    gesture::{self, Gesture, Phase, Proposal, arrow, is_space, modifiers, say, sizer},
    resize::style,
    viewport::{layer, wheel},
};

pub type Item = leno::pattern::canvas::Item<String>;
pub type Port = leno::pattern::canvas::Port<String>;
pub type End = leno::pattern::canvas::End<String>;
pub type Change = leno::pattern::canvas::Change<String>;
/// The items, and whether a link may go from the first port, where it was
/// started, to the second.
pub type Scene<'a> = leno::pattern::canvas::Scene<'a, String>;

/// What the surface reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    options: Options,
    kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Input(Input<String>),
    Press(Gesture),
    Hover(Point),
    /// Focus entered an item or left it.
    Inside(String, bool),
}

/// The view, the selection and the gesture of one canvas.
#[derive(Clone, Debug)]
pub struct Model {
    core: Core<String>,
    offset: Live<Point>,
    zoom: Live<f32>,
    pointer: Point,
    cursor: Cursor,
    inside: Option<String>,
    /// When the view last moved under something held near an edge.
    pulled: Option<f64>,
    /// Counts the inputs, to ask for the next one only once.
    serial: u64,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        Self::with(Core::new())
    }

    /// Start with everything in view.
    pub fn fitted() -> Self {
        Self::with(Core::new().fitted())
    }

    /// Start from a view that you saved.
    pub fn viewed(transform: Transform) -> Self {
        Self::with(Core::new().viewed(transform))
    }

    fn with(core: Core<String>) -> Self {
        let Transform { offset, zoom } = core.transform();
        Self {
            core,
            offset: Live::new(offset),
            zoom: Live::new(zoom),
            pointer: [0.0; 2],
            cursor: Cursor::Arrow,
            inside: None,
            pulled: None,
            serial: 0,
        }
    }

    /// What the canvas shows now: where items, ports and links are, the
    /// selection, the lasso and the guides.
    pub fn view(&self) -> &Core<String> {
        &self.core
    }

    /// Select from the app. The view stays as it is.
    pub fn select(&mut self, keys: impl IntoIterator<Item = String>) {
        self.core.select(keys);
    }

    /// Apply an event. A new selection and view already show when they are
    /// returned. The rest is for you to apply or to refuse.
    pub fn on(
        &mut self,
        event: Event,
        scene: &Scene<'_>,
        tx: &mut Tx,
    ) -> Option<Proposal<Vec<Change>>> {
        tx.instant();
        self.core.options = event.options;
        let proposal = match event.kind {
            Kind::Input(input) => self.apply(input, scene, tx),
            Kind::Press(gesture) => self.press(gesture, scene, tx),
            Kind::Hover(at) => {
                self.pointer = at;
                let before = self.cursor;
                self.cursor = self.core.cursor(at, scene.items);
                if before == self.cursor {
                    tx.live_only();
                }
                return None;
            }
            Kind::Inside(key, true) => {
                self.inside = Some(key.clone());
                let reveal = tx.focus_visible();
                self.apply(Input::Inside { key, reveal }, scene, tx)
            }
            Kind::Inside(key, false) => {
                if self.inside.as_ref() == Some(&key) {
                    self.inside = None;
                }
                None
            }
        };
        self.cursor = self.core.cursor(self.pointer, scene.items);
        proposal
    }

    fn apply(
        &mut self,
        input: Input<String>,
        scene: &Scene<'_>,
        tx: &mut Tx,
    ) -> Option<Proposal<Vec<Change>>> {
        self.serial = self.serial.wrapping_add(1);
        let reply = self.core.on(input, scene);
        let Transform { offset, zoom } = self.core.transform();
        self.offset.set(offset);
        self.zoom.set(zoom);
        let mut words = reply.say;
        if !reply.changes.iter().any(Change::is_proposal)
            && let Some(words) = words.take()
        {
            say(words, tx);
        }
        (!reply.changes.is_empty()).then(|| Proposal::new(reply.changes, words))
    }

    fn press(
        &mut self,
        gesture: Gesture,
        scene: &Scene<'_>,
        tx: &mut Tx,
    ) -> Option<Proposal<Vec<Change>>> {
        let id = gesture::ID;
        let Gesture {
            phase,
            at,
            shift,
            add,
            alt,
            ..
        } = gesture;
        self.pointer = at;
        let input = match phase {
            Phase::Down(button) => Input::Down(Press {
                id,
                at,
                button,
                add,
            }),
            Phase::Move if tx.drag_repeat() => Input::Pull {
                frames: self.frames(tx.clock()),
            },
            Phase::Move => Input::Move {
                id,
                at,
                even: shift,
                free: alt,
            },
            Phase::Up => Input::Up(id),
            Phase::Cancel => Input::Cancel(id),
            Phase::Escape => {
                let escape = Input::Key(Pressed::Escape, Modifiers::default());
                // Escape only puts things back, so it proposes nothing.
                drop(self.apply(escape, scene, tx));
                Input::Cancel(id)
            }
        };
        let proposal = self.apply(input, scene, tx);
        if self.core.pulls() {
            self.pulled.get_or_insert(tx.clock());
            tx.drag_repeat_next_frame();
        } else {
            self.pulled = None;
        }
        proposal
    }

    /// The time since the view last moved, in frames of a sixtieth of a second.
    fn frames(&mut self, now: f64) -> f32 {
        let last = self.pulled.replace(now).unwrap_or(now);
        #[expect(clippy::cast_possible_truncation, reason = "a few frames")]
        let frames = ((now - last) * 60.0) as f32;
        frames
    }
}

/// The element key of an item.
pub fn item_key(id: &str, key: &str) -> String {
    gesture::inner(id, "item", key)
}

/// The names and options of one canvas.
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

    fn event(&self, kind: Kind) -> Event {
        Event {
            options: self.options,
            kind,
        }
    }

    fn input(&self, input: Input<String>) -> Event {
        self.event(Kind::Input(input))
    }

    /// Zoom from the app, such as from a button. Announces the percentage.
    pub fn zoom(&self, zoom: Zoom) -> Event {
        self.input(Input::Zoom(zoom))
    }

    /// Bind the surface. Elements on it that take presses keep them.
    pub fn surface<S: 'static>(
        &self,
        element: El,
        items: &[Item],
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let exists = |key: &&String| items.iter().any(|item| &item.key == *key);
        let inside = model.inside.as_ref().is_some_and(|key| exists(&key));
        let current = (model.core.current())
            .filter(exists)
            .map_or_else(String::new, |key| item_key(&self.id, key));
        let element = element
            .key(&*self.id)
            .role("listbox")
            .role_description("canvas")
            .multiselectable(true)
            .label(&*self.name)
            .active_descendant(current)
            .clip_soft(0.0)
            .focusable(true)
            .cursor(shape(model.cursor));
        let element = if self.options.read_only {
            element.read_only(true)
        } else {
            element
        };
        let element = if inside {
            let id = self.id.clone();
            // A text field hands Escape only to this.
            element.on_escape(move |_: &mut S, tx| tx.focus(&*id, true))
        } else {
            element
        };
        let (first, measured) = (self.clone(), send.clone());
        let sizer = sizer(
            &self.id,
            model.core.surface(),
            move |s: &mut S, [w, h], tx| {
                measured(s, first.input(Input::Surface([0.0, 0.0, w, h])), tx);
            },
        );
        let element = element
            .children(self.follower(items, model, send.clone()))
            .children(sizer);
        self.keys(self.pointers(element, send.clone()), model, send)
    }

    /// An empty element that asks the view to follow an item that the app moved
    /// for a key. Drawing one tells that the app answered.
    fn follower<S: 'static>(
        &self,
        items: &[Item],
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + 'static,
    ) -> Option<El> {
        model.core.follows(items).then(|| {
            let event = self.input(Input::Follow);
            el().key(format!("{}-follow-{}", self.id, model.serial))
                .absolute(0.0, 0.0)
                .a11y_hidden()
                .on_layout_tx(move |s: &mut S, _, tx| send(s, event.clone(), tx))
        })
    }

    fn pointers<S: 'static>(
        &self,
        element: El,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [size, roll, pinch, press, hover, pick] =
            std::array::from_fn(|_| (self.clone(), send.clone()));
        element
            .on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
                let (area, send) = &size;
                send(s, area.input(Input::Surface([0.0, 0.0, w, h])), tx);
            })
            .on_wheel(move |s: &mut S, event: WheelEvent, tx| {
                let (area, send) = &roll;
                let (delta, zoom) = wheel(&event);
                let input = Input::Wheel {
                    delta,
                    unit: Unit::Pixel,
                    zoom,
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
            .on_a11y_action(move |s: &mut S, target, action, tx| {
                let (area, send) = &pick;
                let prefix = item_key(&area.id, "");
                let Some(key) = target.strip_prefix(&prefix) else {
                    return false;
                };
                if action != Action::Click {
                    return false;
                }
                let key = gesture::plain(key);
                send(s, area.input(Input::Inside { key, reveal: true }), tx);
                true
            })
            .on_pointer_move_local(move |s: &mut S, event: PointerEvent, tx| {
                let (area, send) = &hover;
                send(s, area.event(Kind::Hover([event.x, event.y])), tx);
            })
    }

    fn keys<S: 'static>(
        &self,
        element: El,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [key, up, focus] = std::array::from_fn(|_| (self.clone(), send.clone()));
        let rule = Takes::new(model);
        let current = model.core.current().map(|key| item_key(&self.id, key));
        element
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let (area, send) = &key;
                let plain = event.mods == rune::Mods::NONE;
                if tx.focused() != Some(&*area.id) {
                    return false;
                }
                if plain && event.key == Key::Function(2) {
                    if let Some(current) = &current {
                        tx.focus_next_in(current.clone(), true);
                    }
                    return current.is_some();
                }
                // Off a Mac, Control is Command too.
                let control = event.mods.ctrl && !event.mods.cmd;
                let Some(pressed) = pressed(&event.key).filter(|_| !control) else {
                    return false;
                };
                let once = matches!(
                    pressed,
                    Pressed::Enter | Pressed::Space | Pressed::Delete | Pressed::Escape
                );
                let taken = rule.key(pressed, event, &area.options);
                if !(once && tx.key_repeat()) && (taken || pressed == Pressed::Tab) {
                    let input = Input::Key(pressed, modifiers(event.mods));
                    send(s, area.input(input), tx);
                }
                taken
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
                let (area, send) = &focus;
                let input = if focused { Input::Focus } else { Input::Blur };
                send(s, area.input(input), tx);
            })
    }

    /// The layer that pans and zooms with the items in it. Place its children in
    /// canvas coordinates.
    pub fn world(&self, element: El, model: &Model) -> El {
        layer(
            element.key(format!("{}-world", self.id)),
            &model.offset,
            &model.zoom,
        )
    }

    /// Bind an item in the [`world`](Self::world). `place` is its position in the
    /// list, from 1, and the length of the list.
    pub fn item<S: 'static>(
        &self,
        element: El,
        item: &Item,
        place: (usize, usize),
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let [x, y, w, h] = model.core.rect(item);
        let (area, key) = (self.clone(), item.key.clone());
        let element = element
            .key(item_key(&self.id, &item.key))
            .role("option")
            .label(item.name.as_str())
            .checked(model.core.is_selected(&item.key))
            .position_in_set(place.0, place.1)
            .unmirrored()
            .pin(Some(x), Some(y), None, None)
            .size(w, h)
            .on_focus_within_change(move |s: &mut S, within, tx| {
                send(s, area.event(Kind::Inside(key.clone(), within)), tx);
            });
        if item.locked {
            element.description("Locked")
        } else {
            element
        }
    }
}

/// Which keys the canvas would use. Rune asks while it has the state, which a
/// key handler cannot read.
#[derive(Clone, Copy, Debug)]
struct Takes {
    pressing: bool,
    mode: Option<Mode>,
    selected: bool,
    current: bool,
}

impl Takes {
    fn new(model: &Model) -> Self {
        let core = &model.core;
        Self {
            pressing: core.is_pressed(),
            mode: core.mode(),
            selected: !core.selection().is_empty(),
            current: core.current().is_some(),
        }
    }

    fn key(self, key: Pressed, event: &KeyEvent, options: &Options) -> bool {
        let Modifiers { command, alt, .. } = modifiers(event.mods);
        if key == Pressed::Tab || self.pressing {
            return key != Pressed::Tab;
        }
        if command {
            return self.mode.is_none() && matches!(key, Pressed::Char('a' | 'A'));
        }
        let edits = self.current && !options.read_only;
        if self.mode.is_some() {
            return true;
        }
        match key {
            Pressed::Arrow(_) => !alt || edits,
            _ if alt => false,
            Pressed::PageUp | Pressed::PageDown | Pressed::Space => true,
            Pressed::Enter | Pressed::Char('c' | 'C') => edits,
            Pressed::Delete => edits && self.selected,
            Pressed::Escape => self.selected,
            Pressed::Tab => false,
            Pressed::Char(char) => "+=-_01".contains(char),
        }
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn pressed(key: &Key) -> Option<Pressed> {
    Some(match key {
        Key::PageUp => Pressed::PageUp,
        Key::PageDown => Pressed::PageDown,
        Key::Enter => Pressed::Enter,
        Key::Escape => Pressed::Escape,
        Key::Tab => Pressed::Tab,
        Key::Delete | Key::Backspace => Pressed::Delete,
        Key::Text(text) if text == " " => Pressed::Space,
        Key::Text(text) => Pressed::Char(text.chars().next()?),
        other => Pressed::Arrow(arrow(other)?),
    })
}

fn shape(cursor: Cursor) -> rune::Cursor {
    match cursor {
        Cursor::Arrow => rune::Cursor::Default,
        Cursor::Grab => rune::Cursor::Grab,
        Cursor::Grabbing | Cursor::Move => rune::Cursor::Grabbing,
        Cursor::Resize(cursor) => style(cursor),
        Cursor::Link => rune::Cursor::Crosshair,
    }
}
