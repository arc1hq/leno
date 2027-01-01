use std::hash::Hash;

use super::{Canvas, End, Handle, Item, pointer::Held};
use crate::{Point, behavior::resize};

/// What is under a point. A press goes to exactly one of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target<K> {
    Surface,
    Item(K),
    Port(End<K>),
    Handle(Handle),
}

/// What the pointer should look like over the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    /// An open hand, before the view is dragged.
    Grab,
    Grabbing,
    Move,
    Resize(resize::Cursor),
    Link,
}

impl<K: Clone + Eq + Hash> Canvas<K> {
    /// Find what a press at a point would take. The handles of the selected
    /// item are in front, then items front to back, each with its ports. A port
    /// wins over the edge it sits on, and a corner wins over both.
    pub fn target(&self, at: Point, touch: bool, items: &[Item<K>]) -> Target<K> {
        let grow = if touch { 2.0 } else { 1.0 };
        let resizing = self.resizing(items);
        if let Some(item) = resizing {
            let handle = self.handle(item, at, grow);
            let corner = handle.filter(|handle| is_corner(*handle));
            if let Some(handle) = corner {
                return Target::Handle(handle);
            }
            if let Some(port) = self.port(item, at, grow) {
                return Target::Port(port);
            }
            if let Some(handle) = handle {
                return Target::Handle(handle);
            }
        }
        let point = self.to_canvas(at);
        for item in items.iter().rev() {
            if let Some(port) = self.port(item, at, grow) {
                return Target::Port(port);
            }
            let rect = self.rect(item);
            if (0..2).all(|i| point[i] >= rect[i] && point[i] < rect[i] + rect[i + 2]) {
                return Target::Item(item.key.clone());
            }
        }
        Target::Surface
    }

    fn port(&self, item: &Item<K>, at: Point, grow: f32) -> Option<End<K>> {
        if self.options.read_only {
            return None;
        }
        let reach = self.options.reach.port * grow;
        let distance = |spot: Point| {
            let [x, y] = self.view.to_screen(spot);
            (at[0] - x).hypot(at[1] - y)
        };
        item.ports
            .iter()
            .map(|port| (distance(self.point(item, port)), port))
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, port)| End {
                item: item.key.clone(),
                port: port.key.clone(),
            })
    }

    /// The handle under a point, corners first.
    fn handle(&self, item: &Item<K>, at: Point, grow: f32) -> Option<Handle> {
        let reach = self.options.reach.handle * grow;
        let [x, y, w, h] = self.rect(item);
        let [x, y] = self.view.to_screen([x, y]);
        let zoom = self.transform().zoom;
        let rect = [x, y, w * zoom, h * zoom];
        let over = |handle: &Handle| {
            let area = handle.area(rect, reach);
            (0..2).all(|i| at[i] >= area[i] && at[i] <= area[i] + area[i + 2])
        };
        Handle::AROUND.into_iter().rev().find(over)
    }

    pub fn cursor(&self, at: Point, items: &[Item<K>]) -> Cursor {
        match &self.press {
            Some(Held::Pan { .. }) => return Cursor::Grabbing,
            Some(Held::Handle(_)) => {
                if let Some(draft) = self.resize.draft() {
                    return Cursor::Resize(draft.handle.cursor());
                }
            }
            Some(Held::Port { .. }) => return Cursor::Link,
            Some(Held::Lasso { .. }) => return Cursor::Arrow,
            Some(Held::Item { .. }) => {
                return if self.movement.draft().is_some() {
                    Cursor::Move
                } else {
                    Cursor::Arrow
                };
            }
            None => {}
        }
        if self.space {
            return Cursor::Grab;
        }
        match self.target(at, false, items) {
            Target::Surface | Target::Item(_) => Cursor::Arrow,
            Target::Port(_) => Cursor::Link,
            Target::Handle(handle) => Cursor::Resize(handle.cursor()),
        }
    }
}

fn is_corner(handle: Handle) -> bool {
    match handle {
        Handle::NorthEast | Handle::NorthWest | Handle::SouthEast | Handle::SouthWest => true,
        Handle::North | Handle::East | Handle::South | Handle::West | Handle::Move => false,
    }
}
