use std::hash::Hash;

use super::{Canvas, End, Grid, Handle, Item, Reply, Scene, Target, union};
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
        let whole = union(inside.into_iter().map(|item| item.rect));
        let grid = self.movement.grid;
        self.movement.snap(at, |_, offset| {
            movement::land(&movers, whole, others, offset, grid, within)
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
