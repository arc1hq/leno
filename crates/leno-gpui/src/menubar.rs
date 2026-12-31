//! A bar of menus with one Tab stop. Keep a [`Menubar`] in the view.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, Div, EntityId, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Window, prelude::*,
};
use web_time::Instant;

use leno::{
    Ms, Reason,
    behavior::{
        hover::PATIENT_CLICK,
        listbox::{Input as List, Pointer},
        roving::Nav,
    },
    pattern::{
        menu::Opened,
        menubar::{Effect, Input, Menubar as Bar},
    },
};

pub use crate::menu::{Kind, Row};
use crate::{
    flyout::{Event, Place, SendEvent},
    menu::Dropdown,
};

/// One trigger and the rows of its menu, rebuilt on each render. The app keeps
/// the state of every check.
pub struct Item {
    pub trigger: Stateful<Div>,
    pub rows: Vec<Row>,
    pub enabled: bool,
}

/// A choice: which menu, and the path through its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub menu: usize,
    pub path: Vec<usize>,
}

/// How the menus open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    pub rtl: bool,
    /// The space between a trigger and its menu.
    pub gap: f32,
    /// How far a menu starts before its trigger, to line up their text.
    pub reach: f32,
    pub entrance: Duration,
}

/// Which menu is open and which trigger takes Tab. A clone shares the state.
#[derive(Clone)]
pub struct Menubar(Rc<State>);

struct State {
    id: SharedString,
    bar: Cell<Bar>,
    options: Cell<Options>,
    menus: RefCell<Vec<Dropdown>>,
    enabled: RefCell<Vec<bool>>,
    pointer: RefCell<Pointer>,
    /// When the pointer opened the menu, by reaching its trigger.
    hovered: Cell<Option<Instant>>,
}

impl Menubar {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self(Rc::new(State {
            id: id.into(),
            bar: Cell::default(),
            options: Cell::default(),
            menus: RefCell::default(),
            enabled: RefCell::default(),
            pointer: RefCell::default(),
            hovered: Cell::default(),
        }))
    }

    pub fn id(&self) -> SharedString {
        self.0.id.clone()
    }

    /// Set how the menus open, before each [`bind`](Self::bind).
    pub fn layout(&self, options: Options) {
        self.0.options.set(options);
    }

    /// The menu that is open.
    pub fn open(&self) -> Option<usize> {
        let at = self.0.bar.get().open()?;
        self.menu(at)
            .is_some_and(|menu| menu.is_open())
            .then_some(at)
    }

    /// Close the open menu. Focus stays on its trigger.
    pub fn close(&self) {
        if let Some(menu) = self.open().and_then(|at| self.menu(at)) {
            menu.close();
        }
        self.on(Input::Closed);
    }

    fn menu(&self, at: usize) -> Option<Dropdown> {
        self.0.menus.borrow().get(at).cloned()
    }

    fn focus(&self, at: usize) -> Option<FocusHandle> {
        self.menu(at).map(|menu| menu.host().focus.clone())
    }

    /// Whether a trigger has focus from the keyboard.
    pub fn is_focus_visible(&self, at: usize, window: &Window) -> bool {
        window.last_input_was_keyboard()
            && self.focus(at).is_some_and(|focus| focus.is_focused(window))
    }

    fn on(&self, input: Input) -> Vec<Effect> {
        let mut bar = self.0.bar.get();
        let effects = bar.on(input, &self.0.enabled.borrow());
        self.0.bar.set(bar);
        effects
    }

    /// Whether a press only repeats the hover that opened this menu.
    fn repeats(&self, at: usize, event: Event, cx: &App) -> bool {
        let now = cx.background_executor().now();
        matches!(event, Event::Press)
            && self.open() == Some(at)
            && self.0.hovered.get().is_some_and(|since| {
                let elapsed = now.saturating_duration_since(since);
                Ms::secs(elapsed.as_secs_f64()) < PATIENT_CLICK
            })
    }

    fn apply(&self, input: Input, window: &mut Window, cx: &mut App) {
        let hover = matches!(input, Input::Hover(_));
        let now = cx.background_executor().now();
        self.0.hovered.set(hover.then_some(now));
        for effect in self.on(input) {
            match effect {
                Effect::Close(at) => {
                    if let Some(menu) = self.menu(at) {
                        menu.dismiss(Reason::TriggerPress);
                    }
                }
                Effect::Open(at, how) => {
                    if let Some(menu) = self.menu(at) {
                        menu.host().rest(window);
                        menu.open(how);
                        menu.host().focus.focus(window, cx);
                    }
                }
                Effect::Focus(at) => {
                    if let Some(focus) = self.focus(at) {
                        focus.focus(window, cx);
                    }
                }
            }
        }
    }

    /// Match the menus to the items of this render.
    fn sync(&self, items: &[Item], cx: &App) {
        let options = self.0.options.get();
        let mut menus = self.0.menus.borrow_mut();
        for menu in menus.iter().skip(items.len()) {
            menu.close();
        }
        menus.truncate(items.len());
        for at in menus.len()..items.len() {
            let id = format!("{}:{at}", self.0.id);
            menus.push(Dropdown::new(id, Vec::new(), cx).controlled(true));
        }
        for (menu, item) in menus.iter_mut().zip(items) {
            *menu = menu
                .clone()
                .rtl(options.rtl)
                .with_entrance(options.entrance);
            menu.host().place.set(Place::Trigger {
                rtl: options.rtl,
                gap: options.gap,
                reach: options.reach,
            });
            menu.sync_rows(item.rows.clone());
            if !item.enabled {
                menu.close();
            }
        }
        drop(menus);
        self.0
            .enabled
            .replace(items.iter().map(|item| item.enabled).collect());
        if self.open().is_none() {
            self.on(Input::Closed);
        }
    }

    /// Keep the Tab stop on the trigger that has focus, and focus in the bar
    /// when that trigger is disabled.
    fn settle(&self, window: &mut Window, cx: &mut App) {
        let menus = self.0.menus.borrow().clone();
        let focused = menus
            .iter()
            .position(|menu| menu.host().focus.is_focused(window));
        if let Some(at) = focused {
            self.on(Input::Focus(at));
        }
        let stop = self.0.bar.get().stop(&self.0.enabled.borrow());
        if focused.is_some()
            && focused != stop
            && let Some(focus) = stop.and_then(|at| self.focus(at))
        {
            focus.focus(window, cx);
        }
        for (at, menu) in menus.iter().enumerate() {
            menu.host().stop.set(stop == Some(at));
        }
    }

    /// Bind the triggers and draw the open menu. `panel` receives the depth.
    pub fn bind(
        &self,
        root: Stateful<Div>,
        items: Vec<Item>,
        (panel, row): (impl Fn(usize) -> Div, impl Fn(&Row, bool) -> Div),
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        self.sync(&items, cx);
        self.settle(window, cx);
        let view = window.current_view();
        let choose = Rc::new(choose);
        let mut root = root
            .role(Role::MenuBar)
            .aria_orientation(gpui::Orientation::Horizontal);
        for (at, item) in items.into_iter().enumerate() {
            let Some(menu) = self.menu(at) else {
                continue;
            };
            let (bar, this, choose) = (self.clone(), menu.clone(), choose.clone());
            let send: SendEvent = Rc::new(move |event, window, cx| {
                if bar.repeats(at, event, cx) {
                    return;
                }
                if let Some(input) = claims(at, &this, event) {
                    bar.apply(input, window, cx);
                    cx.notify(view);
                    return;
                }
                bar.0.hovered.set(None);
                let selected = this.send(event, window);
                if !this.is_open() && bar.0.bar.get().open() == Some(at) {
                    bar.on(Input::Closed);
                }
                cx.notify(view);
                if let Some(selected) = selected {
                    let path = selected.path;
                    choose(&Selection { menu: at, path }, window, cx);
                }
            });
            let trigger = menu.describe(item.trigger.role(Role::MenuItem), window);
            let trigger = if item.enabled {
                self.moves(at, trigger, view)
            } else {
                trigger
            };
            let cell = menu
                .host()
                .frame(trigger, &send, item.enabled, menu.is_open(), window, cx);
            root = root.child(menu.levels(cell, &send, &panel, &row, window));
        }
        root
    }

    /// Follow the pointer to another trigger, and the arrow keys along a
    /// closed bar.
    fn moves(&self, at: usize, trigger: Stateful<Div>, view: EntityId) -> Stateful<Div> {
        let rtl = self.0.options.get().rtl;
        let (bar, keys) = (self.clone(), self.clone());
        trigger
            .on_mouse_move(move |event, window, cx| {
                let point = event.position.map(f32::from);
                let moved = bar.0.pointer.borrow_mut().report([point.x, point.y]);
                if moved && bar.open().is_some_and(|open| open != at) {
                    bar.apply(Input::Hover(at), window, cx);
                    cx.notify(view);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if keys.open().is_some() || key.modifiers.modified() || window.default_prevented() {
                    return;
                }
                let next = match key.key.as_str() {
                    "right" => !rtl,
                    "left" => rtl,
                    _ => return,
                };
                window.prevent_default();
                cx.stop_propagation();
                let input = if next { Input::Next } else { Input::Previous };
                keys.apply(input, window, cx);
                cx.notify(view);
            })
    }
}

/// What the bar does with a menu's event, before the menu sees it.
fn claims(at: usize, menu: &Dropdown, event: Event) -> Option<Input> {
    if menu.is_open() {
        return match event {
            Event::Press => Some(Input::Press(at)),
            Event::Forward(right) => menu.edge(right),
            Event::Key(_)
            | Event::Row(..)
            | Event::Rest(..)
            | Event::Dismiss(_)
            | Event::At(..) => None,
        };
    }
    match event {
        Event::Press => Some(Input::Press(at)),
        Event::Key(List::Nav(Nav::First)) => Some(Input::First),
        Event::Key(List::Nav(Nav::Last)) => Some(Input::Last),
        Event::Key(List::Nav(Nav::Previous)) => Some(Input::Open(Opened::Last)),
        Event::Key(List::Nav(Nav::Next) | List::Activate | List::Space { .. }) => {
            Some(Input::Open(Opened::First))
        }
        Event::Key(_)
        | Event::Forward(_)
        | Event::Row(..)
        | Event::Rest(..)
        | Event::Dismiss(_)
        | Event::At(..) => None,
    }
}
