use std::hash::Hash;

use super::{Canvas, End, Grid, Handle, Item, Reply, Scene, Target, auto_scroll};
use crate::{
    Point, Rect,
    behavior::{connect, lasso, movement, viewport},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    #[default]
    Primary,
    Middle,
    Touch,
}

/// A press on the surface or anything in it, in the coordinates of
/// [`Input::Surface`](super::Input::Surface). Leave out presses that a control
/// inside an item took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    pub id: u64,
    pub at: Point,
    pub button: Button,
    /// Shift, or the key that adds to a selection on this system.
    pub add: bool,
}

/// The one behavior that a press went to.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Held<K> {
    /// Clear the selection if the press turns out to be a tap.
    Pan {
        tap: bool,
    },
    Lasso {
        add: bool,
    },
    /// `was` is whether the item was selected before the press.
    Item {
        key: K,
        add: bool,
        was: bool,
    },
    Port(End<K>),
    Handle(K),
}

/// The press that is held, for the frames in which the pointer rests.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pull {
    id: u64,
    from: Point,
    at: Point,
    even: bool,
    free: bool,
}

impl<K> Held<K> {
    pub(super) fn key(&self) -> Option<&K> {
        match self {
            Self::Item { key, .. } | Self::Handle(key) => Some(key),
            Self::Port(end) => Some(&end.item),
            Self::Pan { .. } | Self::Lasso { .. } => None,
        }
    }
}

impl<K: Clone + Eq + Hash> Canvas<K> {
    pub(super) fn down(&mut self, press: Press, scene: &Scene<'_, K>, reply: &mut Reply<K>) {
        reply.handled = true;
        let Press {
            id,
            at,
            button,
            add,
        } = press;
        if let Some(held) = &self.press {
            // A second finger turns a pan into a pinch. Anything else has one pointer.
            if matches!(held, Held::Pan { .. }) {
                self.pan(id, at, false, reply);
            }
            return;
        }
        if self.mode.is_some() {
            self.stop();
        }
        self.pull = Some(Pull {
            id,
            from: at,
            at,
            even: false,
            free: false,
        });
        if self.space || button == Button::Middle {
            self.pan(id, at, false, reply);
            return;
        }
        let items = scene.items;
        match self.target(at, button == Button::Touch, items) {
            Target::Surface if button == Button::Touch => self.pan(id, at, true, reply),
            Target::Surface => {
                let [left, top, ..] = self.surface();
                let frames = items.iter().map(|item| {
                    let [x, y, w, h] = self.frame(item.rect);
                    (item.key.clone(), [x + left, y + top, w, h])
                });
                let frames: Vec<(K, Rect)> = frames.collect();
                self.lasso
                    .begin(id, [left, top], at, frames, &self.selected, add);
                self.press = Some(Held::Lasso { add });
            }
            Target::Item(key) => {
                let was = self.holds(&key);
                self.choose(key.clone(), add, items, reply);
                let locked = items.iter().any(|item| item.key == key && item.locked);
                if !locked && !self.options.read_only {
                    let movers = self.movers(Some(&key), items);
                    self.movement.grid = Grid {
                        scale: self.transform().zoom,
                        ..self.options.grid
                    };
                    self.movement.begin(at, &movers);
                }
                self.press = Some(Held::Item { key, add, was });
            }
            Target::Port(end) => {
                let ports = self.ports(items);
                let start = connect::Start::Pointer { id, at };
                self.connect
                    .start(end.clone(), start, &ports, |a, b| (scene.joins)(a, b));
                self.press = Some(Held::Port(end));
            }
            Target::Handle(handle) => self.grip(handle, at, items),
        }
    }

    fn grip(&mut self, handle: Handle, at: Point, items: &[Item<K>]) {
        let Some(item) = self.resizing(items) else {
            return;
        };
        if self.hold(item, handle, at) {
            self.press = Some(Held::Handle(item.key.clone()));
        }
    }

    fn pan(&mut self, id: u64, at: Point, tap: bool, reply: &mut Reply<K>) {
        let down = viewport::Input::Down {
            id,
            at,
            middle: true,
            over_item: false,
        };
        self.look(down, reply);
        self.press = Some(Held::Pan { tap });
    }

    pub(super) fn moved(
        &mut self,
        id: u64,
        at: Point,
        even: bool,
        free: bool,
        scene: &Scene<'_, K>,
        reply: &mut Reply<K>,
    ) {
        reply.handled = self.press.is_some();
        if let Some(pull) = self.pull.as_mut().filter(|pull| pull.id == id) {
            (pull.at, pull.even, pull.free) = (at, even, free);
        }
        match self.press {
            None => {}
            Some(Held::Pan { .. }) => {
                self.look(viewport::Input::Move { id, at }, reply);
            }
            Some(Held::Lasso { .. }) => {
                self.lasso.on(lasso::Input::Move { pointer: id, at });
            }
            Some(Held::Item { .. }) => self.carry(at, free, scene.items),
            Some(Held::Handle(_)) => {
                if self.resize.update(at, even) {
                    self.resize.settle();
                }
            }
            Some(Held::Port(_)) => {
                self.connect.on(connect::Input::Move { id, at });
            }
        }
    }

    /// How far the view goes in one frame while the pointer holds something near
    /// an edge. Something picked up there stays until it goes further out.
    pub(super) fn tug(&self) -> Option<Point> {
        let held = match self.press.as_ref()? {
            Held::Pan { .. } => false,
            Held::Lasso { .. } => self.lasso.draft().is_some(),
            Held::Item { .. } => self.movement.draft().is_some(),
            Held::Handle(_) => self.resize.draft().is_some(),
            Held::Port(_) => self.connect.active(),
        };
        let pull = self.pull.filter(|_| held)?;
        let surface = self.surface();
        let by = std::array::from_fn(|i| {
            let (start, end) = (surface[i], surface[i] + surface[i + 2]);
            let by = auto_scroll::velocity(
                pull.at[i],
                start,
                end,
                auto_scroll::EDGE,
                auto_scroll::SPEED,
            );
            if by * (pull.at[i] - pull.from[i]) > 0.0 {
                by
            } else {
                0.0
            }
        });
        by.iter().any(|by| by.abs() > 0.0).then_some(by)
    }

    /// Move the view under the pointer, and take along what it holds.
    pub(super) fn pull(&mut self, frames: f32, scene: &Scene<'_, K>, reply: &mut Reply<K>) {
        let (Some(by), Some(pull)) = (self.tug(), self.pull) else {
            return;
        };
        let before = self.transform().offset;
        // After a pause, a view that catches up would leap.
        let by = by.map(|by| -by * frames.clamp(0.0, 3.0));
        self.look(viewport::Input::Pan(by), reply);
        let after = self.transform().offset;
        let by = [after[0] - before[0], after[1] - before[1]];
        self.lasso.shift(by);
        self.movement.shift(by);
        self.resize.shift(by);
        self.sync(scene);
        self.moved(pull.id, pull.at, pull.even, pull.free, scene, reply);
    }

    /// Move the held items to the pointer, onto the grid and then onto guides.
    fn carry(&mut self, at: Point, free: bool, items: &[Item<K>]) {
        let Some(key) = self.press.as_ref().and_then(Held::key) else {
            return;
        };
        let movers = self.movers(Some(key), items);
        let (inside, outside): (Vec<_>, Vec<_>) = items
            .iter()
            .partition(|item| movers.iter().any(|mover| mover.key == item.key));
        let within = if free { 0.0 } else { self.options.align };
        let within = within / self.transform().zoom;
        let others: Vec<Rect> = outside
            .into_iter()
            .map(|item| item.rect)
            .filter(|rect| self.sees(*rect))
            .collect();
        let held = inside.into_iter().map(|item| item.rect);
        let grid = self.movement.grid;
        self.movement.snap(at, |_, offset| {
            movement::land(&movers, held, others, offset, grid, within)
        });
    }

    pub(super) fn up(&mut self, id: u64, scene: &Scene<'_, K>, reply: &mut Reply<K>) {
        reply.handled = self.press.is_some();
        let items = scene.items;
        match self.press.take() {
            None => {}
            Some(Held::Pan { tap }) => {
                let effect = self.look(viewport::Input::Up(id), reply);
                let moved = viewport::Effect::Release {
                    id,
                    suppress_click: false,
                } != effect;
                if self.view.held() {
                    self.press = Some(Held::Pan { tap: false });
                } else if tap && !moved {
                    self.set(Vec::new(), reply);
                }
            }
            Some(Held::Lasso { add }) => match self.lasso.on(lasso::Input::Up(id)) {
                lasso::Effect::Select(keys) => {
                    reply.say = Some(count(keys.len()));
                    self.current = keys.last().cloned().or_else(|| self.current.take());
                    self.set(keys, reply);
                }
                lasso::Effect::Click if !add => self.set(Vec::new(), reply),
                lasso::Effect::Click
                | lasso::Effect::Pass
                | lasso::Effect::Capture(_)
                | lasso::Effect::Drawing
                | lasso::Effect::Cancelled
                | lasso::Effect::Rejected => {}
            },
            Some(Held::Item { key, add, was }) => {
                let dragged = self.movement.draft().is_some();
                if !self.drop(items, reply) && !dragged && was {
                    let keys = if add {
                        let keep = self.selected.iter().filter(|held| **held != key);
                        keep.cloned().collect()
                    } else {
                        vec![key]
                    };
                    self.set(keys, reply);
                }
            }
            Some(Held::Handle(_)) => {
                self.resized(items, reply);
            }
            Some(Held::Port(_)) => {
                let effect = self.connect.on(connect::Input::Up(id));
                Self::linked(effect, items, reply);
            }
        }
    }
}

pub(super) fn count(selected: usize) -> String {
    match selected {
        0 => "Nothing selected.".to_owned(),
        count => format!("{count} selected."),
    }
}
