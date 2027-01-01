//! Lists and grids that people arrange by dragging or with the keyboard. Keep
//! a [`Reorder`] in the view. [`Reorder::bind`] connects the list, and returns
//! its items for you to lay out.
//!
//! The app keeps the order. A drop hands it a [`Change`], and the items go back
//! unless the next render has the new order. [`sort_to`] applies one.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, EntityId, FocusHandle, GlobalElementId,
    InspectorElementId, KeyDownEvent, LayoutId, MouseButton, Pixels, Point, Role, SharedString,
    Stateful, Style, StyleRefinement, Window, div, point, prelude::*, px,
};
pub use leno::behavior::reorder::{Item, Orientation, Place, Proposal, Reason, sort_to};
use leno::{
    Ms, Rect,
    behavior::{
        auto_scroll::AutoScroll,
        reorder::{Grip, Key, KeyEvent, Message, Reorder as Core, ReorderOutcome, reorder_message},
        roving,
    },
};
use web_time::Instant;

use crate::{
    announcer::Announcer,
    drag::{Drag, Hold, Send, key, pair, pull, rect},
    held::{is_held, released},
    scroll_area::ScrollArea,
    spring::Spring,
};

/// How far an item may be from its place when it stops, in pixels.
const NEAR: f32 = 0.1;

const HELP: &str = "Press Space to pick up an item, the arrow keys to move it, Space to drop it \
                    and Escape to put it back.";

/// A new order for the app to apply. `value` holds every key.
pub type Change = Proposal<String, Vec<String>, Place>;

/// An item and its state.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub item: &'a Item,
    /// Its place in the order that shows now, from 0.
    pub index: usize,
    /// Whether it is picked up, alone or with others.
    pub moving: bool,
    /// Whether the keyboard is on it.
    pub focused: bool,
}

/// The list for one render. Every key is unique.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub items: &'a [Item],
    /// Match the layout that you give the items. A grid counts its columns
    /// itself once it is laid out.
    pub orientation: Orientation,
    /// The items that move together when one of them is picked up, such as the
    /// selected ones.
    pub group: &'a [String],
    /// Drag only by the handle that `face` places. Otherwise the whole item
    /// drags. A finger on it scrolls, and drags once it has rested.
    pub handle: bool,
    /// How long items take to make room, in seconds. Reduced motion skips it.
    pub motion: f32,
    pub rtl: bool,
    pub disabled: bool,
}

impl<'a> Options<'a> {
    pub fn new(id: &'a str, name: &'a str, items: &'a [Item]) -> Self {
        Self {
            id,
            name,
            items,
            orientation: Orientation::Vertical,
            group: &[],
            handle: false,
            motion: 0.,
            rtl: false,
            disabled: false,
        }
    }
}

type Accept<T> = Rc<dyn Fn(&T, &App) -> bool>;
type Apply<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// What the app does with a drop.
pub struct Handler<T = Change> {
    accept: Accept<T>,
    apply: Apply<T>,
}

impl<T> Clone for Handler<T> {
    fn clone(&self) -> Self {
        Self {
            accept: self.accept.clone(),
            apply: self.apply.clone(),
        }
    }
}

impl<T> Handler<T> {
    /// Apply each change to the data of the app, or leave the data to refuse it.
    pub fn new(apply: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        Self {
            accept: Rc::new(|_, _| true),
            apply: Rc::new(apply),
        }
    }

    /// Put everything back, and say so, when `accept` returns false.
    #[must_use]
    pub fn accept(mut self, accept: impl Fn(&T, &App) -> bool + 'static) -> Self {
        self.accept = Rc::new(accept);
        self
    }

    pub(crate) fn accepts(&self, change: &T, cx: &App) -> bool {
        (self.accept)(change, cx)
    }

    pub(crate) fn apply(&self, change: &T, window: &mut Window, cx: &mut App) {
        (self.apply)(change, window, cx);
    }
}

#[derive(Default)]
struct Laid {
    /// Every item in the order of the layout, relative to `origin`.
    rects: Vec<(String, Rect)>,
    origin: leno::Point,
    /// How far the view was scrolled then.
    scrolled: leno::Point,
}

struct State {
    focus: FocusHandle,
    focused: Cell<bool>,
    moves: RefCell<Core<String>>,
    group: RefCell<Vec<String>>,
    items: RefCell<Vec<Item>>,
    lit: RefCell<Option<String>>,
    /// Where the highlight was, for when its item goes away.
    at: Cell<usize>,
    hold: Hold,
    /// The held point of the dragged item, from its top left.
    grab: Cell<Option<leno::Point>>,
    laid: RefCell<Laid>,
    drawn: RefCell<HashMap<String, [Spring; 2]>>,
    /// Stays above the others while it settles.
    last: RefCell<Option<String>>,
    scroll: RefCell<AutoScroll<()>>,
    voice: Announcer,
    rtl: Cell<bool>,
    area: ScrollArea,
}

/// A clonable handle to one list: the item that is picked up, and the one that
/// keys act on.
#[derive(Clone)]
pub struct Reorder(Rc<State>);

impl Reorder {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Cell::default(),
            moves: RefCell::new(Core::new(Vec::new())),
            group: RefCell::default(),
            items: RefCell::default(),
            lit: RefCell::default(),
            at: Cell::default(),
            hold: Hold::default(),
            grab: Cell::default(),
            laid: RefCell::default(),
            drawn: RefCell::default(),
            last: RefCell::default(),
            scroll: RefCell::default(),
            voice: Announcer::default(),
            rtl: Cell::default(),
            area: ScrollArea::new("items", cx),
        }))
    }

    /// The scrolling of the list. Put the items inside [`ScrollArea::view`] to
    /// have a drag near an edge, and the keyboard, scroll them.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// Every key in the order that shows now, which a drag changes as it goes.
    pub fn order(&self) -> Vec<String> {
        self.0.moves.borrow().order().to_vec()
    }

    /// Whether an item is picked up, alone or with others.
    pub fn is_moving(&self, key: &str) -> bool {
        let moves = self.0.moves.borrow();
        let keys = moves.draft().map(|draft| &draft.keys);
        keys.is_some_and(|keys| keys.iter().any(|k| k == key))
    }

    /// The item that the next key acts on.
    pub fn highlight(&self) -> Option<String> {
        self.0.lit.borrow().clone()
    }

    /// Whether the list has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Put a picked up item back. Request a new frame after it.
    pub fn cancel(&self) {
        self.0.hold.end();
        let out = self.0.moves.borrow_mut().cancel();
        self.finish(out);
    }

    fn say(&self, message: &Message<String, Place>) {
        let items = self.0.items.borrow();
        let item = items.iter().find(|item| item.key == message.key);
        let label = item.map_or("", |item| item.label.as_str());
        self.0.voice.put(reorder_message(message, label));
    }

    fn finish(&self, out: ReorderOutcome<String>) -> Option<Change> {
        self.0.grab.set(None);
        self.0.scroll.borrow_mut().stop();
        if let Some(message) = &out.message {
            self.say(message);
        }
        out.proposal
    }

    fn drop_it(&self, handler: &Handler, window: &mut Window, cx: &mut App) {
        let change = self.0.moves.borrow().proposal();
        let fine = change.is_none_or(|change| handler.accepts(&change, cx));
        let out = {
            let mut moves = self.0.moves.borrow_mut();
            let out = moves.release_with(Ms::ZERO, |_| fine);
            // The app answers before the next render.
            moves.settle();
            out
        };
        if let Some(change) = self.finish(out) {
            handler.apply(&change, window, cx);
        }
    }

    /// Match the model to the items of this render.
    fn sync(&self, options: &Options<'_>, window: &Window) {
        let state = &self.0;
        let same = *state.items.borrow() == options.items;
        if !same {
            state.items.replace(options.items.to_vec());
        }
        state.rtl.set(options.rtl);
        if options.rtl {
            state.area.hold_right();
        }
        if *state.group.borrow() != options.group {
            state.group.replace(options.group.to_vec());
        }
        let left = {
            let mut moves = state.moves.borrow_mut();
            moves.options.orientation = options.orientation;
            let laid = state.laid.borrow();
            if !laid.rects.is_empty() {
                moves.measure(&laid.rects);
            }
            let held = options.items.iter().filter(|item| item.disabled);
            moves.options.disabled = held.map(|item| item.key.clone()).collect();
            if !same {
                let keys = options.items.iter().map(|item| item.key.clone());
                moves.sync(keys.collect(), Ms::ZERO);
            }
            if options.disabled {
                moves.cancel()
            } else if state.focus.is_focused(window) {
                ReorderOutcome::default()
            } else {
                moves.focus_left()
            }
        };
        if left.message.is_some() {
            self.finish(left);
        }
        if state.moves.borrow().draft().is_none() && state.grab.take().is_some() {
            // The dragged item is gone.
            state.hold.end();
            state.scroll.borrow_mut().stop();
        }
        self.recover();
    }

    /// Keep the highlight near its place when its item went away.
    fn recover(&self) {
        let moves = self.0.moves.borrow();
        let order = moves.order();
        let mut lit = self.0.lit.borrow_mut();
        let Some(key) = lit.as_ref() else {
            return;
        };
        let at = order.iter().position(|k| k == key);
        if at.is_none() {
            let near = self.0.at.get().min(order.len().saturating_sub(1));
            *lit = order.get(near).cloned();
        }
        self.0.at.set(at.unwrap_or(self.0.at.get()));
    }

    /// Give the list an ID. `face` draws an item and places its handle, and
    /// must not change size while the item moves. Lay out the returned items
    /// with a style, and put them inside the list.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        mut face: impl FnMut(Row<'_>, Div, &mut Window, &mut App) -> Div,
        handler: Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Items) {
        let state = &self.0;
        self.sync(&options, window);
        if options.disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        let focused = !options.disabled && self.is_focus_visible(window);
        if state.focused.replace(focused) != focused && focused {
            self.enter();
        }
        let page = window.current_view();
        let send = self.sender(handler.clone(), page);
        let order = self.order();
        let mut children = Vec::with_capacity(options.items.len());
        for item in options.items {
            let key = &item.key;
            let index = order.iter().position(|k| k == key).unwrap_or_default();
            let lit = state.lit.borrow().as_ref() == Some(key);
            let row = Row {
                item,
                index,
                moving: self.is_moving(key),
                focused: lit && focused,
            };
            let free = !item.disabled && !options.disabled;
            let mut handle = div();
            if free && options.handle {
                handle = state.hold.handle(state.hold.mouse(handle, key), key);
            }
            let name = format!("{}:{key}", options.id);
            let el = face(row, handle, window, cx)
                .id(SharedString::from(key.clone()))
                .debug_selector(move || name)
                .role(Role::ListItem)
                .aria_label(item.label.clone())
                .aria_position_in_set(index + 1)
                .aria_size_of_set(order.len())
                .when(lit, Stateful::aria_active_descendant)
                .when(row.moving, |el| el.aria_description("Picked up"))
                .when(!free, |el| el.aria_description("Disabled"));
            let el = if free && !options.handle {
                state.hold.whole(el, key, &send)
            } else {
                el
            };
            let (this, pressed) = (self.clone(), key.clone());
            let el = el.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                this.0.lit.replace(Some(pressed.clone()));
                cx.notify(page);
            });
            children.push((key.clone(), el.into_any_element()));
        }
        let element = element
            .role(Role::List)
            .aria_label(options.name.to_owned())
            .children(state.voice.urgent());
        let items = Items {
            list: self.clone(),
            children,
            send,
            live: !options.disabled,
            motion: options.motion,
            style: StyleRefinement::default(),
        };
        if options.disabled {
            return (element.aria_description("Disabled"), items);
        }
        let this = self.clone();
        let element = released(element)
            .aria_description(HELP)
            .track_focus(&state.focus)
            .on_key_down(move |event, window, cx| {
                if !window.default_prevented() && this.key(event, &handler, page, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        (element, items)
    }

    /// Light an item when the keyboard arrives.
    fn enter(&self) {
        if self.0.lit.borrow().is_none() {
            let first = self.0.moves.borrow().order().first().cloned();
            self.0.lit.replace(first);
        }
        self.reveal();
    }

    /// Returns whether the key is done here.
    fn key(
        &self,
        event: &KeyDownEvent,
        handler: &Handler,
        page: EntityId,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let state = &self.0;
        let stroke = &event.keystroke;
        let key = key(&stroke.key);
        if key == Key::Other {
            return false;
        }
        let repeats = matches!(key, Key::Space | Key::Enter | Key::Escape) && is_held(event, cx);
        if state.hold.at().is_some() {
            if key == Key::Escape {
                self.cancel();
                cx.notify(page);
            }
            return key == Key::Escape;
        }
        // Controls inside an item have keys of their own.
        if !state.focus.is_focused(window) {
            return false;
        }
        let event = KeyEvent {
            modified: stroke.modifiers.modified(),
            rtl: state.rtl.get(),
            ..key.into()
        };
        let held = state.moves.borrow().draft().is_some();
        if repeats {
            return held || key != Key::Enter;
        }
        if !held {
            return self.rove(event, page, cx);
        }
        if matches!(key, Key::Space | Key::Enter) {
            self.drop_it(handler, window, cx);
            cx.notify(page);
            return true;
        }
        let Some(lit) = self.highlight() else {
            return false;
        };
        let out = state.moves.borrow_mut().keydown(&lit, event, Ms::ZERO);
        let handling = out.handling;
        if out.message.is_some() {
            if let Some(message) = &out.message {
                self.say(message);
            }
            self.reveal();
            cx.notify(page);
        }
        handling.prevent_default() || handling.stop_propagation()
    }

    /// A key while nothing is picked up.
    fn rove(&self, event: KeyEvent, page: EntityId, cx: &mut App) -> bool {
        let Some(lit) = self.highlight() else {
            return false;
        };
        if event.key == Key::Space && !event.modified {
            self.gather(&lit);
            let out = self.0.moves.borrow_mut().keydown(&lit, event, Ms::ZERO);
            if let Some(message) = &out.message {
                self.say(message);
                self.0.last.replace(Some(lit));
            }
            cx.notify(page);
            return true;
        }
        let next = self.0.moves.borrow().neighbor(&lit, event).cloned();
        let Some(next) = next else {
            return false;
        };
        self.0.lit.replace(Some(next));
        self.reveal();
        cx.notify(page);
        true
    }

    /// An item outside the group moves alone.
    fn gather(&self, key: &String) {
        let group = self.0.group.borrow();
        let group = Some(&*group).filter(|group| group.contains(key));
        self.0.moves.borrow_mut().options.group = group.cloned().unwrap_or_default();
    }

    /// Scroll to the place of the lit item.
    fn reveal(&self) {
        let state = &self.0;
        let laid = state.laid.borrow();
        let moves = state.moves.borrow();
        let lit = state.lit.borrow();
        let Some(at) = laid
            .rects
            .iter()
            .position(|(key, _)| Some(key) == lit.as_ref())
        else {
            return;
        };
        let orientation = moves.options.orientation;
        let place = orientation.arranged(&laid.rects, moves.order(), state.rtl.get())[at];
        let view = rect(state.area.handle().bounds());
        for (axis, along) in [
            roving::Orientation::Horizontal,
            roving::Orientation::Vertical,
        ]
        .into_iter()
        .enumerate()
        {
            let reach = state.area.bar(along).reach();
            if reach <= 0. {
                continue;
            }
            let from = laid.origin[axis] - view[axis] + laid.scrolled[axis] + place[axis];
            let to = from + place[axis + 2];
            let now = state.area.offset(along);
            let next = now.max(to - view[axis + 2]).min(from).clamp(0., reach);
            state.area.set_offset(along, next);
        }
    }

    fn sender(&self, handler: Handler, page: EntityId) -> Send {
        let this = self.clone();
        Rc::new(move |drag, window, cx| {
            match drag {
                Drag::Start(key, from) => this.lift(&key, from, window),
                Drag::Move(to) => drop(this.carry(to)),
                Drag::Drop => this.drop_it(&handler, window, cx),
                Drag::Cancel => this.cancel(),
            }
            cx.notify(page);
        })
    }

    /// Start to drag the item that was pressed at `from`.
    fn lift(&self, key: &String, from: Point<Pixels>, window: &Window) {
        let state = &self.0;
        self.gather(key);
        // A press takes an item over from the keyboard.
        let before = state.moves.borrow_mut().cancel();
        drop(self.finish(before));
        let focused = state.focus.is_focused(window);
        let out = state.moves.borrow_mut().pointer_start(key, focused);
        let laid = state.laid.borrow();
        let rect = laid.rects.iter().find(|(k, _)| k == key);
        let (Some(message), Some((_, rect))) = (&out.message, rect) else {
            state.moves.borrow_mut().cancel();
            state.hold.end();
            return;
        };
        self.say(message);
        let drawn = state.drawn.borrow();
        let drawn = drawn
            .get(key)
            .map_or([0.; 2], |springs| springs.map(|spring| spring.value()));
        let from = pair(from);
        state.grab.set(Some([
            from[0] - laid.origin[0] - rect[0] - drawn[0],
            from[1] - laid.origin[1] - rect[1] - drawn[1],
        ]));
        state.lit.replace(Some(key.clone()));
        state.last.replace(Some(key.clone()));
    }

    fn grip(&self, to: Point<Pixels>) -> Option<Grip> {
        let [x, y] = self.0.laid.borrow().origin;
        let to = pair(to);
        let at = self.0.grab.get()?;
        let pointer = [to[0] - x, to[1] - y];
        Some(Grip { at, pointer })
    }

    /// Take the dragged item to the pointer. Returns whether the order changed.
    fn carry(&self, to: Point<Pixels>) -> bool {
        let Some(grip) = self.grip(to) else {
            return false;
        };
        let state = &self.0;
        let laid = state.laid.borrow();
        let rtl = state.rtl.get();
        let out = state.moves.borrow_mut().carry(&laid.rects, grip, rtl);
        if let Some(message) = &out.message {
            self.say(message);
        }
        out.message.is_some()
    }

    /// Scroll a list whose dragged item is near an edge.
    fn pull(&self, at: Point<Pixels>) -> bool {
        let state = &self.0;
        let orientation = state.moves.borrow().options.orientation;
        let along = match orientation {
            Orientation::Horizontal => roving::Orientation::Horizontal,
            Orientation::Vertical | Orientation::Grid { .. } => roving::Orientation::Vertical,
        };
        pull(&mut state.scroll.borrow_mut(), &state.area, along, at)
    }

    /// Take the boxes of a new layout. When the same items come in another
    /// order, each one goes on from where it was drawn.
    fn settle(&self, rects: Vec<(String, Rect)>, origin: leno::Point) {
        let state = &self.0;
        let mut laid = state.laid.borrow_mut();
        let mut drawn = state.drawn.borrow_mut();
        drawn.retain(|key, _| rects.iter().any(|(k, _)| k == key));
        let sorted = laid.rects.len() == rects.len()
            && !laid.rects.iter().zip(&rects).all(|(a, b)| a.0 == b.0);
        let old: HashMap<_, _> = laid.rects.drain(..).collect();
        if sorted && rects.iter().all(|(key, _)| old.contains_key(key)) {
            for (key, now) in &rects {
                let (Some(was), Some(springs)) = (old.get(key), drawn.get_mut(key)) else {
                    continue;
                };
                for (axis, spring) in springs.iter_mut().enumerate() {
                    spring.shift(was[axis] - now[axis]);
                }
            }
        }
        *laid = Laid {
            rects,
            origin,
            scrolled: [
                state.area.offset(roving::Orientation::Horizontal),
                state.area.offset(roving::Orientation::Vertical),
            ],
        };
    }

    /// Where to draw each item from its place in the layout, and whether one of
    /// them is still on its way.
    fn offsets(&self, motion: f32, now: Instant) -> (Vec<leno::Point>, bool) {
        let state = &self.0;
        let grip = state.hold.at().and_then(|at| self.grip(at));
        let laid = state.laid.borrow();
        let moves = state.moves.borrow();
        let targets = moves.offsets(&laid.rects, grip, state.rtl.get());
        let mut drawn = state.drawn.borrow_mut();
        let mut busy = false;
        let offsets = laid.rects.iter().zip(targets).map(|((key, _), target)| {
            let springs = drawn
                .entry(key.clone())
                .or_insert_with(|| target.map(Spring::new));
            // The item under the pointer stays there.
            let held = moves.dragging(key) && moves.draft().is_some_and(|draft| draft.key == *key);
            let seconds = if held { 0. } else { motion };
            for (spring, target) in springs.iter_mut().zip(target) {
                busy |= spring.step(target, seconds, NEAR, now);
            }
            springs.map(|spring| spring.value())
        });
        (offsets.collect(), busy)
    }

    /// The items from the bottom to the top.
    fn layers(&self, keys: &[(String, AnyElement)]) -> Vec<usize> {
        let moves = self.0.moves.borrow();
        let last = self.0.last.borrow();
        let order = moves.order();
        let held = moves.draft().map(|draft| &draft.key);
        let mut layers: Vec<_> = (0..keys.len()).collect();
        layers.sort_by_cached_key(|&at| {
            let key = &keys[at].0;
            let layer = if held == Some(key) {
                3
            } else if moves.moving(key) {
                2
            } else {
                u8::from(last.as_ref() == Some(key))
            };
            (layer, order.iter().position(|k| k == key))
        });
        layers
    }
}

impl gpui::Focusable for Reorder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

/// The items of a list. Lay them out with a style, such as `flex` and a gap.
/// They keep their layout while one of them moves, and are only drawn
/// elsewhere.
pub struct Items {
    list: Reorder,
    children: Vec<(String, AnyElement)>,
    send: Send,
    live: bool,
    motion: f32,
    style: StyleRefinement,
}

impl Styled for Items {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Element for Items {
    type RequestLayoutState = Vec<LayoutId>;
    /// The items from the bottom to the top.
    type PrepaintState = Vec<usize>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Vec<LayoutId>) {
        let items = self.children.iter_mut();
        let ids: Vec<_> = items
            .map(|(_, item)| item.request_layout(window, cx))
            .collect();
        let mut style = Style::default();
        style.refine(&self.style);
        (window.request_layout(style, ids.iter().copied(), cx), ids)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        ids: &mut Vec<LayoutId>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<usize> {
        let origin = pair(bounds.origin);
        let rects = self.children.iter().zip(ids).map(|((key, _), id)| {
            let [x, y, width, height] = rect(window.layout_bounds(*id));
            (key.clone(), [x - origin[0], y - origin[1], width, height])
        });
        let rects = rects.collect();
        self.list.settle(rects, origin);
        let mut again = false;
        if let Some(at) = self.list.0.hold.at() {
            again |= self.list.carry(at);
            again |= self.list.pull(at);
        }
        let motion = if cx.reduce_motion() { 0. } else { self.motion };
        let now = cx.background_executor().now();
        let (offsets, busy) = self.list.offsets(motion, now);
        if again || busy {
            window.request_animation_frame();
        }
        let layers = self.list.layers(&self.children);
        for &at in &layers {
            let [x, y] = offsets[at];
            window.with_element_offset(point(px(x), px(y)), |window| {
                self.children[at].1.prepaint(window, cx);
            });
        }
        layers
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        layers: &mut Vec<usize>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for &at in layers.iter() {
            self.children[at].1.paint(window, cx);
        }
        if self.live {
            self.list.0.hold.follow(&self.send, window);
        }
    }
}
