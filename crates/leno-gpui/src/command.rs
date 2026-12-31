//! A searchable list of commands. Focus stays in the field, and Return runs the
//! highlighted command. Keep an [`Entity<Command>`] in the view and subscribe to
//! [`Event`]. On each render call [`Command::sync`], then bind the field and list.

use std::rc::Rc;

use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Role, SharedString, Stateful, Window,
    accesskit::{AutoComplete, HasPopup},
    div,
    prelude::*,
};
use leno::{
    behavior::{filter::Matching, listbox::Focus as Keys},
    pattern::command::{Command as Core, Event as Effect, Input},
};

pub use crate::rows::{Choice, Face, Item, Row};
use crate::{
    combobox::describe_active,
    held::{is_held, released},
    input::{self, Editor},
    listbox::navigation,
    panels::{Popup, Surface},
    rows::{self, List, Motion, Pointer},
    scroll_area::{Axis, ScrollArea},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Run the command with this key.
    Run(String),
    /// Backspace was pressed in an empty field. Go up a page if there is one.
    Back,
}

/// Model for one palette. It holds the search text, the highlight and, for a
/// palette over the window, whether it is open.
pub struct Command {
    core: Core<String>,
    editor: Entity<Editor>,
    rows: rows::Rows,
    /// The matching rows, best first.
    shown: rows::Rows,
    lit: Option<String>,
    motion: Motion,
    area: ScrollArea,
    popup: Popup,
}

impl EventEmitter<Event> for Command {}

impl Focusable for Command {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

/// The list for one render.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// The headings that `Row::Label` refers to by index.
    pub groups: &'a [SharedString],
}

impl Command {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            input::Event::Change => {
                let text = this.editor.read(cx).text().to_owned();
                this.apply(Input::Edit(text), window, cx);
            }
            input::Event::Focus(_) | input::Event::Submit => {}
        })
        .detach();
        let popup = Popup::dialog("command", cx);
        popup.set_initial_focus(Some(editor.focus_handle(cx)));
        Self {
            core: Core::new(),
            editor,
            rows: rows::Rows::default(),
            shown: rows::Rows::default(),
            lit: None,
            motion: Motion::default(),
            area: ScrollArea::new("options", cx),
            popup,
        }
    }

    /// The search text.
    pub fn text(&self) -> &str {
        self.core.text()
    }

    /// Use [`Matching::External`] for rows that a server matched and ordered.
    pub fn set_matching(&mut self, matching: Matching) {
        self.core = self.core.clone().matching(matching);
    }

    /// The command that Return runs.
    pub fn highlight(&self) -> Option<&str> {
        self.lit.as_deref()
    }

    /// Whether no command matches the text.
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// The scrolling of the list, for drawing bars over it.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// The dialog around the palette. An inline palette leaves it closed.
    pub fn popup(&self) -> &Popup {
        &self.popup
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Open the dialog with an empty field. Focus returns to where it is now.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() {
            self.motion.restart();
            self.reset(window, cx);
            self.popup.open(window, cx);
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.popup.close(window, cx);
        cx.notify();
    }

    /// Empty the field and highlight the first command.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(Input::Reset, window, cx);
    }

    /// Take the rows of this render. Every key is unique, and the rows of one
    /// group follow its label.
    pub fn sync(model: &Entity<Self>, rows: &[Row<'_, String>], window: &mut Window, cx: &mut App) {
        let rows = rows::Rows::new(rows);
        if model.read(cx).rows != rows {
            model.update(cx, |this, cx| {
                this.rows = rows;
                this.apply(Input::RowsChanged, window, cx);
            });
        }
    }

    fn apply(&mut self, input: Input<String>, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows.clone();
        let view = rows.view();
        let pointed = matches!(input, Input::Point(_));
        let effects = self.core.on(input, &view);
        if !pointed {
            self.motion.still();
        }
        let shown = self.core.shown(&view);
        self.lit = self.core.highlight_in(&shown);
        if !pointed {
            self.shown = rows::Rows::new(shown.rows());
        }
        for effect in effects {
            match effect {
                Effect::Run(key) => {
                    self.popup.close(window, cx);
                    cx.emit(Event::Run(key));
                }
                Effect::Show(target) => rows::reveal(&self.area, &self.shown.view(), &target),
                Effect::Text(text) => self
                    .editor
                    .update(cx, |editor, cx| editor.set_text(&text, window, cx)),
                Effect::Back => cx.emit(Event::Back),
                Effect::Close => {}
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(nav) = navigation(event, Keys::Virtual) {
            self.apply(Input::Nav(nav), window, cx);
            return true;
        }
        if event.keystroke.modifiers.modified() {
            return false;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                if !event.is_held {
                    self.apply(Input::Return, window, cx);
                }
                true
            }
            "backspace" => {
                let held = is_held(event, cx);
                if !self.text().is_empty() {
                    return false;
                }
                if !held {
                    self.apply(Input::Back, window, cx);
                }
                true
            }
            _ => false,
        }
    }

    /// Bind the search field.
    pub fn input(
        model: &Entity<Self>,
        input: input::Input,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let keys = model.clone();
        let editor = model.read(cx).editor.clone();
        let element = input
            .on_key(move |event, window, cx| {
                keys.update(cx, |this, cx| this.key(event, window, cx))
            })
            .build(&editor, window, cx);
        let this = model.read(cx);
        let active = this.highlight();
        let active = active.and_then(|key| Some((this.rows.label(key)?, true)));
        released(element)
            .role(Role::EditableComboBox)
            .aria_expanded(true)
            .a11y_synthetic_children(move |tree| {
                let node = tree.parent_node();
                node.set_has_popup(HasPopup::Listbox);
                node.set_auto_complete(AutoComplete::List);
                describe_active(tree, active);
            })
    }

    /// Bind the list. Put the returned view, which scrolls the rows, inside it.
    pub fn list(
        model: &Entity<Self>,
        element: Stateful<Div>,
        options: Options<'_>,
        face: impl Fn(Face<'_>) -> Div,
        window: &Window,
        cx: &App,
    ) -> (Stateful<Div>, Stateful<Div>) {
        let this = model.read(cx);
        let events = model.clone();
        let send: rows::Send = Rc::new(move |pointer, window, cx| {
            let input = match pointer {
                Pointer::Point(key) => Input::Point(key),
                Pointer::Press(key, _) => Input::Press(key),
                // The last command stays highlighted for Return.
                Pointer::Leave => return,
            };
            events.update(cx, |this, cx| this.apply(input, window, cx));
        });
        let track = this.motion.follow(&this.area, send.clone(), window);
        let view = List {
            id: options.id,
            rows: &this.shown.view(),
            groups: options.groups,
            lit: this.highlight(),
            chosen: &[],
            motion: &this.motion,
            send: Some(send),
        }
        .fill(div().id("view"), face);
        let element = element
            .child(track)
            .role(Role::ListBox)
            .aria_label(options.name.to_owned())
            .on_mouse_down(MouseButton::Left, rows::hold_focus);
        (element, this.area.view(view, Axis::Vertical))
    }

    /// Show an open palette over the window, `top` of the height below its top
    /// edge. It opens and closes without motion.
    pub fn dialog(
        model: &Entity<Self>,
        surface: impl FnOnce(&Window) -> Surface,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let popup = model.read(cx).popup.clone();
        popup.layer(surface, window, cx)
    }
}
