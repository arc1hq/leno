//! A text field that filters a list of options. Keep an [`Entity<Combobox>`] in
//! the view and subscribe to [`Event`]. On each render call [`Combobox::sync`],
//! then bind the field, its text and, while it is open, the list.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AbsoluteLength, Anchor, AnyElement, App, Bounds, Context, Div, Edges, Entity, EventEmitter,
    FocusHandle, Focusable, KeyDownEvent, MouseButton, Pixels, Role, SharedString, Stateful,
    Subscription, Window,
    accesskit::{AutoComplete, HasPopup, Node},
    canvas, deferred, div,
    prelude::*,
    px,
};
pub use leno::behavior::filter::Matching;
use leno::{
    behavior::{
        async_options::NEAR_OPTIONS,
        chips::{Input as Chips, Key as ChipKey},
        choice::Mode,
        listbox::{Focus as Keys, Input as Move, Reveal},
        roving::Orientation,
    },
    pattern::combobox::{Combobox as Core, Event as Effect, Focus, Form, Input, Key, List as Rows},
};

pub use crate::rows::{Choice, Face, Item, Row};
use crate::{
    async_options::{AsyncOptions, News, Notice, RETRY, Source, tail},
    choices::{Status, button},
    cover::{Cover, cover},
    held::{is_held, released},
    input::{self, Editor},
    listbox::{navigation, typed},
    panels::{MARGIN, attached},
    rows::{self, List, Motion, Pointer},
    scroll_area::{Axis, ScrollArea},
};

/// What a field reports. Read the new state from the [`Combobox`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The chosen options changed or, with free text, the text did.
    Change,
    /// Free text was settled with Return, a suggestion or leaving the field.
    Commit,
}

struct Chip {
    focus: FocusHandle,
    _blur: Subscription,
}

/// Model for one field. It holds the chosen keys and the editor.
pub struct Combobox {
    core: Core<String>,
    editor: Entity<Editor>,
    chosen: Vec<String>,
    /// The settled text of a single field.
    label: SharedString,
    rows: rows::Rows,
    /// The labels of the chosen options, for when a server leaves them out.
    names: Vec<(String, SharedString)>,
    /// The matching rows of an open list, best first.
    shown: rows::Rows,
    chips: Vec<Chip>,
    motion: Motion,
    area: ScrollArea,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The room of the open list when it was last drawn.
    height: Cell<Option<Pixels>>,
    /// Where the open list is.
    list: Rc<Cell<Bounds<Pixels>>>,
    cover: Option<Cover>,
    free: bool,
    external: bool,
    /// A list without a row draws nothing.
    bare: bool,
    source: Option<Rc<dyn Source>>,
    /// What the source said when the rows were last taken.
    notice: Notice,
}

impl EventEmitter<Event> for Combobox {}

impl Focusable for Combobox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

/// The list for one render.
#[derive(Clone, Copy)]
pub struct Popup<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// The headings that `Row::Label` refers to by index.
    pub groups: &'a [SharedString],
    /// From [`Combobox::room`].
    pub room: Room,
}

/// Where a list fits beside its field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub above: bool,
    pub gap: Pixels,
    pub width: Pixels,
    /// The most height the list can take.
    pub height: Pixels,
}

impl Combobox {
    /// One option at most. The field shows its label.
    pub fn single(chosen: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let core = Core::new(Form::Field, Mode::Single);
        Self::new(core, chosen.into_iter().collect(), "", window, cx)
    }

    /// Any number of options, in the order they were chosen.
    pub fn multiple(chosen: Vec<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let core = Core::new(Form::Field, Mode::Multiple);
        Self::new(core, chosen, "", window, cx)
    }

    /// Text with suggestions. Nothing is highlighted until an arrow key, and
    /// [`Self::text`] is the value.
    pub fn free_text(text: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let core = Core::new(Form::Field, Mode::Single).free_text();
        let mut this = Self::new(core.with_text(text), Vec::new(), text, window, cx);
        this.free = true;
        this
    }

    fn new(
        core: Core<String>,
        chosen: Vec<String>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| Editor::new(text, window, cx));
        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            input::Event::Change => this.edited(window, cx),
            input::Event::Focus(false) => this.left(window, cx),
            input::Event::Focus(true) | input::Event::Submit => {}
        })
        .detach();
        Self {
            free: false,
            external: false,
            bare: false,
            core,
            editor,
            chosen,
            label: text.to_owned().into(),
            rows: rows::Rows::default(),
            names: Vec::new(),
            shown: rows::Rows::default(),
            chips: Vec::new(),
            motion: Motion::default(),
            area: ScrollArea::new("options", cx),
            bounds: Rc::default(),
            height: Cell::default(),
            list: Rc::default(),
            cover: None,
            source: None,
            notice: Notice::None,
        }
    }

    /// Load the options from elsewhere. The source follows the text from now on,
    /// and loads more as the end comes near. Build the rows from its items, and
    /// pass them through [`Notice::rows`] with an option of the key [`RETRY`].
    pub fn set_source<T: 'static, E: 'static>(&mut self, source: &Entity<AsyncOptions<T, E>>) {
        self.set_matching(Matching::External);
        self.source = Some(Rc::new(source.clone()));
    }

    /// Whether the options come from a source.
    pub fn has_source(&self) -> bool {
        self.source.is_some()
    }

    /// What an open list shows besides its options.
    pub fn notice(&self, cx: &App) -> Notice {
        let source = self.source.as_ref().filter(|_| self.is_open());
        source.map_or(Notice::None, |source| source.notice(cx))
    }

    /// What to announce with [`announcement`](crate::async_options::announcement).
    pub fn news(&self, cx: &App) -> Option<(u64, News)> {
        self.source.as_ref().filter(|_| self.is_open())?.news(cx)
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered.
    pub fn set_matching(&mut self, matching: Matching) {
        self.external = matching == Matching::External;
        self.core = self.core.clone().matching(matching);
    }

    /// Draw no list while no row matches. Escape, Return and Tab then go to what
    /// is around the field.
    pub fn hide_when_empty(&mut self, hide: bool) {
        self.bare = hide;
        self.uncover();
    }

    pub fn chosen(&self) -> &[String] {
        &self.chosen
    }

    /// Replace the choice without an event.
    pub fn choose(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        self.chosen = keys;
        if self.core.mode() == Mode::Single {
            self.chosen.truncate(1);
        }
        self.remember();
        cx.notify();
    }

    /// The text in the field.
    pub fn text(&self) -> &str {
        self.core.text()
    }

    /// Replace free text and close the list, without an event.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let list = Rows {
            rows: &[],
            chosen: &self.chosen,
            label: text,
        };
        self.core.on(Input::OutsidePress, &list);
        self.core.on(Input::Value, &list);
        self.label = text.to_owned().into();
        self.cover = None;
        self.shown = rows::Rows::default();
        let text = self.core.text().to_owned();
        self.editor.update(cx, |editor, cx| {
            if editor.text() != text {
                editor.set_text(&text, window, cx);
            }
        });
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.core.is_open()
    }

    /// Whether an open list has something to draw.
    pub fn is_shown(&self) -> bool {
        self.is_open() && !(self.is_empty() && self.is_bare())
    }

    fn is_bare(&self) -> bool {
        match self.notice {
            // An answer that is on its way opens the list with its options.
            Notice::None => self.bare || self.source.is_some(),
            Notice::Empty => self.bare,
            Notice::Loading | Notice::LoadingMore | Notice::Failed | Notice::FailedMore => false,
        }
    }

    /// Forget where the list was once it is not drawn, so it blocks no press there.
    fn uncover(&self) {
        if !self.is_shown() {
            self.list.take();
        }
    }

    /// The option that Return picks.
    pub fn highlight(&self) -> Option<&str> {
        self.core.highlight().map(String::as_str)
    }

    pub fn is_multiple(&self) -> bool {
        self.core.mode() == Mode::Multiple
    }

    /// Whether an open list has no option to show.
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Whether there is anything for a clear button to remove.
    pub fn is_clearable(&self) -> bool {
        self.core.shows_clear(&self.chosen)
    }

    /// The label of each chosen option.
    pub fn labels(&self) -> Vec<SharedString> {
        let label = |key: &String| self.name(key).unwrap_or_else(|| key.clone().into());
        self.chosen.iter().map(label).collect()
    }

    fn name(&self, key: &str) -> Option<SharedString> {
        let kept = || self.names.iter().find(|(k, _)| k == key);
        let label = self.rows.label(key);
        label.or_else(|| {
            kept()
                .filter(|_| self.external)
                .map(|(_, name)| name.clone())
        })
    }

    fn remember(&mut self) {
        let named = |key: &String| Some((key.clone(), self.name(key)?));
        self.names = self.chosen.iter().filter_map(named).collect();
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// The scrolling of the open list, for drawing bars over it.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// Whether the text or a chip has focus.
    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.editor.focus_handle(cx).is_focused(window) || self.focused_chip(window).is_some()
    }

    pub fn focused_chip(&self, window: &Window) -> Option<usize> {
        self.chips.iter().position(|c| c.focus.is_focused(window))
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(Input::OutsidePress, window, cx);
    }

    /// Take the rows of this render. Every key is unique.
    pub fn sync(
        model: &Entity<Self>,
        rows: &[Row<'_, String>],
        disabled: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        model.update(cx, |this, cx| {
            this.notice = this.notice(cx);
            this.uncover();
            let rows = rows::Rows::new(rows);
            let moved = this.rows != rows;
            this.rows = rows;
            this.remember();
            if moved && this.is_open() {
                this.apply(Input::RowsChanged, window, cx);
            }
            let label = this.settled();
            if this.label != label {
                this.label = label;
                this.apply(Input::Value, window, cx);
            }
            if disabled && this.is_open() {
                this.close(window, cx);
            }
            while this.chips.len() < this.chosen.len() {
                let focus = cx.focus_handle().tab_stop(false);
                let blur = cx.on_blur(&focus, window, Self::left);
                this.chips.push(Chip { focus, _blur: blur });
            }
        });
    }

    fn settled(&self) -> SharedString {
        if self.free || self.is_multiple() {
            return self.label.clone();
        }
        let key = self.chosen.first();
        key.and_then(|key| self.name(key)).unwrap_or_default()
    }

    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).text().to_owned();
        if text == self.core.text() {
            return;
        }
        self.apply(Input::Edit(text), window, cx);
        if self.free {
            cx.emit(Event::Change);
        }
    }

    /// Focus may have moved between the text and a chip.
    fn left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_focused(window, cx) {
            self.apply(Input::FocusOut, window, cx);
        }
    }

    /// Returns whether the input was used.
    fn apply(&mut self, input: Input<String>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.retries(&input) {
            self.retry(window, cx);
            return true;
        }
        let rows = self.rows.clone();
        let view = rows.view();
        let chosen = self.chosen.clone();
        let label = self.label.clone();
        let list = Rows {
            rows: &view,
            chosen: &chosen,
            label: &label,
        };
        let pointed = matches!(input, Input::List(Move::Point(_) | Move::Leave));
        let cleared = input == Input::ClearPress;
        let effects = self.core.on(input, &list);
        if !pointed {
            self.motion.still();
            self.shown = if self.is_open() {
                rows::Rows::new(self.core.shown(&view).rows())
            } else {
                rows::Rows::default()
            };
            self.uncover();
        }
        let mut used = true;
        let suggested = self.free && effects.iter().any(|e| matches!(e, Effect::Pick(_)));
        for effect in effects {
            match effect {
                Effect::Open => {
                    self.motion.restart();
                    self.area.set_offset(Orientation::Vertical, 0.);
                    let list = self.list.clone();
                    list.take();
                    let contains = move |at| list.get().contains(&at);
                    self.cover = Some(cover(contains, window, cx));
                }
                Effect::Close(_) => self.cover = None,
                Effect::Pick(_) if self.free => {}
                Effect::Pick(key) => {
                    self.label = rows.label(&key).unwrap_or_default();
                    if !self.is_multiple() {
                        if self.chosen.first() == Some(&key) {
                            continue;
                        }
                        self.chosen.clear();
                    }
                    self.chosen.push(key);
                    self.remember();
                    cx.emit(Event::Change);
                }
                Effect::Unpick(key) => {
                    self.chosen.retain(|k| *k != key);
                    cx.emit(Event::Change);
                }
                Effect::Clear => {
                    self.chosen.clear();
                    self.label = SharedString::default();
                    cx.emit(Event::Change);
                }
                Effect::Text(text) => {
                    self.editor
                        .update(cx, |editor, cx| editor.set_text(&text, window, cx));
                    if suggested {
                        cx.emit(Event::Change);
                    } else if self.free && cleared {
                        cx.emit(Event::Change);
                        if self.label.as_ref() != text {
                            self.label = text.into();
                            cx.emit(Event::Commit);
                        }
                    }
                }
                Effect::Commit(text) => {
                    self.label = text.into();
                    cx.emit(Event::Commit);
                }
                Effect::Focus(Focus::Input) => self.editor.focus_handle(cx).focus(window, cx),
                Effect::Focus(Focus::Chip(at)) => {
                    if let Some(chip) = self.chips.get(at) {
                        chip.focus.focus(window, cx);
                    }
                }
                Effect::Show(target) => rows::reveal(&self.area, &self.shown.view(), &target),
                Effect::Pass => used = false,
            }
        }
        if suggested {
            // The text may have been the suggestion's label already.
            self.label = self.core.text().to_owned().into();
            cx.emit(Event::Commit);
        }
        self.load(cx);
        cx.notify();
        used
    }

    /// Keep the source up with the text and the highlight.
    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.source.clone() else {
            return;
        };
        source.follow(self.is_open(), self.core.query(), cx);
        self.notice = self.notice(cx);
        if source.wants_more(cx)
            && let Some(key) = self.core.highlight()
            && self.shown.after(key).is_some_and(|n| n <= NEAR_OPTIONS)
        {
            source.near_end(cx);
        }
    }

    fn retries(&self, input: &Input<String>) -> bool {
        self.source.is_some()
            && self.is_open()
            && match input {
                Input::List(Move::Press(key)) => key == RETRY,
                Input::List(Move::Activate) | Input::Key(Key::Return) => {
                    self.highlight() == Some(RETRY)
                }
                Input::List(_)
                | Input::Key(_)
                | Input::Edit(_)
                | Input::InputPress
                | Input::TriggerPress
                | Input::Rest(_)
                | Input::Chips(_)
                | Input::ClearPress
                | Input::OutsidePress
                | Input::FocusOut
                | Input::RowsChanged
                | Input::Value => false,
            }
    }

    fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The retry goes away, so the highlight waits at the last option for more.
        if let Some(key) = self.shown.last_but(RETRY) {
            self.apply(Input::List(Move::Light(key)), window, cx);
        }
        if let Some(source) = self.source.clone() {
            source.retry(cx);
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mods = event.keystroke.modifiers;
        let held = is_held(event, cx);
        if let Some(nav) = navigation(event, Keys::Virtual) {
            let open = self.is_open();
            self.apply(Input::List(Move::Nav(nav)), window, cx);
            // A closed list only opens for the arrows.
            return open || self.is_open();
        }
        if mods.modified() {
            return false;
        }
        let key = event.keystroke.key.as_str();
        // Holding Backspace empties the text and leaves the chips.
        if held
            && (matches!(key, "enter" | "escape") || (key == "backspace" && self.text().is_empty()))
        {
            return true;
        }
        let hidden = self.is_open() && !self.is_shown();
        if hidden && (key == "escape" || (key == "enter" && self.text().trim().is_empty())) {
            self.close(window, cx);
            return false;
        }
        let input = match key {
            "enter" => Input::Key(Key::Return),
            "escape" => Input::Key(Key::Escape),
            "tab" => Input::Key(Key::Tab),
            "backspace" => Input::Chips(Chips::Backspace {
                empty: self.text().is_empty(),
            }),
            "left" => Input::Chips(Chips::Left {
                at_start: self.editor.read(cx).is_at_start(),
            }),
            _ => return false,
        };
        self.apply(input, window, cx)
    }

    fn chip_key(
        &mut self,
        at: usize,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mods = event.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt || mods.function {
            return false;
        }
        let held = is_held(event, cx);
        let key = event.keystroke.key.as_str();
        if held && matches!(key, "backspace" | "delete" | "enter" | "space" | "escape") {
            return true;
        }
        let key = match key {
            "escape" if !mods.shift => return self.apply(Input::Key(Key::Escape), window, cx),
            "left" => ChipKey::Left,
            "right" => ChipKey::Right,
            "backspace" => ChipKey::Backspace,
            "delete" => ChipKey::Delete,
            "enter" => ChipKey::Return,
            "space" => ChipKey::Space,
            "up" => ChipKey::Up,
            "down" => ChipKey::Down,
            _ => {
                let Some(c) = typed(event) else {
                    return false;
                };
                self.apply(Input::Chips(Chips::Chip(at, ChipKey::Type)), window, cx);
                self.editor
                    .update(cx, |editor, cx| editor.insert(&c.to_string(), window, cx));
                return true;
            }
        };
        self.apply(Input::Chips(Chips::Chip(at, key)), window, cx)
    }

    /// Bind the box around the text. The list opens below it.
    pub fn field(model: &Entity<Self>, mut element: Stateful<Div>, cx: &App) -> Stateful<Div> {
        let this = model.read(cx);
        let bounds = this.bounds.clone();
        let open = this.is_open();
        // An absolute child fills the box inside the border.
        let border = element.style().border_widths.clone();
        let measure = canvas(
            move |at, window, _| {
                let rem = window.rem_size();
                let wide = |side: Option<AbsoluteLength>| side.map_or(px(0.), |w| w.to_pixels(rem));
                let at = at.extend(Edges {
                    top: wide(border.top),
                    right: wide(border.right),
                    bottom: wide(border.bottom),
                    left: wide(border.left),
                });
                if bounds.replace(at) != at && open {
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        );
        let element = element
            .relative()
            .child(measure.absolute().inset_0().size_full());
        if !open {
            return element;
        }
        let (model, list) = (model.clone(), this.list.clone());
        element.on_mouse_down_out(move |event, window, cx| {
            if !list.get().contains(&event.position) {
                model.update(cx, |this, cx| {
                    this.apply(Input::OutsidePress, window, cx);
                });
            }
        })
    }

    /// Bind the text. `input` carries the field's name and state.
    /// A press opens the list unless the text is free.
    pub fn input(
        model: &Entity<Self>,
        input: input::Input,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let keys = model.clone();
        let editor = model.read(cx).editor.clone();
        let fixed = input.is_fixed();
        let element = input
            .on_key(move |event, window, cx| {
                keys.update(cx, |this, cx| this.key(event, window, cx))
            })
            .build(&editor, window, cx);
        let this = model.read(cx);
        let open = this.is_shown();
        let active = this.core.active().filter(|_| open);
        let active = active.and_then(|key| {
            let chosen = this.chosen.contains(key);
            Some((this.rows.label(key)?, chosen))
        });
        let element = released(element)
            .role(Role::EditableComboBox)
            .aria_expanded(open)
            .a11y_synthetic_children(move |tree| {
                let node = tree.parent_node();
                node.set_has_popup(HasPopup::Listbox);
                node.set_auto_complete(AutoComplete::List);
                describe_active(tree, active);
            });
        if fixed {
            return element;
        }
        Self::pressable(model, element, cx)
    }

    /// Open the list on a press of `element`, such as the padding around the text.
    /// The text of a single field is selected then, for typing to replace it.
    pub fn pressable(model: &Entity<Self>, element: Stateful<Div>, cx: &App) -> Stateful<Div> {
        if model.read(cx).free {
            return element;
        }
        let model = model.clone();
        element.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if model.read(cx).is_open() {
                return;
            }
            // The editor would put its caret under the pointer.
            window.prevent_default();
            cx.stop_propagation();
            window.request_virtual_keyboard();
            model.update(cx, |this, cx| {
                this.press_open(Input::InputPress, window, cx);
            });
        })
    }

    fn press_open(&mut self, input: Input<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.focus_handle(cx).focus(window, cx);
        self.apply(input, window, cx);
        if self.is_open() && !self.is_multiple() {
            self.editor
                .update(cx, |editor, cx| editor.select_all(window, cx));
        }
    }

    /// Bind the arrow at the end of the field. Assistive technology opens the
    /// list from the field itself.
    pub fn trigger(model: &Entity<Self>, element: Stateful<Div>) -> Stateful<Div> {
        Self::press(model, element, Input::TriggerPress)
    }

    /// Bind a button that empties the field. Give it an accessible name.
    pub fn clear(model: &Entity<Self>, element: Stateful<Div>) -> Stateful<Div> {
        let model = model.clone();
        let element = element.on_mouse_down(MouseButton::Left, rows::hold_focus);
        button(element, Status::Enabled, move |_, window, cx| {
            model.update(cx, |this, cx| {
                this.apply(Input::ClearPress, window, cx);
            });
        })
    }

    /// Bind the button that removes a chip. Give it an accessible name.
    pub fn remove(model: &Entity<Self>, at: usize, element: Stateful<Div>) -> Stateful<Div> {
        let input = Input::Chips(Chips::Remove(at));
        Self::press(model, element.role(Role::Button), input)
    }

    fn press(model: &Entity<Self>, element: Stateful<Div>, input: Input<String>) -> Stateful<Div> {
        let model = model.clone();
        element
            .on_mouse_down(MouseButton::Left, rows::hold_focus)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                model.update(cx, |this, cx| this.press_open(input.clone(), window, cx));
            })
    }

    /// Bind the chip of the chosen option at `at`. The arrow keys reach it from
    /// the text.
    pub fn chip(
        model: &Entity<Self>,
        at: usize,
        element: Stateful<Div>,
        cx: &App,
    ) -> Stateful<Div> {
        let this = model.read(cx);
        let name = this.labels().get(at).cloned().unwrap_or_default();
        let element = element.role(Role::ListItem).aria_label(name);
        let Some(chip) = this.chips.get(at) else {
            return element;
        };
        let keys = model.clone();
        released(element)
            .track_focus(&chip.focus)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(move |event, window, cx| {
                if keys.update(cx, |this, cx| this.chip_key(at, event, window, cx)) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
    }

    /// The side of the field for a list that wants `height`. It opens below unless
    /// it only fits, or fits better, above. Pass the height of every row, so that
    /// the list keeps its side while someone types.
    pub fn room(&self, gap: Pixels, height: Pixels, window: &Window) -> Room {
        let at = self.bounds.get();
        let (over, under) = (at.top(), window.viewport_size().height - at.bottom());
        let above = under - gap - MARGIN < height && over > under;
        let side = if above { over } else { under };
        Room {
            above,
            gap,
            width: at.size.width,
            height: (side - gap - MARGIN).max(px(1.)),
        }
    }

    /// The open list. `panel` draws the surface around the view, which holds the
    /// rows and scrolls them.
    pub fn popup(
        model: &Entity<Self>,
        popup: Popup<'_>,
        face: impl Fn(Face<'_>) -> Div,
        panel: impl FnOnce(Stateful<Div>, Stateful<Div>) -> AnyElement,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let this = model.read(cx);
        let bounds = this.bounds.get();
        if !this.is_open() || bounds.is_empty() {
            this.height.set(None);
            return None;
        }
        let height = popup.room.height;
        let before = this.height.replace(Some(height));
        if before.is_some_and(|before| before > height)
            && let Some(key) = this.core.highlight()
        {
            // New chips can grow the field into the list.
            rows::reveal(&this.area, &this.shown.view(), &Reveal::Row(key.clone()));
        }
        let events = model.clone();
        let send: rows::Send = Rc::new(move |pointer, window, cx| {
            let input = match pointer {
                Pointer::Point(key) => Move::Point(key),
                Pointer::Leave => Move::Leave,
                Pointer::Press(key, _) => Move::Press(key),
            };
            events.update(cx, |this, cx| {
                this.apply(Input::List(input), window, cx);
            });
        });
        let track = this.motion.follow(&this.area, send.clone(), window);
        let id = format!("{}:list", popup.id);
        let view = List {
            id: popup.id,
            rows: &this.shown.view(),
            groups: popup.groups,
            lit: this.highlight(),
            chosen: &this.chosen,
            motion: &this.motion,
            send: Some(send),
        }
        .fill(div().id("view"), face);
        let multiple = this.is_multiple();
        let list = this.list.clone();
        let measure = canvas(move |at, _, _| list.set(at), |_, (), _, _| {});
        let tail = this.source.as_ref().and_then(|s| tail(s, &this.area, cx));
        let base = rows::floating(div().id(SharedString::from(id.clone())))
            .debug_selector(move || id)
            .children(tail)
            .child(track)
            .child(measure.absolute().inset_0().size_full())
            .role(Role::ListBox)
            .aria_label(popup.name.to_owned())
            .a11y_synthetic_children(move |tree| {
                if multiple {
                    tree.parent_node().set_multiselectable();
                }
            });
        let list = panel(base, this.area.view(view, Axis::Vertical));
        let edge = if popup.room.above {
            Anchor::TopLeft
        } else {
            Anchor::BottomLeft
        };
        let place = attached(bounds, edge, popup.room.gap).child(list);
        Some(deferred(place).priority(100).into_any_element())
    }
}

/// GPUI keeps node IDs private and draws the list outside the field's subtree,
/// so the field carries its own copy of the highlighted option.
pub(crate) fn describe_active(
    tree: &mut gpui::A11ySubtreeBuilder<'_>,
    active: Option<(SharedString, bool)>,
) {
    let Some((label, chosen)) = active else {
        return;
    };
    let id = tree.synthetic_node_id("active");
    let mut node = Node::new(Role::ListBoxOption);
    node.set_label(label.to_string());
    node.set_selected(chosen);
    if tree.push_child(id, node) {
        tree.parent_node().set_active_descendant(id);
    }
}
