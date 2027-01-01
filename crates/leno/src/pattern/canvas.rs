// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/canvas.md")]

#[cfg(test)]
mod tests;

mod hit;
mod keys;
mod pointer;

use std::hash::Hash;

pub use crate::behavior::{
    connect::Curve,
    movement::{Grid, Guide},
    resize::{Handle, Limits},
    roving::{Arrow, Modifiers},
    viewport::{Fit, Padding, Transform, Unit},
};
use crate::{
    Point, Rect, Side,
    behavior::{
        auto_scroll,
        connect::{self, Connect, Role},
        lasso::{self, Lasso},
        movement::{self, Movement},
        resize::Resize,
        viewport::{self, Viewport},
    },
};

pub use hit::{Cursor, Target};
pub use keys::Key;
pub use pointer::{Button, Press};

/// A place on an item where links end.
#[derive(Clone, Debug, PartialEq)]
pub struct Port<K> {
    pub key: K,
    pub name: String,
    pub side: Side,
    /// Where along its side, from 0 at the left or top to 1.
    pub at: f32,
}

impl<K> Port<K> {
    /// A port in the middle of a side.
    pub fn new(key: impl Into<K>, name: impl Into<String>, side: Side) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            side,
            at: 0.5,
        }
    }

    #[must_use]
    pub fn at(mut self, at: f32) -> Self {
        self.at = at.clamp(0.0, 1.0);
        self
    }
}

/// One item. Later items are in front of earlier ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Item<K> {
    pub key: K,
    pub name: String,
    /// Left, top, width and height in canvas coordinates.
    pub rect: Rect,
    /// Set to let people resize the item.
    pub resize: Option<Limits>,
    /// Can be selected and linked, but not moved, resized or deleted.
    pub locked: bool,
    pub ports: Vec<Port<K>>,
}

impl<K> Item<K> {
    pub fn new(key: impl Into<K>, name: impl Into<String>, rect: Rect) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            rect,
            resize: None,
            locked: false,
            ports: Vec::new(),
        }
    }

    #[must_use]
    pub fn resizable(mut self, limits: Limits) -> Self {
        self.resize = Some(limits);
        self
    }

    #[must_use]
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    #[must_use]
    pub fn port(mut self, port: Port<K>) -> Self {
        self.ports.push(port);
        self
    }
}

/// One end of a link.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct End<K> {
    pub item: K,
    pub port: K,
}

impl<K> End<K> {
    pub fn new(item: impl Into<K>, port: impl Into<K>) -> Self {
        Self {
            item: item.into(),
            port: port.into(),
        }
    }
}

/// What the host shows now. Pass it with every input.
#[derive(Clone, Copy)]
pub struct Scene<'a, K> {
    pub items: &'a [Item<K>],
    /// Whether a link may go from the first port, where it was started, to the
    /// second.
    pub joins: &'a dyn Fn(&End<K>, &End<K>) -> bool,
}

/// How far from a handle or port a press still takes it, in screen units.
/// Touch doubles it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub handle: f32,
    pub port: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// The steps for moving and resizing. Its scale is not used.
    pub grid: Grid,
    /// How near an edge or center pulls a dragged item, in screen units. Zero
    /// turns guides off.
    pub align: f32,
    /// Keeps items inside a box.
    pub bounds: Option<Rect>,
    /// How to fit everything, and the room to leave around a revealed item.
    pub fit: Fit,
    pub reach: Reach,
    /// People can look around and select, and change nothing.
    pub read_only: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            align: 6.0,
            bounds: None,
            fit: Fit::default(),
            reach: Reach {
                handle: 6.0,
                port: 10.0,
            },
            read_only: false,
        }
    }
}

/// What the arrow keys do to the selection until Enter or Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Move,
    Resize,
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    /// 100%.
    Actual,
    /// Show every item.
    Fit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<K> {
    /// The surface in the same coordinates as the pointer.
    Surface(Rect),
    Down(Press),
    Move {
        id: u64,
        at: Point,
        /// Keep the proportions while resizing.
        even: bool,
        /// Ignore guides while moving.
        free: bool,
    },
    Up(u64),
    /// The pointer was taken away.
    Cancel(u64),
    Wheel {
        /// Positive scrolls down and right.
        delta: Point,
        unit: Unit,
        zoom: bool,
        at: Point,
    },
    /// One step of a pinch that the system recognized.
    Magnify {
        factor: f32,
        at: Point,
    },
    Key(Key, Modifiers),
    /// The space bar went up.
    SpaceUp,
    Zoom(Zoom),
    /// The surface got the keyboard.
    Focus,
    /// The surface lost the keyboard.
    Blur,
    /// A control inside an item got the keyboard. `reveal` brings the item into
    /// view, for a control that a key reached.
    Inside {
        key: K,
        reveal: bool,
    },
    /// The host moved an item that a key had moved: see [`Canvas::follows`].
    Follow,
    /// Time passed while [`Canvas::pulls`], in frames of a sixtieth of a second.
    Pull {
        frames: f32,
    },
}

/// What people did. The canvas already shows a new selection and view. The
/// host owns the rest, and may refuse by leaving its data as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Change<K> {
    Select(Vec<K>),
    View(Transform),
    Move(Vec<(K, Point)>),
    Resize(K, Rect),
    /// A link from the port where it was started. Linked ports can be linked
    /// again, which a host can take as the wish to unlink them.
    Link(End<K>, End<K>),
    Delete(Vec<K>),
}

impl<K> Change<K> {
    /// Whether the host decides if this change happens.
    pub fn is_proposal(&self) -> bool {
        match self {
            Self::Select(_) | Self::View(_) => false,
            Self::Move(_) | Self::Resize(..) | Self::Link(..) | Self::Delete(_) => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply<K> {
    /// The canvas used the input. Leave the others to the elements around it.
    pub handled: bool,
    pub changes: Vec<Change<K>>,
    /// What a screen reader should say, once the host accepted every proposal.
    pub say: Option<String>,
}

impl<K> Default for Reply<K> {
    fn default() -> Self {
        Self {
            handled: false,
            changes: Vec::new(),
            say: None,
        }
    }
}

/// The view, the selection and the gesture of one canvas.
#[derive(Clone, Debug)]
pub struct Canvas<K> {
    pub options: Options,
    view: Viewport,
    /// Fit everything once the surface has a size.
    fit: bool,
    space: bool,
    selected: Vec<K>,
    current: Option<K>,
    /// Where the current item was, for when it goes away.
    spot: Rect,
    lasso: Lasso<K>,
    movement: Movement<K>,
    resize: Resize<K>,
    connect: Connect<End<K>>,
    press: Option<pointer::Held<K>>,
    /// Where the press that is held began and where it is.
    pull: Option<pointer::Pull>,
    mode: Option<Mode>,
    /// The item to bring into view once the host answered, and where it was
    /// before a change that may be refused.
    chase: Option<(K, Option<Rect>)>,
}

impl<K> Default for Canvas<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> Canvas<K> {
    pub fn new() -> Self {
        Self {
            options: Options::default(),
            view: Viewport::new([0.0; 4]),
            fit: false,
            space: false,
            selected: Vec::new(),
            current: None,
            spot: [0.0; 4],
            lasso: Lasso::default(),
            movement: Movement::default(),
            resize: Resize::default(),
            connect: Connect::default(),
            press: None,
            pull: None,
            mode: None,
            chase: None,
        }
    }

    /// Show every item once the surface has a size and there are items.
    #[must_use]
    pub fn fitted(mut self) -> Self {
        self.fit = true;
        self
    }

    /// Start from a view that an earlier [`transform`](Self::transform) returned.
    #[must_use]
    pub fn viewed(mut self, transform: Transform) -> Self {
        self.view.on(viewport::Input::Set(transform));
        self
    }

    pub fn transform(&self) -> Transform {
        self.view.transform()
    }

    /// The zoom in whole percent.
    pub fn percent(&self) -> f32 {
        (self.transform().zoom * 100.0).round()
    }

    /// The surface in the coordinates of the pointer.
    pub fn surface(&self) -> Rect {
        self.view.surface()
    }

    pub fn to_canvas(&self, point: Point) -> Point {
        self.view.to_canvas(point)
    }

    /// A canvas point relative to the top left of the surface.
    pub fn place(&self, point: Point) -> Point {
        let Transform { offset, zoom } = self.transform();
        std::array::from_fn(|i| point[i] * zoom + offset[i])
    }

    /// A canvas rectangle relative to the top left of the surface.
    pub fn frame(&self, [x, y, w, h]: Rect) -> Rect {
        let zoom = self.transform().zoom;
        let [x, y] = self.place([x, y]);
        [x, y, w * zoom, h * zoom]
    }

    pub fn selection(&self) -> &[K] {
        &self.selected
    }

    /// The item that keys act on.
    pub fn current(&self) -> Option<&K> {
        self.current.as_ref()
    }

    pub fn mode(&self) -> Option<Mode> {
        self.mode
    }

    /// The distance between background dots and the place of the first one,
    /// relative to the surface. Dots stay on canvas coordinates, and the
    /// distance stays between half of `step` and `step` at any zoom.
    pub fn dots(&self, step: f32) -> (f32, Point) {
        let Transform { offset, zoom } = self.transform();
        let usable = |n: f32| n.is_finite() && n > 0.0;
        if !usable(step) || !usable(zoom) {
            return (step, [0.0; 2]);
        }
        let gap = step * zoom / 2.0_f32.powf(zoom.log2().ceil());
        (gap, offset.map(|at| at.rem_euclid(gap)))
    }
}

impl<K: Clone + Eq + Hash> Canvas<K> {
    /// Selected, or touched by the lasso now.
    pub fn is_selected(&self, key: &K) -> bool {
        match self.lasso.draft() {
            Some(draft) => draft.keys.contains(key),
            None => self.selected.contains(key),
        }
    }

    /// Select from the host. The view stays as it is, and a gesture on another
    /// selection ends.
    pub fn select(&mut self, keys: impl IntoIterator<Item = K>) {
        let keys: Vec<K> = keys.into_iter().collect();
        if keys != self.selected {
            self.stop();
            self.selected = keys;
        }
        if !self.current.as_ref().is_some_and(|key| self.holds(key)) {
            self.current = self.selected.last().cloned();
        }
    }

    fn holds(&self, key: &K) -> bool {
        self.selected.contains(key)
    }

    /// Whether a pointer holds the view, an item, a port or a handle.
    pub fn is_pressed(&self) -> bool {
        self.press.is_some()
    }

    /// Whether the host moved the item that a key had moved, so that the view
    /// has to come along. Send [`Input::Follow`] then.
    pub fn follows(&self, items: &[Item<K>]) -> bool {
        self.chased(items).is_some()
    }

    fn chased(&self, items: &[Item<K>]) -> Option<Rect> {
        let (key, was) = self.chase.as_ref()?;
        let item = items.iter().find(|item| &item.key == key)?;
        (*was != Some(item.rect)).then_some(item.rect)
    }

    /// Whether the pointer holds something near an edge, which moves the view.
    /// Send [`Input::Pull`] with each frame then.
    pub fn pulls(&self) -> bool {
        self.tug().is_some()
    }

    /// The lines that the moving items are on, in canvas coordinates.
    pub fn guides(&self) -> &[Guide] {
        self.movement.draft().map_or(&[], |draft| &draft.guides)
    }

    /// The lasso, relative to the surface.
    pub fn lasso(&self) -> Option<Rect> {
        self.lasso.draft().map(|draft| draft.rect)
    }

    /// Where an item shows now, in canvas coordinates. A dragged item is where
    /// the pointer has it.
    pub fn rect(&self, item: &Item<K>) -> Rect {
        let [x, y, w, h] = item.rect;
        match self.movement.offset(&item.key) {
            Some([dx, dy]) => [x + dx, y + dy, w, h],
            None => self.resize.shown(&item.key, None).unwrap_or([x, y, w, h]),
        }
    }

    /// Whether a pointer or an arrow key moves or resizes the item now.
    pub fn is_held(&self, key: &K) -> bool {
        self.movement.offset(key).is_some() || self.resize.shown(key, None).is_some()
    }

    /// Where a port is, in canvas coordinates.
    pub fn point(&self, item: &Item<K>, port: &Port<K>) -> Point {
        let [x, y, w, h] = self.rect(item);
        match port.side {
            Side::Top => [x + w * port.at, y],
            Side::Bottom => [x + w * port.at, y + h],
            Side::Left => [x, y + h * port.at],
            Side::Right => [x + w, y + h * port.at],
        }
    }

    /// The curve between two ports, in canvas coordinates.
    pub fn curve(&self, from: (&Item<K>, &Port<K>), to: (&Item<K>, &Port<K>)) -> Curve {
        Curve::between(
            self.point(from.0, from.1),
            from.1.side,
            self.point(to.0, to.1),
            to.1.side,
        )
    }

    /// The link being drawn, in canvas coordinates, and whether it reached a
    /// port.
    pub fn wire(&self, items: &[Item<K>]) -> Option<(Curve, bool)> {
        let draft = self.connect.draft()?;
        let (item, port) = find(items, &draft.from)?;
        let from = self.point(item, port);
        let target = draft.to.as_ref().and_then(|end| find(items, end));
        Some(target.map_or_else(
            || {
                let to = draft.point(|at| self.to_canvas(at));
                (Curve::loose(from, port.side, to), false)
            },
            |to| (self.curve((item, port), to), true),
        ))
    }

    /// What a port is to the link being drawn.
    pub fn role(&self, end: &End<K>) -> Option<Role> {
        self.connect.role(end)
    }

    /// Whether a canvas rectangle is in view, with room for what hangs over its
    /// edges.
    pub fn sees(&self, [x, y, w, h]: Rect) -> bool {
        let room = 24.0 / self.transform().zoom;
        let [left, top, width, height] = self.view.visible();
        x < left + width + room
            && x + w > left - room
            && y < top + height + room
            && y + h > top - room
    }

    /// The items to draw, back to front. The current one stays, so that a
    /// screen reader keeps its place.
    pub fn visible<'a>(&self, items: &'a [Item<K>]) -> Vec<&'a Item<K>> {
        let shown = |item: &&Item<K>| {
            self.current.as_ref() == Some(&item.key) || self.sees(self.rect(item))
        };
        items.iter().filter(shown).collect()
    }

    /// The one selected item whose handles show.
    pub fn resizing<'a>(&self, items: &'a [Item<K>]) -> Option<&'a Item<K>> {
        let [key] = self.selected.as_slice() else {
            return None;
        };
        let can = |item: &&Item<K>| item.resize.is_some() && !item.locked;
        let drawing = self.lasso.draft().is_some() || self.options.read_only;
        items
            .iter()
            .find(|item| &item.key == key)
            .filter(can)
            .filter(|_| !drawing)
    }

    /// Match the canvas to the items of this render. Keys that are gone leave
    /// the selection, and the nearest item becomes the current one. Returns
    /// whether a gesture ended because its item went away.
    pub fn sync(&mut self, scene: &Scene<'_, K>) -> bool {
        let items = scene.items;
        let lives = |key: &K| items.iter().any(|item| &item.key == key);
        self.selected.retain(lives);
        if let Some(key) = &self.current {
            match items.iter().find(|item| &item.key == key) {
                Some(item) => self.spot = item.rect,
                None => self.current = self.nearest(items),
            }
        }
        let held = self.press.as_ref().and_then(|held| held.key());
        let gone = held.is_some_and(|key| !lives(key))
            || matches!(self.mode, Some(Mode::Move | Mode::Resize)) && self.selected.is_empty()
            || self.mode == Some(Mode::Resize)
                && self.resize.active()
                && self.resizing(items).is_none();
        let unlinked = self.connect.active() && {
            let ports = self.ports(items);
            self.connect.refresh(&ports, |a, b| (scene.joins)(a, b));
            !self.connect.active()
        };
        let frozen = self.options.read_only
            && (self.movement.active() || self.resize.active() || self.connect.active());
        if gone || unlinked || frozen {
            return self.stop();
        }
        false
    }

    fn nearest(&self, items: &[Item<K>]) -> Option<K> {
        let center = |[x, y, w, h]: Rect| [x + w / 2.0, y + h / 2.0];
        let [x, y] = center(self.spot);
        let away = |item: &Item<K>| {
            let [a, b] = center(item.rect);
            (a - x).hypot(b - y)
        };
        items
            .iter()
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .map(|item| item.key.clone())
    }

    /// Put back whatever a gesture or mode was changing.
    fn stop(&mut self) -> bool {
        let pan = matches!(self.press, Some(pointer::Held::Pan { .. }));
        let drawing = self.press.is_some() && !pan || self.mode.is_some();
        if !drawing {
            return false;
        }
        self.lasso.on(lasso::Input::Escape);
        self.movement.cancel();
        self.resize.cancel();
        self.connect.cancel();
        self.press = None;
        self.mode = None;
        true
    }

    pub fn on(&mut self, input: Input<K>, scene: &Scene<'_, K>) -> Reply<K> {
        let mut reply = Reply::default();
        self.sync(scene);
        let chased = self.chased(scene.items);
        self.chase = None;
        if let Some(rect) = chased.filter(|_| matches!(input, Input::Follow | Input::Key(..))) {
            self.reveal(rect, &mut reply);
        }
        match input {
            Input::Surface(rect) => {
                self.view.set_surface(rect);
                if self.fit && rect[2] > 0.0 && rect[3] > 0.0 {
                    self.fit(scene.items, &mut reply);
                }
                reply.handled = true;
            }
            Input::Down(press) => self.down(press, scene, &mut reply),
            Input::Move { id, at, even, free } => {
                self.moved(id, at, even, free, scene, &mut reply);
            }
            Input::Up(id) => self.up(id, scene, &mut reply),
            Input::Cancel(id) => {
                if self.view.held() {
                    self.look(viewport::Input::Cancel(id), &mut reply);
                    self.press = None;
                } else if self.press.is_some() {
                    self.stop();
                }
                reply.handled = true;
            }
            Input::Wheel {
                delta,
                unit,
                zoom,
                at,
            } => {
                let input = viewport::Input::Wheel {
                    delta,
                    unit,
                    zoom,
                    at,
                };
                self.roam(input, scene, &mut reply);
            }
            Input::Magnify { factor, at } => {
                self.roam(viewport::Input::Magnify { factor, at }, scene, &mut reply);
            }
            Input::Key(key, modifiers) => self.key(key, modifiers, scene, &mut reply),
            Input::SpaceUp => {
                self.hold_space(false);
                reply.handled = true;
            }
            Input::Zoom(zoom) => self.zoom(zoom, None, scene, &mut reply),
            Input::Focus => {
                if self.current.is_none() {
                    self.current = self.first(scene.items);
                }
                reply.handled = true;
            }
            Input::Blur => {
                self.hold_space(false);
                if self.mode.is_some() && self.stop() {
                    reply.say = Some("Cancelled.".to_owned());
                }
                reply.handled = true;
            }
            Input::Inside { key, reveal } => {
                if self.mode.is_some() {
                    self.stop();
                }
                self.choose(key, false, scene.items, &mut reply);
                if reveal {
                    self.reveal(self.spot, &mut reply);
                }
                reply.handled = true;
            }
            Input::Follow => reply.handled = true,
            Input::Pull { frames } => self.pull(frames, scene, &mut reply),
        }
        reply
    }

    fn hold_space(&mut self, held: bool) {
        self.space = held;
        self.view.on(viewport::Input::Space {
            held,
            claimed: false,
        });
    }

    fn look(&mut self, input: viewport::Input, reply: &mut Reply<K>) -> viewport::Effect {
        let effect = self.view.on(input);
        if let viewport::Effect::Changed(change) = effect {
            self.fit = false;
            // Revealing and then fitting is one change to the host.
            reply.changes.retain(|c| !matches!(c, Change::View(_)));
            reply.changes.push(Change::View(change.transform));
        }
        effect
    }

    /// Change the view from a wheel or pinch. A lasso, a move and a resize
    /// measure from where they began, so the view waits for them.
    fn roam(&mut self, input: viewport::Input, scene: &Scene<'_, K>, reply: &mut Reply<K>) {
        reply.handled = true;
        let free = match self.press {
            None | Some(pointer::Held::Pan { .. } | pointer::Held::Port { .. }) => true,
            Some(
                pointer::Held::Item { .. } | pointer::Held::Lasso { .. } | pointer::Held::Handle(_),
            ) => false,
        };
        if free {
            self.look(input, reply);
            self.sync(scene);
        }
    }

    fn fit(&mut self, items: &[Item<K>], reply: &mut Reply<K>) {
        let rects = items.iter().map(|item| self.rect(item));
        if let Some(rect) = rects.reduce(movement::union) {
            self.look(viewport::Input::Fit(rect, self.options.fit), reply);
        }
    }

    fn zoom(&mut self, zoom: Zoom, at: Option<Point>, scene: &Scene<'_, K>, reply: &mut Reply<K>) {
        let key = match zoom {
            Zoom::In => '+',
            Zoom::Out => '-',
            Zoom::Actual => '0',
            Zoom::Fit => {
                self.fit(scene.items, reply);
                reply.say = Some(format!("{}%", self.percent()));
                reply.handled = true;
                return;
            }
        };
        self.look(viewport::Input::Key { key, at }, reply);
        self.sync(scene);
        reply.say = Some(format!("{}%", self.percent()));
        reply.handled = true;
    }

    fn reveal(&mut self, rect: Rect, reply: &mut Reply<K>) {
        self.look(
            viewport::Input::Reveal(rect, self.options.fit.padding),
            reply,
        );
    }

    /// Select an item alone, or add it, and make it the current one.
    fn choose(&mut self, key: K, add: bool, items: &[Item<K>], reply: &mut Reply<K>) {
        if !self.holds(&key) {
            if !add {
                self.selected.clear();
            }
            self.selected.push(key.clone());
            reply.changes.push(Change::Select(self.selected.clone()));
        }
        if let Some(item) = items.iter().find(|item| item.key == key) {
            self.spot = item.rect;
        }
        self.current = Some(key);
    }

    fn set(&mut self, keys: Vec<K>, reply: &mut Reply<K>) {
        if self.selected != keys {
            self.selected = keys;
            reply.changes.push(Change::Select(self.selected.clone()));
        }
    }

    /// Every port in the coordinates of the pointer.
    fn ports(&self, items: &[Item<K>]) -> Vec<(End<K>, Rect)> {
        let mut ports = Vec::new();
        for item in items {
            for port in &item.ports {
                let [x, y] = self.view.to_screen(self.point(item, port));
                let end = End {
                    item: item.key.clone(),
                    port: port.key.clone(),
                };
                ports.push((end, [x, y, 0.0, 0.0]));
            }
        }
        ports
    }

    /// The items that move together, `first` in front so that it lands on the
    /// grid.
    fn movers(&self, first: Option<&K>, items: &[Item<K>]) -> Vec<movement::Item<K>> {
        let alone = first.filter(|key| !self.holds(key));
        let mut movers: Vec<_> = items
            .iter()
            .filter(|item| !item.locked)
            .filter(|item| match alone {
                Some(key) => &item.key == key,
                None => self.holds(&item.key),
            })
            .map(|item| {
                let [x, y, w, h] = item.rect;
                let mut mover = movement::Item::new(item.key.clone(), [x, y]);
                mover.bounds = self
                    .options
                    .bounds
                    .map(|[left, top, width, height]| [left, top, width - w, height - h]);
                mover
            })
            .collect();
        if let Some(at) = movers.iter().position(|item| Some(&item.key) == first) {
            movers.swap(0, at);
        }
        movers
    }

    /// Propose where the moved items go.
    fn drop(&mut self, items: &[Item<K>], reply: &mut Reply<K>) -> bool {
        let movers = self.movers(self.current.as_ref(), items);
        let Some(change) = self.movement.release(&movers) else {
            return false;
        };
        let first = change.positions.first();
        let label = first.map_or_else(String::new, |(key, _)| name(items, key));
        reply.say = change.message(&label);
        reply.changes.push(Change::Move(change.positions));
        true
    }

    fn resized(&mut self, items: &[Item<K>], reply: &mut Reply<K>) -> bool {
        let Some(change) = self.resize.finish() else {
            return false;
        };
        reply.say = Some(change.message(&name(items, &change.key)));
        reply.changes.push(Change::Resize(change.key, change.rect));
        true
    }

    fn linked(effect: connect::Effect<End<K>>, items: &[Item<K>], reply: &mut Reply<K>) {
        if let connect::Effect::Commit { from, to, .. } = effect {
            reply.say = Some(format!(
                "{} to {}.",
                end_name(items, &from),
                end_name(items, &to)
            ));
            reply.changes.push(Change::Link(from, to));
        }
    }

    fn hold(&mut self, item: &Item<K>, handle: Handle, at: Point) -> bool {
        let Some(limits) = item.resize else {
            return false;
        };
        self.resize.limits = Limits {
            bounds: limits.bounds.or(self.options.bounds),
            ..limits
        };
        self.resize.grid = Grid {
            scale: self.transform().zoom,
            ..self.options.grid
        };
        self.resize.begin(item.key.clone(), item.rect, handle, at)
    }
}

fn find<'a, K: PartialEq>(
    items: &'a [Item<K>],
    end: &End<K>,
) -> Option<(&'a Item<K>, &'a Port<K>)> {
    let item = items.iter().find(|item| item.key == end.item)?;
    let port = item.ports.iter().find(|port| port.key == end.port)?;
    Some((item, port))
}

fn name<K: PartialEq>(items: &[Item<K>], key: &K) -> String {
    let item = items.iter().find(|item| &item.key == key);
    item.map(|item| item.name.clone()).unwrap_or_default()
}

fn end_name<K: PartialEq>(items: &[Item<K>], end: &End<K>) -> String {
    find(items, end).map_or_else(String::new, |(item, port)| {
        format!("{} {}", item.name, port.name)
    })
}
