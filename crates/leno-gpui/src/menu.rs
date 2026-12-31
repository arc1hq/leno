//! Persistent menu state and bindings. Keep a dropdown in the owning GPUI view.
mod area;

use crate::flyout::{Event, Host, Place, SendEvent, Target};
use gpui::{
    App, Div, MouseMoveEvent, Role, SharedString, Stateful, Toggled, Window, canvas, prelude::*,
};
use leno::{
    Reason,
    behavior::{listbox::Input as List, roving::Nav},
    pattern::{
        menu::{self, Act, Input, Menu, Opened, Origin},
        menubar::Input as Along,
    },
};
use std::{
    cell::{Ref, RefCell},
    rc::Rc,
};

pub use leno::pattern::menu::{Kind, Row};

/// Indices through the current row tree, ordered from parent to child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub path: Vec<usize>,
}

#[derive(Clone)]
pub struct Dropdown {
    host: Rc<Host>,
    entrance: std::time::Duration,
    rows: Rc<RefCell<Vec<Row>>>,
    menu: Rc<RefCell<Menu>>,
    rtl: bool,
    controlled: bool,
}

/// An application-styled trigger without activation handlers.
pub struct Trigger {
    pub element: Stateful<Div>,
    pub disabled: bool,
}

impl Dropdown {
    pub fn new(id: impl Into<SharedString>, rows: Vec<Row>, cx: &App) -> Self {
        let menu: Rc<RefCell<Menu>> = Rc::default();
        let model = menu.clone();
        let shut = move || model.borrow_mut().close(Reason::FocusOut);
        Self {
            entrance: std::time::Duration::ZERO,
            host: Rc::new(Host::new(id, Target::Menu, shut, cx)),
            rows: Rc::new(RefCell::new(rows)),
            menu,
            rtl: false,
            controlled: false,
        }
    }

    #[must_use]
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    /// Defer checked state updates until the host calls [Self::accept].
    #[must_use]
    pub fn controlled(mut self, controlled: bool) -> Self {
        self.controlled = controlled;
        self
    }

    /// Fade this binding’s list in on mount. Reduced motion skips the fade.
    #[must_use]
    pub fn with_entrance(mut self, duration: std::time::Duration) -> Self {
        self.entrance = duration;
        self
    }

    pub fn id(&self) -> SharedString {
        self.host.id.clone()
    }

    pub fn rows(&self) -> Ref<'_, [Row]> {
        Ref::map(self.rows.borrow(), Vec::as_slice)
    }

    pub fn replace_rows(&self, rows: Vec<Row>) {
        self.close();
        self.rows.replace(rows);
    }

    /// Take rows that the app rebuilds on every render. The menu stays open
    /// while only checks change.
    pub(crate) fn sync_rows(&self, rows: Vec<Row>) {
        if *self.rows.borrow() == rows {
            return;
        }
        if !same_shape(&self.rows.borrow(), &rows) {
            self.close();
        }
        self.rows.replace(rows);
    }

    pub fn accept(&self, path: &[usize]) -> bool {
        menu::accept(&mut self.rows.borrow_mut(), path)
    }

    pub fn is_open(&self) -> bool {
        self.menu.borrow().is_open()
    }

    pub fn highlight(&self, depth: usize) -> Option<usize> {
        let menu = self.menu.borrow();
        let rows = self.rows.borrow();
        menu.highlight(depth, menu.rows(depth, &rows)?)
    }

    fn active_label(&self) -> Option<SharedString> {
        let menu = self.menu.borrow();
        let rows = self.rows();
        let depth = menu.keyed();
        let items = menu.rows(depth, &rows)?;
        let active = menu.highlight(depth, items)?;
        Some(items.get(active)?.label.clone().into())
    }

    pub fn close(&self) {
        self.dismiss(Reason::Imperative);
    }

    pub(crate) fn open(&self, how: Opened) {
        self.menu.replace(Menu::below(self.id().as_str(), how));
        self.reveal_highlight(0);
    }

    pub(crate) fn host(&self) -> &Rc<Host> {
        &self.host
    }

    /// Where an arrow along the bar goes when no submenu takes it.
    pub(crate) fn edge(&self, right: bool) -> Option<Along> {
        let menu = self.menu.borrow();
        if right == self.rtl {
            return menu.path().is_empty().then_some(Along::Previous);
        }
        let rows = self.rows();
        let items = menu.rows(menu.keyed(), &rows)?;
        let opens = menu
            .highlight(menu.keyed(), items)
            .and_then(|at| items.get(at))
            .is_some_and(Row::opens);
        (!opens).then_some(Along::Next)
    }

    pub(crate) fn dismiss(&self, reason: Reason) {
        self.menu.borrow_mut().close(reason);
        self.host.reset();
    }

    fn reveal_highlight(&self, depth: usize) {
        if let Some(at) = self.highlight(depth) {
            self.host
                .reveal(depth, leno::behavior::listbox::Reveal::Row(at));
        }
    }

    fn handle(&self, event: Event) -> Option<Selection> {
        if let Event::At(at, how) = event {
            self.dismiss(Reason::TriggerPress);
            self.host.place.set(Place::Point { at, rtl: self.rtl });
            let origin = Origin::Point([at.x.into(), at.y.into()]);
            self.menu
                .replace(Menu::open(origin, how, Reason::TriggerPress));
            return None;
        }
        if !self.is_open() {
            let how = match event {
                Event::Press => Opened::Pointer,
                Event::Key(List::Nav(Nav::Previous | Nav::Last)) => Opened::Last,
                Event::Key(
                    List::Nav(Nav::Next | Nav::First) | List::Activate | List::Space { .. },
                ) => Opened::First,
                Event::Key(_)
                | Event::Row(..)
                | Event::Rest(..)
                | Event::Forward(_)
                | Event::At(..)
                | Event::Dismiss(_) => return None,
            };
            self.menu.replace(Menu::below(self.id().as_str(), how));
            if !matches!(event, Event::Key(List::Nav(Nav::First))) {
                self.reveal_highlight(0);
                return None;
            }
        }
        let depth = match event {
            Event::Row(depth, _) | Event::Rest(depth, _) => depth,
            Event::Press
            | Event::Key(_)
            | Event::Forward(_)
            | Event::At(..)
            | Event::Dismiss(_) => self.menu.borrow().keyed(),
        };
        let input = match event {
            Event::Press | Event::At(..) => {
                self.dismiss(Reason::TriggerPress);
                return None;
            }
            Event::Dismiss(Reason::EscapeKey) if !self.menu.borrow().path().is_empty() => {
                Input::Shut(self.menu.borrow().path().len())
            }
            Event::Dismiss(reason) => {
                self.dismiss(reason);
                return None;
            }
            Event::Forward(right) => {
                if right == self.rtl {
                    Input::Back
                } else {
                    Input::Open
                }
            }
            Event::Key(list) => Input::List(depth, list),
            Event::Row(d, list) => Input::List(d, list),
            Event::Rest(d, i) => Input::Rest(d, i),
        };
        let previous = self.menu.borrow().path().get(depth).copied();
        let actions = self.menu.borrow_mut().on(input, &self.rows.borrow(), &[]);
        let mut selected = None;
        for action in actions {
            let path = self.menu.borrow().choice_path(action, &self.rows.borrow());
            if let Some(path) = path {
                if !self.controlled {
                    self.accept(&path);
                }
                selected = Some(Selection { path });
            }
            match action {
                Act::Choose { close: true, .. } => self.dismiss(Reason::ItemPress),
                Act::Choose { close: false, .. } => {}
                Act::Show { depth, reveal } => self.host.reveal(depth, reveal),
                Act::Open {
                    depth,
                    at,
                    keyboard,
                } => {
                    if previous != Some(at) {
                        self.host.close_children(depth);
                    }
                    if keyboard {
                        self.reveal_highlight(depth + 1);
                    }
                }
                Act::Close { depth } => self.host.close_children(depth),
            }
        }
        selected
    }

    fn track_pointer(&self, view: gpui::EntityId) -> impl IntoElement + use<> {
        let this = self.clone();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    let pos = event.position;
                    let actions = this.menu.borrow_mut().on(
                        Input::Pointer([pos.x.into(), pos.y.into()]),
                        &this.rows.borrow(),
                        &this.host.submenu_bounds(),
                    );
                    for action in actions {
                        if let Act::Close { depth } = action {
                            this.host.close_children(depth);
                            cx.notify(view);
                        }
                    }
                });
            },
        )
        .absolute()
    }

    /// Supply unbound elements. The adapter owns identity, roles, focus and events.
    pub fn bind(
        &self,
        trigger: Trigger,
        panel: impl Fn(usize) -> Div,
        row: impl Fn(&Row, bool) -> Div,
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let Trigger {
            element: trigger,
            disabled,
        } = trigger;
        if disabled && self.is_open() {
            self.close();
        }
        let this = self.clone();
        let view = window.current_view();
        let send: SendEvent = Rc::new(move |event, window, cx| {
            let selected = this.send(event, window);
            cx.notify(view);
            if let Some(selection) = selected {
                choose(&selection, window, cx);
            }
        });
        let root = self.host.frame(
            self.describe(trigger.role(Role::Button), window),
            &send,
            !disabled,
            self.is_open(),
            window,
            cx,
        );
        self.levels(root, &send, panel, row, window)
    }

    /// Handle an event, and note where the pointer rests as the menu opens.
    pub(crate) fn send(&self, event: Event, window: &Window) -> Option<Selection> {
        if !self.is_open() || matches!(event, Event::At(..)) {
            self.host.rest(window);
        }
        self.handle(event)
    }

    /// Report the lit row on the element that keeps focus.
    pub(crate) fn describe(&self, element: Stateful<Div>, window: &Window) -> Stateful<Div> {
        match self.active_label() {
            Some(label) if window.is_a11y_active() => element.aria_description(label),
            Some(_) | None => element,
        }
    }

    /// Add every open level to the element around the trigger.
    pub(crate) fn levels(
        &self,
        root: Div,
        send: &SendEvent,
        panel: impl Fn(usize) -> Div,
        row: impl Fn(&Row, bool) -> Div,
        window: &Window,
    ) -> Div {
        if !self.is_open() {
            return root;
        }
        let mut root = root.child(self.track_pointer(window.current_view()));
        let menu = self.menu.borrow();
        let rows = self.rows();
        let mut parent = None;
        for depth in 0..=menu.path().len() {
            let Some(items) = menu.rows(depth, &rows) else {
                break;
            };
            let active = menu.highlight(depth, items);
            let opened = menu.opened(depth, items);
            let mut surface = panel(depth)
                .debug_selector(|| format!("{}:menu:{depth}", self.id()))
                .id(format!("{}:menu:{depth}", self.id()))
                .role(Role::Menu);
            for (index, item) in items.iter().enumerate() {
                let hot = active == Some(index);
                let element = row(item, hot)
                    .debug_selector(|| format!("{}:item:{depth}:{index}", self.id()))
                    .id(format!("{}:{depth}:{index}", self.id()))
                    .aria_label(item.label.clone());
                let mut element = match &item.kind {
                    Kind::Separator => element.role(Role::Splitter),
                    Kind::Label => element.role(Role::Heading),
                    Kind::Checkbox | Kind::Radio => element
                        .role(if item.kind == Kind::Radio {
                            Role::MenuItemRadio
                        } else {
                            Role::MenuItemCheckBox
                        })
                        .aria_toggled(if item.checked {
                            Toggled::True
                        } else {
                            Toggled::False
                        }),
                    Kind::Item => element.role(Role::MenuItem),
                    Kind::Submenu(_) | Kind::Content { .. } => element
                        .role(Role::MenuItem)
                        .aria_expanded(opened == Some(index)),
                };
                if item.enabled {
                    element = self.host.row(
                        element,
                        send,
                        depth,
                        index,
                        if item.opens() {
                            Some(menu::OPEN_DELAY)
                        } else {
                            opened.is_some().then_some(menu::REST_DELAY)
                        },
                    );
                } else if !matches!(item.kind, Kind::Label | Kind::Separator) {
                    element = element.aria_description("Disabled");
                }
                surface = surface.child(element);
            }
            root = root.child(self.host.panel(surface, parent, self.entrance, window));
            parent = menu.path().get(depth).map(|&i| (depth, i, self.rtl));
        }
        root
    }
}

impl gpui::Focusable for Dropdown {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.host.focus.clone()
    }
}

/// Whether rows differ in nothing but their checks.
fn same_shape(before: &[Row], after: &[Row]) -> bool {
    before.len() == after.len()
        && before.iter().zip(after).all(|(before, after)| {
            let kinds = match (&before.kind, &after.kind) {
                (Kind::Submenu(before), Kind::Submenu(after)) => same_shape(before, after),
                (before, after) => before == after,
            };
            kinds
                && before.label == after.label
                && before.enabled == after.enabled
                && before.closes == after.closes
        })
}
