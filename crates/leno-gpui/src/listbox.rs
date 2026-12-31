//! A list of options with one Tab stop. Keep a [`Listbox`] in the view. It holds
//! the chosen keys. [`Listbox::bind`] connects the list and the element inside it
//! that scrolls.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Div, FocusHandle, KeyDownEvent, Role, SharedString, Stateful, Window, div, prelude::*,
};
use leno::{
    Ms,
    behavior::{
        choice::{Choice as Chosen, Input as Choose, Mode},
        listbox::{Effect, Focus, Input, Listbox as Core, Policy, Update},
        roving::{Arrow, Key, KeyEvent, Modifiers, Nav},
    },
};
use web_time::Instant;

pub use crate::rows::{Choice, Face, Item, Row};
use crate::{
    rows::{self, List, Motion, Pointer, Rows},
    scroll_area::ScrollArea,
};

struct State {
    focus: FocusHandle,
    focused: Cell<bool>,
    /// The pointer went down since the last render.
    pressed: Cell<bool>,
    list: RefCell<Core<String>>,
    choice: RefCell<Chosen<String>>,
    rows: RefCell<Rows>,
    motion: Motion,
    area: ScrollArea,
    origin: Instant,
}

/// A clonable handle to the choice and the highlight of one list.
#[derive(Clone)]
pub struct Listbox(Rc<State>);

/// The rows for one render. Every key is unique.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub rows: &'a [Row<'a, String>],
    /// The headings that `Row::Label` refers to by index.
    pub groups: &'a [SharedString],
    pub disabled: bool,
}

impl Listbox {
    /// One option at most. Arrow keys choose as they move.
    pub fn single(chosen: Option<String>, cx: &App) -> Self {
        Self::new(Chosen::single(chosen), cx)
    }

    /// Any number of options. Space or a press adds and removes one.
    pub fn multiple(chosen: Vec<String>, cx: &App) -> Self {
        Self::new(Chosen::multiple(chosen), cx)
    }

    fn new(choice: Chosen<String>, cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Cell::default(),
            pressed: Cell::default(),
            list: RefCell::new(Core::stopping()),
            choice: RefCell::new(choice),
            rows: RefCell::default(),
            motion: Motion::default(),
            area: ScrollArea::new("options", cx),
            origin: cx.background_executor().now(),
        }))
    }

    /// The chosen keys, in the order they were chosen.
    pub fn chosen(&self) -> Vec<String> {
        self.0.choice.borrow().value().to_vec()
    }

    pub fn is_chosen(&self, key: &str) -> bool {
        self.0.choice.borrow().is_chosen(key)
    }

    /// Replace the choice without calling the handler. Request a new frame after it.
    pub fn choose(&self, keys: Vec<String>) {
        self.0.choice.borrow_mut().on(Choose::Set(keys));
    }

    /// The option that the next key acts on.
    pub fn highlight(&self) -> Option<String> {
        self.0.list.borrow().held().cloned()
    }

    /// The scrolling of the options, for drawing bars over them.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// Whether the list has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.duration_since(self.0.origin).as_secs_f64())
    }

    /// Highlight the choice when focus arrives, and nothing once it leaves. The
    /// rows stay under a pointer that brought the focus.
    fn follow_focus(&self, focused: bool) {
        let pressed = self.0.pressed.take();
        if self.0.focused.replace(focused) == focused {
            return;
        }
        let mut list = self.0.list.borrow_mut();
        if !focused {
            list.hold(None);
        } else if list.held().is_none() {
            let start = self.start();
            if let Some(key) = start.as_ref().filter(|_| !pressed) {
                self.show(key);
            }
            list.hold(start);
        }
    }

    fn start(&self) -> Option<String> {
        let rows = self.0.rows.borrow();
        let rows = rows::every(&rows.view());
        let choice = self.0.choice.borrow();
        let chosen = choice.value().iter().find(|k| rows.reaches(*k).is_some());
        chosen.or_else(|| rows.key(rows.first()?)).cloned()
    }

    fn show(&self, key: &String) {
        let rows = self.0.rows.borrow();
        let view = rows.view();
        if let Some(target) = rows::place(&rows::every(&view), key) {
            rows::reveal(&self.0.area, &view, &target);
        }
    }

    /// Returns whether the choice changed.
    fn select(&self, input: Input<String>, modifiers: Modifiers) -> bool {
        let rows = self.0.rows.borrow();
        let view = rows.view();
        let collection = rows::every(&view);
        if matches!(input, Input::Nav(_) | Input::Type { .. }) {
            self.0.motion.still();
        }
        let mut list = self.0.list.borrow_mut();
        if matches!(input, Input::Nav(_)) && list.held().is_none() {
            // The pointer took the highlight away. Go on from the choice.
            let choice = self.0.choice.borrow();
            list.hold(choice.first().cloned());
        }
        let Update {
            effects,
            selection_changed,
            ..
        } = list.select(
            input,
            &collection,
            &mut self.0.choice.borrow_mut(),
            Policy::default(),
            modifiers,
            |_| true,
        );
        for effect in effects {
            match effect {
                Effect::Reveal(target) => rows::reveal(&self.0.area, &view, &target),
                Effect::Activate(_) => {}
            }
        }
        selection_changed
    }

    fn select_all(&self) -> bool {
        let rows = self.0.rows.borrow();
        let keys: Vec<_> = rows.view().into_iter().filter_map(enabled).collect();
        self.0.choice.borrow_mut().on(Choose::All(&keys))
    }

    /// `None` leaves the key to the elements around the list.
    fn key(&self, event: &KeyDownEvent, cx: &App) -> Option<bool> {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        let command = mods.control || mods.platform;
        let multiple = self.0.choice.borrow().mode() == Mode::Multiple;
        if mods.function {
            return None;
        }
        if multiple && stroke.key == "a" && mods.secondary(cx) && !mods.shift && !mods.alt {
            return Some(self.select_all());
        }
        let shift = Modifiers {
            shift: mods.shift,
            ..Modifiers::default()
        };
        if let Some(nav) = navigation(event, Focus::Real) {
            return Some(self.select(Input::Nav(nav), shift));
        }
        if command || mods.alt {
            return None;
        }
        let now = self.now(cx);
        if stroke.key == "space" {
            if event.is_held {
                return Some(false);
            }
            return Some(self.select(Input::Space { now }, shift));
        }
        if stroke.key == "enter" {
            return Some(!event.is_held && self.select(Input::Activate, shift));
        }
        let c = typed(event)?;
        Some(self.select(Input::Type { c, now }, Modifiers::default()))
    }

    /// Give `element` an ID. Put the returned view inside it.
    /// `on_change` receives the chosen keys.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        face: impl Fn(Face<'_>) -> Div,
        on_change: impl Fn(&[String], &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Stateful<Div>) {
        let state = &self.0;
        let disabled = options.disabled;
        state.rows.replace(Rows::new(options.rows));
        if disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        self.follow_focus(!disabled && state.focus.is_focused(window));
        let page = window.current_view();
        let this = self.clone();
        let on_change = Rc::new(on_change);
        let changed = on_change.clone();
        let send: rows::Send = Rc::new(move |pointer, window, cx| {
            let mut list = match pointer {
                Pointer::Press(key, mods) => {
                    let mods = Modifiers {
                        command: mods.control || mods.platform,
                        shift: mods.shift,
                        alt: false,
                    };
                    if this.select(Input::Press(key), mods) {
                        changed(&this.chosen(), window, cx);
                    }
                    cx.notify(page);
                    return;
                }
                Pointer::Point(_) | Pointer::Leave => this.0.list.borrow_mut(),
            };
            let rows = this.0.rows.borrow();
            let rows = rows::every(&rows.view());
            let input = match pointer {
                Pointer::Point(key) => Input::Point(key),
                Pointer::Leave | Pointer::Press(..) => Input::Leave,
            };
            list.on(input, &rows);
            cx.notify(page);
        });
        let lit = self.highlight();
        let view = List {
            id: options.id,
            rows: options.rows,
            groups: options.groups,
            lit: lit.as_deref(),
            chosen: state.choice.borrow().value(),
            motion: &state.motion,
            send: (!disabled).then(|| send.clone()),
        }
        .fill(div().id("view"), face);
        let view = state.area.view(view, crate::scroll_area::Axis::Vertical);
        let multiple = state.choice.borrow().mode() == Mode::Multiple;
        let track = state.motion.follow(&state.area, send, window);
        let element = element
            .child(track)
            .role(Role::ListBox)
            .aria_label(options.name.to_owned())
            .a11y_synthetic_children(move |tree| {
                if multiple {
                    tree.parent_node().set_multiselectable();
                }
            });
        if disabled {
            return (element.aria_description("Disabled"), view);
        }
        let (this, press) = (self.clone(), self.clone());
        let element = element
            .track_focus(&state.focus)
            .capture_any_mouse_down(move |_, _, _| press.0.pressed.set(true))
            .on_key_down(move |event, window, cx| {
                if window.default_prevented() {
                    return;
                }
                let Some(changed) = this.key(event, cx) else {
                    return;
                };
                window.prevent_default();
                cx.stop_propagation();
                if changed {
                    on_change(&this.chosen(), window, cx);
                }
                cx.notify(page);
            });
        (element, view)
    }
}

impl gpui::Focusable for Listbox {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

fn enabled(row: Row<'_, String>) -> Option<String> {
    match row {
        Row::Item(item) if item.enabled => Some(item.key),
        Row::Item(_) | Row::Label(_) | Row::Separator => None,
    }
}

pub(crate) fn navigation(event: &KeyDownEvent, focus: Focus) -> Option<Nav> {
    let mods = event.keystroke.modifiers;
    let plain = mods.control && mods.number_of_modifiers() == 1;
    if focus == Focus::Virtual && plain {
        let arrow = match event.keystroke.key.as_str() {
            "n" => Key::Arrow(Arrow::Down),
            "p" => Key::Arrow(Arrow::Up),
            _ => Key::Other,
        };
        if arrow != Key::Other {
            return focus.navigation(KeyEvent::new(arrow));
        }
    }
    let key = match event.keystroke.key.as_str() {
        "down" => Key::Arrow(Arrow::Down),
        "up" => Key::Arrow(Arrow::Up),
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => Key::Other,
    };
    focus.navigation(KeyEvent {
        modifiers: Modifiers {
            command: mods.control || mods.platform,
            shift: mods.shift,
            alt: mods.alt,
        },
        ..KeyEvent::new(key)
    })
}

/// The one character a key types.
pub(crate) fn typed(event: &KeyDownEvent) -> Option<char> {
    let stroke = &event.keystroke;
    let text = stroke.key_char.as_deref().unwrap_or(&stroke.key);
    let mut chars = text.chars();
    let c = chars.next()?;
    (chars.next().is_none() && !c.is_control()).then_some(c)
}
