//! A tree with one Tab stop. Keep a [`Tree`] in the view. It holds the open
//! branches and the selected key. [`Tree::bind`] connects the tree and the
//! element inside it that scrolls. [`Tree::bind_reorder`] also lets people move
//! its rows.

mod reorder;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    App, BackgroundExecutor, Div, EntityId, FocusHandle, KeyDownEvent, Role, SharedString,
    Stateful, Window, div, prelude::*,
};
pub use leno::behavior::tree_collection::tree_from_paths;
use leno::{
    Ms,
    behavior::{
        listbox::{Focus, Reveal},
        roving::Orientation,
        tree_collection::{TreeItemData, TreeRow},
    },
    pattern::tree::{Event, Input, Tree as Core},
};
pub use reorder::{Handler, Moved, Reorder, Target};
use reorder::{Keyed, Live, Moves};
use web_time::Instant;

use crate::{
    drag,
    listbox::{navigation, typed},
    rows::{Motion, Pointer, Send},
    scroll_area::{Axis, ScrollArea},
};

/// One item with its children. `children` is `Some` for a branch, even an
/// empty one.
pub type Item = TreeItemData<String>;

/// What is on a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Light {
    #[default]
    Off,
    Pointer,
    Keyboard,
}

/// A visible row and its state.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub item: &'a Item,
    /// 1 for the outermost items.
    pub level: usize,
    pub open: bool,
    pub selected: bool,
    pub light: Light,
}

impl Row<'_> {
    pub fn is_branch(&self) -> bool {
        self.item.children.is_some()
    }
}

struct State {
    focus: FocusHandle,
    focused: Cell<bool>,
    tree: RefCell<Core<String>>,
    items: RefCell<Vec<Item>>,
    selected: RefCell<Option<String>>,
    hovered: RefCell<Option<String>>,
    /// Where the highlight was, for when its item goes away.
    at: Cell<usize>,
    motion: Motion,
    area: ScrollArea,
    clock: BackgroundExecutor,
    origin: Instant,
    moves: Moves,
    rtl: Cell<bool>,
}

/// A clonable handle to the open branches, the highlight and the selected key.
#[derive(Clone)]
pub struct Tree(Rc<State>);

/// The tree for one render. Every key is unique.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub items: &'a [Item],
    pub rtl: bool,
    pub disabled: bool,
}

type Select = Rc<dyn Fn(&str, &mut Window, &mut App)>;

impl Tree {
    /// Start with every branch closed and nothing selected.
    pub fn new(cx: &App) -> Self {
        let clock = cx.background_executor().clone();
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            focused: Cell::default(),
            tree: RefCell::default(),
            items: RefCell::default(),
            selected: RefCell::default(),
            hovered: RefCell::default(),
            at: Cell::default(),
            motion: Motion::default(),
            area: ScrollArea::new("rows", cx),
            origin: clock.now(),
            clock,
            moves: Moves::default(),
            rtl: Cell::default(),
        }))
    }

    /// Replace the open branches. Request a new frame after it.
    #[must_use]
    pub fn opened<K: Into<String>>(self, keys: impl IntoIterator<Item = K>) -> Self {
        let mut tree = self.0.tree.borrow_mut();
        *tree = std::mem::take(&mut *tree).opened(keys.into_iter().map(Into::into));
        drop(tree);
        self
    }

    #[must_use]
    pub fn selected(self, key: impl Into<String>) -> Self {
        self.select(Some(key.into()));
        self
    }

    /// Select from the app, or clear the selection. The branches stay as they
    /// are. Request a new frame after it.
    pub fn select(&self, key: Option<String>) {
        self.0.selected.replace(key);
    }

    pub fn selection(&self) -> Option<String> {
        self.0.selected.borrow().clone()
    }

    pub fn is_selected(&self, key: &str) -> bool {
        self.0.selected.borrow().as_deref() == Some(key)
    }

    /// The open branches, for saving them.
    pub fn open(&self) -> Vec<String> {
        self.0.tree.borrow().open().to_vec()
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.0.tree.borrow().open().iter().any(|open| open == key)
    }

    /// The row that the next key acts on.
    pub fn highlight(&self) -> Option<String> {
        self.0.tree.borrow().highlight().cloned()
    }

    /// The scrolling of the rows, for drawing bars over them.
    pub fn area(&self) -> &ScrollArea {
        &self.0.area
    }

    /// Whether the tree has focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    fn now(&self) -> Ms {
        let elapsed = self.0.clock.now().saturating_duration_since(self.0.origin);
        Ms::secs(elapsed.as_secs_f64())
    }

    /// Start from the selected row when it is in view.
    fn enter(&self) {
        let selected = self.0.selected.borrow();
        let mut tree = self.0.tree.borrow_mut();
        let Some(key) = selected.as_ref().filter(|_| tree.highlight().is_none()) else {
            return;
        };
        let items = self.0.items.borrow();
        let shown = tree
            .rows(&items)
            .iter()
            .any(|row| row.item.value == *key && !row.item.disabled);
        if shown {
            tree.set_highlight(key.clone());
        }
    }

    /// Keep the highlight near its place when its row went away.
    fn recover(&self) {
        let mut tree = self.0.tree.borrow_mut();
        let items = self.0.items.borrow();
        let place = |rows: &[TreeRow<'_, String>], key: &String| {
            rows.iter().position(|row| row.item.value == *key)
        };
        let rows = tree.rows(&items);
        let gone = |key: &mut String| place(&rows, key).is_none();
        if self.0.hovered.borrow_mut().take_if(gone).is_some() {
            self.0.motion.still();
        }
        let Some(key) = tree.highlight().cloned() else {
            return;
        };
        if place(&rows, &key).is_none() {
            // No row has this key, so this only moves the highlight to an ancestor.
            tree.on(Input::Toggle(key), &items);
            if tree.highlight().is_none() {
                let at = self.0.at.get().min(rows.len());
                let (before, after) = rows.split_at(at);
                let near = after.iter().chain(before.iter().rev());
                let near = near.map(|row| row.item).find(|item| !item.disabled);
                if let Some(item) = near {
                    tree.set_highlight(item.value.clone());
                }
            }
        }
        if let Some(at) = tree.highlight().and_then(|key| place(&rows, key)) {
            self.0.at.set(at);
        }
    }

    /// Returns the key that was selected, if it was not already.
    fn on(&self, input: Input<String>) -> Option<String> {
        if !matches!(input, Input::Press(_) | Input::Toggle(_)) {
            self.0.motion.still();
            self.0.hovered.take();
            self.enter();
        }
        let items = self.0.items.borrow();
        let mut tree = self.0.tree.borrow_mut();
        let mut chosen = None;
        for event in tree.on(input, &items) {
            match event {
                Event::Opened(..) => {}
                Event::Show(target) => self.reveal(&tree, &items, &target),
                Event::Activate(key) => {
                    tree.on(Input::Toggle(key.clone()), &items);
                    let before = self.0.selected.replace(Some(key.clone()));
                    chosen = Some(key).filter(|key| before.as_ref() != Some(key));
                }
            }
        }
        chosen
    }

    fn reveal(&self, tree: &Core<String>, items: &[Item], target: &Reveal<String>) {
        let area = &self.0.area;
        match target {
            Reveal::Start => {
                area.set_offset(Orientation::Vertical, 0.);
                area.handle().scroll_to_item(0);
            }
            Reveal::Head(key) | Reveal::Row(key) => {
                let rows = tree.rows(items);
                if let Some(at) = rows.iter().position(|row| row.item.value == *key) {
                    area.handle().scroll_to_item(at);
                }
            }
        }
    }

    /// `None` leaves the key to the elements around the tree.
    fn key(&self, event: &KeyDownEvent, rtl: bool) -> Option<Input<String>> {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        if mods.function || mods.control || mods.platform || mods.alt {
            return None;
        }
        if let Some(nav) = navigation(event, Focus::Real) {
            return Some(Input::Nav(nav));
        }
        let now = self.now();
        Some(match stroke.key.as_str() {
            "right" if !mods.shift && !rtl => Input::In,
            "left" if !mods.shift && rtl => Input::In,
            "left" | "right" if !mods.shift => Input::Out,
            "enter" if !mods.shift => Input::Activate,
            "space" if !mods.shift => Input::Space { now },
            _ => match typed(event)? {
                '*' => Input::OpenSiblings,
                c => Input::Type { c, now },
            },
        })
    }

    /// Give `element` an ID. Put the returned view inside it. `face` draws a
    /// row and a place for its chevron, which toggles without selecting.
    /// `on_select` receives a newly selected key.
    pub fn bind(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        face: impl Fn(Row<'_>, Div) -> Div,
        on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Stateful<Div>) {
        self.connect(element, options, None, face, on_select, window, cx)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The arguments of `bind`, and how rows move"
    )]
    fn connect(
        &self,
        element: Stateful<Div>,
        options: Options<'_>,
        live: Option<&Live>,
        face: impl Fn(Row<'_>, Div) -> Div,
        on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Stateful<Div>) {
        let state = &self.0;
        let Options { rtl, disabled, .. } = options;
        state.rtl.set(rtl);
        if *state.items.borrow() != options.items {
            state.items.replace(options.items.to_vec());
        }
        if let Some(live) = live {
            self.reflect(&options, live, window);
        }
        self.recover();
        if disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        let focused = !disabled && self.is_focus_visible(window);
        if state.focused.replace(focused) != focused && focused {
            self.on(Input::Enter);
        }
        let page = window.current_view();
        let on_select: Select = Rc::new(on_select);
        let send = self.sender(on_select.clone(), page);
        let view = self.view(
            options,
            focused,
            live.map(|live| &live.send),
            face,
            &send,
            page,
        );
        let view = state.area.view(view, Axis::Vertical);
        let element = element
            .role(Role::Tree)
            .aria_label(options.name.to_owned())
            .child(state.motion.follow(&state.area, send, window));
        if disabled {
            return (element.aria_description("Disabled"), view);
        }
        let this = self.clone();
        let handler = live.map(|live| live.reorder.handler.clone());
        let element = element
            .track_focus(&state.focus)
            .on_key_down(move |event, window, cx| {
                if window.default_prevented() {
                    return;
                }
                if let Some(handler) = &handler {
                    match this.move_key(event, handler, window, cx) {
                        Keyed::Pass => {}
                        Keyed::Leave => return cx.notify(page),
                        Keyed::Done => {
                            window.prevent_default();
                            cx.stop_propagation();
                            return cx.notify(page);
                        }
                    }
                }
                let Some(input) = this.key(event, rtl) else {
                    return;
                };
                window.prevent_default();
                cx.stop_propagation();
                if event.is_held && matches!(input, Input::Activate | Input::Space { .. }) {
                    return;
                }
                if let Some(key) = this.on(input) {
                    on_select(&key, window, cx);
                }
                cx.notify(page);
            });
        (element, view)
    }

    fn sender(&self, on_select: Select, page: EntityId) -> Send {
        let this = self.clone();
        Rc::new(move |pointer, window, cx| {
            match pointer {
                Pointer::Point(key) => drop(this.0.hovered.replace(Some(key))),
                Pointer::Leave => drop(this.0.hovered.take()),
                Pointer::Press(key, _) => {
                    if let Some(key) = this.on(Input::Press(key)) {
                        on_select(&key, window, cx);
                    }
                }
            }
            cx.notify(page);
        })
    }

    fn view(
        &self,
        options: Options<'_>,
        focused: bool,
        moves: Option<&drag::Send>,
        face: impl Fn(Row<'_>, Div) -> Div,
        send: &Send,
        page: EntityId,
    ) -> Stateful<Div> {
        let state = &self.0;
        let tree = state.tree.borrow();
        let rows = tree.rows(options.items);
        let mut sizes: HashMap<Option<&String>, usize> = HashMap::new();
        for row in &rows {
            *sizes.entry(row.parent).or_default() += 1;
        }
        let mut seen: HashMap<Option<&String>, usize> = HashMap::new();
        let hovered = state.hovered.borrow();
        let dragging = state.moves.hold.at().is_some();
        let mut view = div().id("view").flex().flex_col();
        for row in rows {
            let key = &row.item.value;
            let position = seen.entry(row.parent).or_default();
            *position += 1;
            let lit = tree.highlight() == Some(key);
            let live = !row.item.disabled && !options.disabled;
            let light = if lit && focused {
                Light::Keyboard
            } else if live && !dragging && hovered.as_ref() == Some(key) {
                Light::Pointer
            } else {
                Light::Off
            };
            let shown = Row {
                item: row.item,
                level: row.level,
                open: row.open,
                selected: self.is_selected(key),
                light,
            };
            let chevron = div().when(live && shown.is_branch(), |el| {
                let (this, key) = (self.clone(), key.clone());
                el.child(
                    div()
                        .id("toggle")
                        .absolute()
                        .inset_0()
                        .on_click(move |_, _, cx| {
                            this.on(Input::Toggle(key.clone()));
                            cx.stop_propagation();
                            cx.notify(page);
                        }),
                )
            });
            let name = format!("{}:{key}", options.id);
            let el = face(shown, chevron)
                .id(SharedString::from(key.clone()))
                .debug_selector(move || name)
                .role(Role::TreeItem)
                .aria_label(row.item.label.clone())
                .aria_level(row.level)
                .aria_position_in_set(*position)
                .aria_size_of_set(sizes.get(&row.parent).copied().unwrap_or(1))
                .aria_selected(shown.selected)
                .when(shown.is_branch(), |el| el.aria_expanded(shown.open))
                .when(lit, Stateful::aria_active_descendant)
                .when(self.is_moving(key), |el| el.aria_description("Picked up"))
                .flex_none();
            view = view.child(if live {
                let send = send.clone();
                let el = state.motion.watch(el, key.clone(), send.clone());
                let el = match moves {
                    Some(moves) => state.moves.hold.whole(el, key, moves),
                    None => el,
                };
                let key = key.clone();
                el.on_click(move |event, window, cx| {
                    send(Pointer::Press(key.clone(), event.modifiers()), window, cx);
                })
            } else {
                el.aria_description("Disabled")
            });
        }
        view
    }
}

impl gpui::Focusable for Tree {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}
