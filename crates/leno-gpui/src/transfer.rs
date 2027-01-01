//! Columns of cards that move by pointer and keyboard. Keep a [`Board`] in the
//! view. It holds the current card, the selection and the move in progress.
//! The host keeps the cards, and saves each [`Event::Move`] it agrees with.
//! [`Board::layout`] gives the parts of one render.

mod placed;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    time::Duration,
};

use gpui::{
    App, Bounds, Deferred, DispatchPhase, Div, EntityId, FocusHandle, InteractiveElement,
    KeyDownEvent, LongPressEvent, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role,
    SharedString, Stateful, Task, TouchPhase, Window, accesskit::Live, canvas, deferred, div,
    point, prelude::*, px, size,
};
use leno::{
    Ms, Rect,
    behavior::{
        auto_scroll::{AutoScroll, Inset, Scroller},
        drag::{Preview, THRESHOLD, threshold},
        reorder::{Handling, Key, KeyEvent},
    },
    pattern::board::{Board as Core, Event as Step, transfer_message},
};
use web_time::Instant;

pub use placed::Placed;

use crate::{
    held::{is_held, released},
    scroll_area::{Orientation, ScrollArea},
};

/// A finished move. `value` has the keys of every column as they would be.
pub type Change = leno::pattern::board::Change<SharedString, SharedString>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Unique across the board.
    pub key: SharedString,
    /// The name that is announced.
    pub label: SharedString,
    pub disabled: bool,
}

impl Card {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub key: SharedString,
    pub title: SharedString,
    pub cards: Vec<Card>,
}

impl Column {
    pub fn new(
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        cards: impl IntoIterator<Item = Card>,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            cards: cards.into_iter().collect(),
        }
    }
}

/// What the host should do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A card was clicked, or Enter was pressed on it.
    Open(SharedString),
    /// Save a move. Without it in the next columns the cards go back after a
    /// second. [`Board::refuse`] puts them back at once.
    Move(Change),
}

pub type Handler = Rc<dyn Fn(Event, &mut Window, &mut App)>;

/// Whether a column, the second key, takes a card.
pub type Accepts = Rc<dyn Fn(&str, &str) -> bool>;

/// The board for one render.
pub struct Options {
    pub name: SharedString,
    pub columns: Vec<Column>,
    /// Lay the columns out from the right as well.
    pub rtl: bool,
    pub disabled: bool,
    /// Without this every column takes every card.
    pub accepts: Option<Accepts>,
    pub on_event: Handler,
}

/// A card that a pointer pressed.
#[derive(Clone, Debug)]
struct Press {
    key: SharedString,
    from: leno::Point,
    at: leno::Point,
    preview: Preview,
    /// Whether it moved far enough to be a drag.
    dragged: bool,
}

struct State {
    focus: FocusHandle,
    focused: Cell<bool>,
    lit: Cell<bool>,
    core: RefCell<Core<SharedString, SharedString>>,
    columns: RefCell<Vec<Column>>,
    page: Cell<Option<EntityId>>,
    area: ScrollArea,
    /// Whether the first frame was drawn.
    shown: Cell<bool>,
    lanes: RefCell<HashMap<SharedString, Lane>>,
    places: RefCell<HashMap<SharedString, placed::Place>>,
    press: RefCell<Option<Press>>,
    pull: RefCell<AutoScroll<Option<SharedString>>>,
    /// The last announcement, with a number that makes it a new one.
    said: RefCell<(usize, SharedString)>,
    due: Cell<Option<Ms>>,
    timer: RefCell<Option<Task<()>>>,
    origin: Instant,
}

#[derive(Clone)]
struct Lane {
    area: ScrollArea,
    bounds: Bounds<Pixels>,
}

/// A clonable handle to the current card, the selection and the scrolling.
#[derive(Clone)]
pub struct Board(Rc<State>);

impl Board {
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Cell::default(),
            lit: Cell::default(),
            core: RefCell::default(),
            columns: RefCell::default(),
            page: Cell::default(),
            area: ScrollArea::new("columns", cx),
            shown: Cell::default(),
            lanes: RefCell::default(),
            places: RefCell::default(),
            press: RefCell::default(),
            pull: RefCell::default(),
            said: RefCell::default(),
            due: Cell::default(),
            timer: RefCell::default(),
            origin: cx.background_executor().now(),
        }))
    }

    /// The card that the next key acts on.
    pub fn current(&self) -> Option<SharedString> {
        self.0.core.borrow().current().cloned()
    }

    /// The selected cards, which move together.
    pub fn selected(&self) -> Vec<SharedString> {
        self.0.core.borrow().selected().to_vec()
    }

    /// Replace the selection. Request a new frame after it.
    pub fn select<K: Into<SharedString>>(&self, keys: impl IntoIterator<Item = K>) {
        let keys = keys.into_iter().map(Into::into).collect();
        self.0.core.borrow_mut().select(keys);
    }

    /// The sideways scrolling of the board.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// The scrolling of one column, once it was laid out.
    pub fn column_area(&self, column: &str) -> Option<ScrollArea> {
        let lanes = self.0.lanes.borrow();
        lanes.get(column).map(|lane| lane.area.clone())
    }

    /// Whether the board has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Put back every move that the host has not saved, in the handler or later.
    pub fn refuse(&self, window: &mut Window, cx: &mut App) {
        let steps = self.0.core.borrow_mut().refuse();
        self.tell(steps);
        self.wait(window, cx);
        self.draw(cx);
    }

    fn draw(&self, cx: &mut App) {
        if let Some(page) = self.0.page.get() {
            cx.notify(page);
        }
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.duration_since(self.0.origin).as_secs_f64())
    }

    /// Match the model to the columns of this render.
    pub fn layout(&self, options: Options, window: &mut Window, cx: &mut App) -> Parts {
        let state = &self.0;
        let Options {
            name,
            columns,
            rtl,
            disabled,
            accepts,
            on_event,
        } = options;
        state.page.set(Some(window.current_view()));
        self.measure(&columns, cx);
        let lists = columns.iter().map(|column| {
            let keys = column.cards.iter().map(|card| card.key.clone());
            (column.key.clone(), keys.collect())
        });
        let lists = lists.collect();
        let fixed = columns.iter().flat_map(|column| &column.cards);
        let fixed = fixed.filter(|card| disabled || card.disabled);
        let fixed = fixed.map(|card| card.key.clone()).collect();
        state.columns.replace(columns);
        let now = self.now(cx);
        let steps = {
            let mut core = state.core.borrow_mut();
            core.accept(move |card, column| {
                accepts.as_ref().is_none_or(|takes| takes(card, column))
            });
            core.sync(lists, fixed, now)
        };
        self.tell(steps);
        if disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        self.follow_focus(window);
        if !state.shown.replace(true) && rtl {
            // The first column is at the right end.
            state.area.handle().scroll_to_item(0);
        }
        self.pull(window);
        self.wait(window, cx);
        Parts(Rc::new(Bound {
            board: self.clone(),
            name,
            rtl,
            disabled,
            on_event,
        }))
    }

    /// Keep a place for each column and card that exists.
    fn measure(&self, columns: &[Column], cx: &App) {
        let mut lanes = self.0.lanes.borrow_mut();
        lanes.retain(|key, _| columns.iter().any(|column| column.key == *key));
        for column in columns {
            let lane = || Lane {
                area: ScrollArea::new(column.key.clone(), cx),
                bounds: Bounds::default(),
            };
            lanes.entry(column.key.clone()).or_insert_with(lane);
        }
        let cards = || columns.iter().flat_map(|column| &column.cards);
        let mut places = self.0.places.borrow_mut();
        places.retain(|key, _| cards().any(|card| card.key == *key));
    }

    fn follow_focus(&self, window: &Window) {
        let state = &self.0;
        let focused = state.focus.is_focused(window);
        let lit = self.is_focus_visible(window);
        if state.focused.replace(focused) && !focused {
            let steps = state.core.borrow_mut().blur();
            self.tell(steps);
        }
        // A pointer already picks its own card, so nothing scrolls below it.
        if !state.lit.replace(lit) && lit {
            let steps = state.core.borrow_mut().focus();
            self.tell(steps);
        }
    }

    /// Scroll and announce. Returns what the host has to hear.
    fn tell(&self, steps: Vec<Step<SharedString, SharedString>>) -> Vec<Event> {
        let mut events = Vec::new();
        for step in steps {
            match step {
                Step::Show(card) => self.show(&card),
                Step::Say(message) => {
                    let columns = self.0.columns.borrow();
                    let label = columns
                        .iter()
                        .flat_map(|column| &column.cards)
                        .find(|card| card.key == message.key)
                        .map_or_else(|| message.key.clone(), |card| card.label.clone());
                    let to = &message.place.to;
                    let title = columns.iter().find(|column| column.key == *to);
                    let title = title.map_or_else(|| to.clone(), |column| column.title.clone());
                    let mut said = self.0.said.borrow_mut();
                    *said = (
                        said.0.wrapping_add(1),
                        transfer_message(&message, &label, &title).into(),
                    );
                }
                Step::Open(card) => events.push(Event::Open(card)),
                Step::Move(change) => events.push(Event::Move(change)),
            }
        }
        events
    }

    fn show(&self, card: &SharedString) {
        let core = self.0.core.borrow();
        for (at, (column, cards)) in core.lists().iter().enumerate() {
            if let Some(row) = cards.iter().position(|key| key == card) {
                self.0.area.handle().scroll_to_item(at);
                if let Some(lane) = self.0.lanes.borrow().get(column) {
                    lane.area.handle().scroll_to_item(row);
                }
            }
        }
    }

    /// Wait for the host to save a move.
    fn wait(&self, window: &Window, cx: &App) {
        let due = self.0.core.borrow().wake_at();
        if self.0.due.replace(due) == due {
            return;
        }
        let timer = due.map(|due| {
            let left = (due.as_secs() - self.now(cx).as_secs()).max(0.);
            let board = Rc::downgrade(&self.0);
            window.spawn(cx, async move |cx| {
                let timer = cx
                    .background_executor()
                    .timer(Duration::from_secs_f64(left));
                timer.await;
                cx.update(|window, cx| wake(&board, due, window, cx)).ok();
            })
        });
        self.0.timer.replace(timer);
    }

    /// Whether a pointer holds cards now.
    fn dragging(&self) -> bool {
        self.0.core.borrow().dragging()
    }

    /// Move what the pointer holds to where it is, by what was drawn last.
    fn drag(&self) {
        let state = &self.0;
        let at = state.press.borrow().as_ref().map(|press| press.at);
        let Some(at) = at else { return };
        let steps = {
            let (lanes, places) = (state.lanes.borrow(), state.places.borrow());
            let mut core = state.core.borrow_mut();
            core.drag(
                self.inside(at),
                |column| lanes.get(column).map(|lane| rect(lane.bounds)),
                |card| places.get(card).map(|place| rect(place.bounds)),
            )
        };
        self.tell(steps);
    }

    /// The nearest point where the board shows. Columns scrolled out of view
    /// take nothing.
    fn inside(&self, [x, y]: leno::Point) -> leno::Point {
        let [left, top, width, height] = rect(self.0.area.handle().bounds());
        [
            x.clamp(left, left + width.max(0.)),
            y.clamp(top, top + height.max(0.)),
        ]
    }

    /// Scroll the column and the board while a card is held near an edge.
    fn pull(&self, window: &Window) {
        let state = &self.0;
        if !self.dragging() {
            state.pull.borrow_mut().stop();
            // What was held went away.
            state.press.borrow_mut().take_if(|press| press.dragged);
            return;
        }
        // The last frame shows what is under the pointer after it scrolled.
        self.drag();
        let Some(at) = state.press.borrow().as_ref().map(|press| press.at) else {
            return;
        };
        let at = self.inside(at);
        let lanes = state.lanes.borrow();
        let hit = lanes.iter().find(|(_, lane)| {
            let [left, _, width, _] = rect(lane.bounds);
            (left..=left + width).contains(&at[0])
        });
        let scroller = |key, parent, area: &ScrollArea| Scroller {
            key,
            parent,
            bounds: rect(area.handle().bounds()),
            inset: Inset::default(),
            offset: [
                area.offset(Orientation::Horizontal),
                area.offset(Orientation::Vertical),
            ],
            limit: [
                area.bar(Orientation::Horizontal).reach(),
                area.bar(Orientation::Vertical).reach(),
            ],
        };
        let columns = lanes
            .iter()
            .map(|(key, lane)| scroller(Some(key.clone()), Some(None), &lane.area));
        let mut scrollers: Vec<_> = columns.collect();
        scrollers.push(scroller(None, None, &state.area));
        let hit = hit.map(|(key, _)| key.clone());
        let mut pull = state.pull.borrow_mut();
        pull.update(at);
        let steps = pull.tick(Some(&hit), &scrollers);
        for step in &steps {
            let lane = step.key.as_ref().and_then(|key| lanes.get(key));
            let area = lane.map_or(&state.area, |lane| &lane.area);
            let [x, y] = step.by;
            for (orientation, by) in [(Orientation::Horizontal, x), (Orientation::Vertical, y)] {
                if by != 0. {
                    area.set_offset(orientation, area.offset(orientation) + by);
                }
            }
        }
        if !steps.is_empty() {
            window.request_animation_frame();
        }
    }
}

impl gpui::Focusable for Board {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

/// The host left a move unanswered for too long.
fn wake(board: &Weak<State>, due: Ms, window: &mut Window, cx: &mut App) {
    let Some(board) = board.upgrade().map(Board) else {
        return;
    };
    let steps = board.0.core.borrow_mut().wake(due);
    board.tell(steps);
    board.draw(cx);
    // This is still the timer, so it goes last.
    let done = board.0.timer.take();
    board.wait(window, cx);
    drop(done);
}

struct Bound {
    board: Board,
    name: SharedString,
    rtl: bool,
    disabled: bool,
    on_event: Handler,
}

/// The parts of one render, to bind to elements. A clone is cheap.
#[derive(Clone)]
pub struct Parts(Rc<Bound>);

impl Parts {
    /// The columns to draw with their cards, held cards where they would land.
    pub fn columns(&self) -> Vec<(SharedString, Vec<SharedString>)> {
        self.0.board.0.core.borrow().lists().to_vec()
    }

    /// Whether this card moves now. Under a pointer, draw a gap for it.
    pub fn is_held(&self, card: &SharedString) -> bool {
        self.0.board.0.core.borrow().is_held(card)
    }

    /// Whether a pointer holds cards, and not the keyboard.
    pub fn is_dragging(&self) -> bool {
        self.0.board.dragging()
    }

    /// Whether the next key acts on this card.
    pub fn is_current(&self, card: &SharedString) -> bool {
        self.0.board.0.core.borrow().current() == Some(card)
    }

    pub fn is_selected(&self, card: &SharedString) -> bool {
        self.0.board.0.core.borrow().selected().contains(card)
    }

    /// Whether a column would take the held cards. Always `true` while none is held.
    pub fn takes(&self, column: &SharedString) -> bool {
        self.0.board.0.core.borrow().takes(column)
    }

    /// Bind the element around the columns. Give it an ID. Inside it, let
    /// [`Board::area`] scroll the element whose children are the columns.
    pub fn root(&self, element: Stateful<Div>) -> Stateful<Div> {
        let bound = &self.0;
        let state = &bound.board.0;
        let element = element
            .role(Role::Group)
            .aria_label(bound.name.clone())
            .a11y_synthetic_children(|tree| tree.parent_node().set_role_description("board"));
        let (serial, words) = state.said.borrow().clone();
        let element = element.when(!words.is_empty(), |el| {
            let voice = div().id(("announcement", serial)).absolute();
            let voice = voice.role(Role::Status).aria_label(words.clone());
            el.child(voice.aria_value(words).a11y_synthetic_children(|tree| {
                tree.parent_node().set_live(Live::Polite);
            }))
        });
        if bound.disabled {
            return element.aria_description("Disabled");
        }
        let (keys, drag) = (self.clone(), self.clone());
        released(element)
            .track_focus(&state.focus)
            .on_key_down(move |event, window, cx| {
                let bound = &keys.0;
                let own = bound.board.0.focus.is_focused(window);
                if own && !window.default_prevented() && bound.key(event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(|_, _, _| (), move |_, (), window, _| drag.follow(window))
                    .absolute()
                    .size_0(),
            )
    }

    /// Bind a column with its heading. Give it an ID. It takes a drop anywhere.
    pub fn column(&self, element: Stateful<Div>, column: &SharedString) -> Stateful<Div> {
        let board = self.0.board.clone();
        let key = column.clone();
        let place = move |bounds, _: &mut Window, _: &mut App| {
            if let Some(lane) = board.0.lanes.borrow_mut().get_mut(&key) {
                lane.bounds = bounds;
            }
        };
        let columns = self.0.board.0.columns.borrow();
        let title = columns.iter().find(|each| each.key == *column);
        element
            .role(Role::List)
            .aria_label(title.map_or_else(|| column.clone(), |each| each.title.clone()))
            .child(
                canvas(place, |_, (), _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
    }

    /// Bind a card. Give it an ID. Put the result straight into the element
    /// that [`Board::column_area`] scrolls, in the order of [`Self::columns`].
    /// Cards slide to a new place in `slide` seconds. Reduced motion skips it.
    /// An element inside that takes clicks should stop their propagation.
    pub fn card(&self, element: Stateful<Div>, card: &SharedString, slide: f32) -> Placed {
        let bound = &self.0;
        let state = &bound.board.0;
        let core = state.core.borrow();
        let found = core.lists().iter().find_map(|(column, cards)| {
            let row = cards.iter().position(|key| key == card)?;
            Some((column.clone(), row, cards.len()))
        });
        let columns = state.columns.borrow();
        let mut cards = columns.iter().flat_map(|column| &column.cards);
        let face = cards.find(|each| each.key == *card);
        let (column, row, total) = found.unwrap_or_default();
        let disabled = bound.disabled || face.is_none_or(|face| face.disabled);
        let element = element
            .role(Role::ListItem)
            .aria_label(face.map_or_else(|| card.clone(), |face| face.label.clone()))
            .aria_position_in_set(row + 1)
            .aria_size_of_set(total)
            .aria_selected(core.selected().contains(card));
        let element = if disabled {
            element.aria_description("Disabled")
        } else {
            let current = core.current() == Some(card);
            let (click, act) = (self.clone(), self.clone());
            let (key, acted) = (card.clone(), card.clone());
            element
                .when(current, Stateful::aria_active_descendant)
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                    act.0.press(&acted, false, window, cx);
                })
                .on_click(move |event, window, cx| {
                    let mods = event.modifiers();
                    let select = mods.shift || mods.control || mods.platform;
                    let press = click.0.board.0.press.take();
                    if !press.is_some_and(|press| press.dragged) {
                        click.0.press(&key, select, window, cx);
                    }
                    cx.stop_propagation();
                })
        };
        let parts = (!disabled).then(|| self.clone());
        // A gap is where it will land, so it does not slide.
        let still = core.dragging() && core.is_held(card);
        let slide = if still { 0. } else { slide };
        Placed::new(element, bound.board.clone(), parts, card.clone())
            .at(column, row)
            .slide(slide)
    }

    /// The card under the pointer, above everything else. `face` gets its key
    /// and how many cards move, and fills the size that the card had.
    pub fn preview<E: IntoElement>(
        &self,
        face: impl FnOnce(&SharedString, usize) -> E,
    ) -> Option<Deferred> {
        let state = &self.0.board.0;
        let core = state.core.borrow();
        let (cards, key) = core.held().filter(|_| core.dragging())?;
        let press = state.press.borrow();
        let press = press.as_ref()?;
        let [left, top, width, height] = press.preview.at(press.at);
        let mut face = div()
            .id("preview")
            // The gap already stands for the card.
            .role(Role::Group)
            .a11y_synthetic_children(|tree| tree.parent_node().set_hidden())
            .w(px(width))
            .h(px(height))
            .child(face(key, cards.len()))
            .into_any_element();
        let draw = canvas(
            move |_, window, cx| {
                let space = size(px(width), px(height)).map(gpui::AvailableSpace::Definite);
                face.prepaint_as_root(point(px(left), px(top)), space, window, cx);
                face
            },
            |_, mut face, window, cx| face.paint(window, cx),
        );
        Some(deferred(draw.absolute().size_0()))
    }

    /// Follow a drag anywhere, including outside the window.
    fn follow(&self, window: &mut Window) {
        let this = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            if event.dragging() {
                this.0.pointer(event.position, window, cx);
            } else {
                this.0.release(false, window, cx);
            }
        });
        let this = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                this.0.release(false, window, cx);
            }
        });
        let this = self.clone();
        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            match event.phase {
                TouchPhase::Started => {}
                TouchPhase::Moved => this.0.pointer(event.position, window, cx),
                TouchPhase::Ended => this.0.release(false, window, cx),
                TouchPhase::Cancelled => this.0.release(true, window, cx),
            }
        });
    }
}

impl Bound {
    /// Carry out what the board decided, without holding it: the host may call back.
    fn apply(
        &self,
        steps: Vec<Step<SharedString, SharedString>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for event in self.board.tell(steps) {
            (self.on_event)(event, window, cx);
        }
        self.board.wait(window, cx);
        self.board.draw(cx);
    }

    fn press(&self, card: &SharedString, select: bool, window: &mut Window, cx: &mut App) {
        let steps = self.board.0.core.borrow_mut().press(card, select);
        self.apply(steps, window, cx);
    }

    /// A pointer went down on a card.
    fn down(&self, card: &SharedString, at: Point<Pixels>) {
        let state = &self.board.0;
        let places = state.places.borrow();
        let Some(place) = places.get(card) else {
            return;
        };
        let at = flat(at);
        state.press.replace(Some(Press {
            key: card.clone(),
            from: at,
            at,
            preview: Preview::new(rect(place.bounds), at),
            dragged: false,
        }));
    }

    fn grab(&self, window: &mut Window, cx: &mut App) {
        let state = &self.board.0;
        let key = {
            let mut press = state.press.borrow_mut();
            let Some(press) = press.as_mut().filter(|press| !press.dragged) else {
                return;
            };
            press.dragged = true;
            press.key.clone()
        };
        // Escape has to reach the board.
        window.focus(&state.focus, cx);
        let steps = state.core.borrow_mut().grab(&key);
        self.apply(steps, window, cx);
    }

    fn pointer(&self, to: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let state = &self.board.0;
        let start = {
            let mut press = state.press.borrow_mut();
            let Some(press) = press.as_mut() else { return };
            press.at = flat(to);
            !press.dragged && threshold(press.from, press.at, THRESHOLD)
        };
        if start {
            self.grab(window, cx);
        }
        if self.board.dragging() {
            self.board.drag();
            self.board.draw(cx);
        }
    }

    /// A click still hears about the press, so that a drag does not open a card.
    fn release(&self, cancelled: bool, window: &mut Window, cx: &mut App) {
        if !self.board.dragging() {
            let mut press = self.board.0.press.borrow_mut();
            press.take_if(|press| !press.dragged);
            return;
        }
        let now = self.board.now(cx);
        let steps = self.board.0.core.borrow_mut().release(cancelled, now);
        self.board.0.pull.borrow_mut().stop();
        self.apply(steps, window, cx);
    }

    /// Returns whether the key did something here.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        let key = match stroke.key.as_str() {
            "space" => Key::Space,
            "enter" => Key::Enter,
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "home" => Key::Home,
            "end" => Key::End,
            "escape" => Key::Escape,
            "tab" => Key::Tab,
            _ => Key::Other,
        };
        let once = match key {
            Key::Space | Key::Enter => event.is_held,
            Key::Escape => is_held(event, cx),
            Key::Up
            | Key::Down
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::Tab
            | Key::Other => false,
        };
        if once {
            return key != Key::Escape;
        }
        let modified = mods.control || mods.platform || mods.alt || mods.function;
        if key == Key::Space && mods.shift && !modified {
            self.board.0.core.borrow_mut().toggle();
            self.board.draw(cx);
            return true;
        }
        let input = KeyEvent {
            modified,
            rtl: self.rtl,
            ..key.into()
        };
        let now = self.board.now(cx);
        let (handling, steps) = self.board.0.core.borrow_mut().key(input, now);
        self.apply(steps, window, cx);
        handling != Handling::Pass
    }
}

fn flat(point: Point<Pixels>) -> leno::Point {
    [point.x.as_f32(), point.y.as_f32()]
}

fn rect(bounds: Bounds<Pixels>) -> Rect {
    let [x, y] = flat(bounds.origin);
    [
        x,
        y,
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    ]
}
