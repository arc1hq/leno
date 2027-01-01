use std::hash::Hash;

use super::{
    Arrow, Canvas, Change, End, Grid, Handle, Item, Mode, Modifiers, Point, Reply, Scene, Zoom,
    end_name, name, pointer::count,
};
use crate::behavior::{
    connect,
    movement::{self, spoken},
    spatial, viewport,
};

/// A key that went down while the surface itself had the keyboard. Keys typed
/// into a field inside an item belong to the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Arrow(Arrow),
    PageUp,
    PageDown,
    Enter,
    Escape,
    Tab,
    Space,
    /// Delete or Backspace.
    Delete,
    /// Any other key that types a character.
    Char(char),
}

impl<K: Clone + Eq + Hash> Canvas<K> {
    pub(super) fn key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        scene: &Scene<'_, K>,
        reply: &mut Reply<K>,
    ) {
        if self.press.is_some() {
            // The pointer has the canvas. Only Escape takes it away.
            reply.handled = key != Key::Tab;
            if key == Key::Escape && self.stop() {
                reply.say = Some("Cancelled.".to_owned());
            }
            return;
        }
        reply.handled = match self.mode {
            Some(mode) => self.in_mode(mode, key, modifiers, scene, reply),
            None => self.plain(key, modifiers, scene, reply),
        };
    }

    fn plain(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        scene: &Scene<'_, K>,
        reply: &mut Reply<K>,
    ) -> bool {
        let Modifiers {
            shift,
            command,
            alt,
        } = modifiers;
        let items = scene.items;
        match key {
            Key::Arrow(arrow) if alt && !command => self.nudge(arrow, shift, items, reply),
            Key::Char('a' | 'A') if command && !alt && !shift => {
                let keys: Vec<_> = items.iter().map(|item| item.key.clone()).collect();
                reply.say = Some(count(keys.len()));
                self.current = self.current.take().or_else(|| keys.first().cloned());
                self.set(keys, reply);
                true
            }
            _ if alt || command => false,
            Key::Arrow(arrow) => {
                if self.space || items.is_empty() {
                    self.look(viewport::Input::Arrow { arrow, page: shift }, reply);
                } else {
                    self.step(arrow, shift, items, reply);
                }
                true
            }
            Key::PageUp | Key::PageDown => {
                let arrow = match (key == Key::PageUp, shift) {
                    (true, false) => Arrow::Up,
                    (false, false) => Arrow::Down,
                    (true, true) => Arrow::Left,
                    (false, true) => Arrow::Right,
                };
                self.look(viewport::Input::Arrow { arrow, page: true }, reply);
                true
            }
            Key::Enter => self.enter(shift, scene, reply),
            Key::Escape => {
                let any = !self.selected.is_empty();
                self.set(Vec::new(), reply);
                any
            }
            Key::Tab => false,
            Key::Space => {
                self.hold_space(true);
                true
            }
            Key::Delete => {
                let held = |item: &&Item<K>| self.holds(&item.key) && !item.locked;
                let keys: Vec<_> = items.iter().filter(held).collect();
                if keys.is_empty() || self.options.read_only {
                    return false;
                }
                reply.say = Some(match keys.as_slice() {
                    [item] => format!("{} deleted.", item.name),
                    items => format!("{} items deleted.", items.len()),
                });
                let keys = keys.into_iter().map(|item| item.key.clone()).collect();
                reply.changes.push(Change::Delete(keys));
                true
            }
            Key::Char(char) => self.letter(char, scene, reply),
        }
    }

    fn letter(&mut self, char: char, scene: &Scene<'_, K>, reply: &mut Reply<K>) -> bool {
        let zoom = match char {
            '+' | '=' => Zoom::In,
            '-' | '_' => Zoom::Out,
            '0' => Zoom::Actual,
            '1' => Zoom::Fit,
            'c' | 'C' => return self.link(None, scene, reply),
            _ => return false,
        };
        let at = self.pivot(scene.items);
        self.zoom(zoom, at, scene, reply);
        true
    }

    /// Zoom about the current item while it is in view.
    fn pivot(&self, items: &[Item<K>]) -> Option<Point> {
        let item = items
            .iter()
            .find(|item| Some(&item.key) == self.current.as_ref())?;
        let [x, y, w, h] = self.rect(item);
        let at = self.view.to_screen([x + w / 2.0, y + h / 2.0]);
        let surface = self.surface();
        let inside = (0..2).all(|i| at[i] >= surface[i] && at[i] <= surface[i] + surface[i + 2]);
        inside.then_some(at)
    }

    /// The selected item or the one in view nearest to the top left.
    pub(super) fn first(&self, items: &[Item<K>]) -> Option<K> {
        if let Some(key) = self.selected.first() {
            return Some(key.clone());
        }
        let corner = |item: &&Item<K>| item.rect[0] + item.rect[1];
        let near = |a: &&Item<K>, b: &&Item<K>| corner(a).total_cmp(&corner(b));
        let seen = items.iter().filter(|item| self.sees(item.rect));
        seen.min_by(near)
            .or_else(|| items.iter().min_by(near))
            .map(|item| item.key.clone())
    }

    fn step(&mut self, arrow: Arrow, add: bool, items: &[Item<K>], reply: &mut Reply<K>) {
        let current = items
            .iter()
            .find(|item| Some(&item.key) == self.current.as_ref());
        let next = match current {
            Some(from) => {
                let rects: Vec<_> = items.iter().map(|item| item.rect).collect();
                spatial::nearest_in_direction(from.rect, &rects, arrow)
                    .and_then(|at| items.get(at))
                    .map(|item| item.key.clone())
            }
            None => self.first(items),
        };
        // With nowhere to go, the arrow at least selects what it is on.
        let Some(key) = next.or_else(|| self.current.clone()) else {
            return;
        };
        if !add && self.selected.as_slice() != std::slice::from_ref(&key) {
            self.selected.clear();
        }
        self.choose(key, add, items, reply);
        if add {
            reply.say = Some(count(self.selected.len()));
        }
        self.reveal(self.spot, reply);
    }

    /// The offset for one more arrow press from where the moved items are now.
    fn stride(&self, movers: &[movement::Item<K>], arrow: Arrow, large: bool) -> Point {
        let now = self.movement.draft().map_or([0.0; 2], |draft| draft.offset);
        let [x, y] = self.options.grid.nudge(arrow, large);
        let to = movement::together(movers, [now[0] + x, now[1] + y], self.options.grid);
        // Only the axis of the arrow may snap to the grid.
        std::array::from_fn(|i| {
            if [x, y][i] == 0.0 {
                0.0
            } else {
                to[i] - now[i]
            }
        })
    }

    fn nudge(
        &mut self,
        arrow: Arrow,
        large: bool,
        items: &[Item<K>],
        reply: &mut Reply<K>,
    ) -> bool {
        if self.options.read_only {
            return false;
        }
        let movers = self.movers(self.subject(), items);
        if !self.movement.begin([0.0; 2], &movers) {
            return false;
        }
        let by = self.stride(&movers, arrow, large);
        self.movement.push(by);
        if self.drop(items, reply) {
            // The host may refuse, and then the view stays.
            self.chase = self.current.clone().map(|key| (key, Some(self.spot)));
        }
        true
    }

    /// Keep what a mode changes in view.
    fn follow(&mut self, items: &[Item<K>], reply: &mut Reply<K>) {
        let current = self.current.as_ref();
        if let Some(item) = items.iter().find(|item| Some(&item.key) == current) {
            self.reveal(self.rect(item), reply);
        }
    }

    /// What keys change: the selection, or the current item without one.
    fn subject(&self) -> Option<&K> {
        self.current
            .as_ref()
            .filter(|key| self.selected.is_empty() || self.holds(key))
    }

    fn enter(&mut self, resize: bool, scene: &Scene<'_, K>, reply: &mut Reply<K>) -> bool {
        if self.options.read_only {
            return false;
        }
        let items = scene.items;
        if self.selected.is_empty()
            && let Some(key) = self.current.clone()
        {
            self.choose(key, false, items, reply);
        }
        if resize {
            let Some(item) = self.resizing(items) else {
                return false;
            };
            if !self.hold(item, Handle::SouthEast, [0.0; 2]) {
                return false;
            }
            self.mode = Some(Mode::Resize);
            reply.say = Some(format!(
                "Resizing {}. Arrow keys change the size, Enter keeps it, Escape puts it back.",
                item.name
            ));
            return true;
        }
        let movers = self.movers(self.subject(), items);
        if !self.movement.begin([0.0; 2], &movers) {
            return false;
        }
        self.mode = Some(Mode::Move);
        let subject = match movers.as_slice() {
            [one] => name(items, &one.key),
            many => format!("{} items", many.len()),
        };
        reply.say = Some(format!(
            "Moving {subject}. Arrow keys move, Enter keeps the place, Escape puts it back."
        ));
        true
    }

    /// Start a link from a port of the current item that has somewhere to go.
    /// `after` is the port to leave for the next one.
    fn link(&mut self, after: Option<End<K>>, scene: &Scene<'_, K>, reply: &mut Reply<K>) -> bool {
        let items = scene.items;
        let current = self.current.as_ref();
        let Some(item) = items.iter().find(|item| Some(&item.key) == current) else {
            return false;
        };
        if self.options.read_only || item.ports.is_empty() {
            return false;
        }
        let used = after.and_then(|end| item.ports.iter().position(|port| port.key == end.port));
        let (before, rest) = item.ports.split_at(used.map_or(0, |at| at + 1));
        let all = self.ports(items);
        for port in rest.iter().chain(before) {
            let end = End {
                item: item.key.clone(),
                port: port.key.clone(),
            };
            let started =
                self.connect
                    .start(end.clone(), connect::Start::Keyboard, &all, |a, b| {
                        (scene.joins)(a, b)
                    });
            if matches!(started, connect::Effect::Start(_)) {
                self.mode = Some(Mode::Link);
                reply.say = Some(format!(
                    "Linking from {}. Arrow keys choose where to, Enter links, Escape stops.",
                    end_name(items, &end)
                ));
                return true;
            }
        }
        reply.say = Some("Nothing to link to.".to_owned());
        true
    }

    fn in_mode(
        &mut self,
        mode: Mode,
        key: Key,
        modifiers: Modifiers,
        scene: &Scene<'_, K>,
        reply: &mut Reply<K>,
    ) -> bool {
        let items = scene.items;
        match key {
            Key::Escape => {
                self.stop();
                // The view went along, and the item is back where it was.
                self.follow(items, reply);
                reply.say = Some("Cancelled.".to_owned());
                true
            }
            Key::Tab => {
                self.stop();
                reply.say = Some("Cancelled.".to_owned());
                false
            }
            Key::Char('+' | '=' | '-' | '_' | '0') if !modifiers.command && !modifiers.alt => {
                let Key::Char(char) = key else {
                    return false;
                };
                self.letter(char, scene, reply)
            }
            _ if modifiers.command => false,
            Key::Arrow(arrow) => {
                match mode {
                    Mode::Move => self.push(arrow, modifiers.shift, items, reply),
                    Mode::Resize => self.stretch(arrow, modifiers.shift, items, reply),
                    Mode::Link => self.aim(arrow, items, reply),
                }
                true
            }
            Key::Char('c' | 'C') if mode == Mode::Link => {
                let from = self.connect.draft().map(|draft| draft.from.clone());
                self.stop();
                self.link(from, scene, reply)
            }
            Key::Enter => {
                self.finish(mode, items, reply);
                true
            }
            Key::Space if mode == Mode::Link => {
                self.finish(mode, items, reply);
                true
            }
            Key::PageUp | Key::PageDown | Key::Space | Key::Delete | Key::Char(_) => true,
        }
    }

    fn push(&mut self, arrow: Arrow, large: bool, items: &[Item<K>], reply: &mut Reply<K>) {
        let movers = self.movers(self.subject(), items);
        let by = self.stride(&movers, arrow, large);
        self.movement.push(by);
        self.follow(items, reply);
        let first = movers.first().and_then(|mover| {
            let [dx, dy] = self.movement.offset(&mover.key)?;
            Some([mover.position[0] + dx, mover.position[1] + dy])
        });
        reply.say = first.map(|[x, y]| format!("{}, {}", spoken(x), spoken(y)));
    }

    fn stretch(&mut self, arrow: Arrow, large: bool, items: &[Item<K>], reply: &mut Reply<K>) {
        let by = Grid::nudge(self.options.grid, arrow, large);
        self.resize.push(by);
        self.follow(items, reply);
        reply.say = self.resize.draft().map(|draft| {
            let [_, _, w, h] = draft.rect;
            format!("{} by {}", spoken(w), spoken(h))
        });
    }

    fn aim(&mut self, arrow: Arrow, items: &[Item<K>], reply: &mut Reply<K>) {
        if let connect::Effect::Target(end) = self.connect.on(connect::Input::Arrow(arrow)) {
            reply.say = Some(end_name(items, &end));
            if let Some(item) = items.iter().find(|item| item.key == end.item) {
                self.reveal(item.rect, reply);
            }
        }
    }

    fn finish(&mut self, mode: Mode, items: &[Item<K>], reply: &mut Reply<K>) {
        let changed = match mode {
            Mode::Move => self.drop(items, reply),
            Mode::Resize => self.resized(items, reply),
            Mode::Link => {
                let effect = self.connect.on(connect::Input::Enter);
                if self.connect.active() {
                    // No port was chosen yet.
                    return;
                }
                Self::linked(effect, items, reply);
                true
            }
        };
        self.mode = None;
        // A refused item goes back, maybe to where the view was before.
        self.chase = self.current.clone().map(|key| (key, None));
        if !changed {
            reply.say = Some("Nothing changed.".to_owned());
        }
    }
}
