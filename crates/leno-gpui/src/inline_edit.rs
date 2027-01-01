//! Text that becomes a field in place, such as a title, a table cell or a tree
//! row. Keep one [`Entity<InlineEdit>`] for a whole list and name each text by
//! an item. Bind the text with [`InlineEdit::display`] and, while
//! [`InlineEdit::is_editing`], put [`InlineEdit::field`] in its place.
//! Subscribe to [`Save`] and keep the value yourself.

use std::rc::Rc;

use gpui::{
    AccessibleAction, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    KeyDownEvent, SharedString, Stateful, Window, prelude::*,
};
use leno::{
    Ms,
    behavior::inline_edit::{Effect, Focus, InlineEdit as Model, Input as Act, Key, Outcome},
};

pub use leno::behavior::inline_edit::Start;

use crate::{
    held::is_held,
    input::{self, Editor, Input},
};

/// An accepted text that differs from the value the edit started with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save<K> {
    pub item: K,
    pub text: SharedString,
}

type Check<K> = Rc<dyn Fn(&K, &str, &App) -> Result<(), SharedString>>;

/// Model for one edit at a time. It holds the draft and the field's editor.
pub struct InlineEdit<K: 'static> {
    editor: Entity<Editor>,
    model: Model,
    item: Option<K>,
    check: Check<K>,
    error: Option<SharedString>,
    /// Where focus goes when the field closes.
    origin: Option<FocusHandle>,
}

impl<K: 'static> EventEmitter<Save<K>> for InlineEdit<K> {}

impl<K: 'static> Focusable for InlineEdit<K> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl<K: Clone + PartialEq + 'static> InlineEdit<K> {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe_in(&editor, window, |this, editor, event, window, cx| {
            match event {
                input::Event::Change => this.changed(cx),
                // An inactive window and a row that scrolled away keep the draft.
                input::Event::Focus(false) if !editor.focus_handle(cx).is_focused(window) => {
                    this.act(Act::Blur, window, cx);
                }
                input::Event::Focus(_) | input::Event::Submit => {}
            }
        })
        .detach();
        Self {
            editor,
            model: Model::new(),
            item: None,
            check: Rc::new(|_, _, _| Ok(())),
            error: None,
            origin: None,
        }
    }

    /// Refuse a changed text with a message. The field then stays open.
    pub fn set_check(
        &mut self,
        check: impl Fn(&K, &str, &App) -> Result<(), SharedString> + 'static,
    ) {
        self.check = Rc::new(check);
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// The item whose field is open.
    pub fn item(&self) -> Option<&K> {
        self.item.as_ref()
    }

    pub fn is_editing(&self, item: &K) -> bool {
        self.item.as_ref() == Some(item)
    }

    /// Why the draft was refused, until it changes.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Open the field of an item that shows `value`. An edit elsewhere is saved
    /// first, and when that is refused it stays open and this returns false.
    pub fn start(
        &mut self,
        item: K,
        value: &str,
        start: Start,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open(item, value, start, None, window, cx)
    }

    /// Open the field again with a text that could not be saved. It takes focus
    /// only if the user has not moved on.
    pub fn reopen(
        &mut self,
        item: K,
        value: &str,
        draft: &str,
        error: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let focused = window.focused(cx);
        let stay = focused.is_some() && focused != self.origin;
        let origin = self.origin.clone().filter(|_| !stay);
        if self.item.is_some() || !self.open(item, value, Start::SelectAll, origin, window, cx) {
            return false;
        }
        self.editor
            .update(cx, |editor, cx| editor.set_text(draft, window, cx));
        self.model.on(Ms(0), Act::Type(draft.to_owned()));
        self.error = Some(error.into());
        if stay && let Some(focused) = focused {
            focused.focus(window, cx);
        }
        true
    }

    fn open(
        &mut self,
        item: K,
        value: &str,
        start: Start,
        holder: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_editing(&item) || !self.commit(window, cx) {
            self.editor.focus_handle(cx).focus(window, cx);
            return self.is_editing(&item);
        }
        if self.model.start(value, start, false).is_none() {
            return false;
        }
        let field = self.editor.focus_handle(cx);
        let origin = holder.or_else(|| window.focused(cx).filter(|focused| *focused != field));
        // An edit that follows another keeps the first one's origin.
        self.origin = origin.or_else(|| self.origin.take());
        self.item = Some(item);
        self.editor.update(cx, |editor, cx| {
            editor.set_text(value, window, cx);
            editor.select_from_end(window, cx);
            if let Start::Type(c) = start {
                editor.insert(c.encode_utf8(&mut [0; 4]), window, cx);
            }
        });
        field.focus(window, cx);
        cx.notify();
        true
    }

    /// Save a changed draft and close. This returns false when it is refused.
    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.act(Act::Commit, window, cx);
        self.item.is_none()
    }

    /// Close without saving, such as when the item is removed.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.act(Act::Escape, window, cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).text();
        if self.model.draft().is_some_and(|draft| draft != text) {
            self.model.on(Ms(0), Act::Type(text.to_owned()));
            self.error = None;
            cx.notify();
        }
    }

    /// Returns whether the edit ended.
    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The editor reports a change after the key that follows it.
        self.changed(cx);
        let Some(item) = self.item.clone() else {
            return false;
        };
        let (check, mut error) = (self.check.clone(), None);
        let Outcome {
            effects,
            focus,
            finished,
        } = self.model.on_if(Ms(0), act, |text, _| {
            error = check(&item, text, cx).err();
            error.is_none()
        });
        self.error = error;
        if finished {
            self.item = None;
        }
        let field = self.editor.focus_handle(cx);
        match focus {
            Some(Focus::RestoreIfLost) if field.is_focused(window) => match &self.origin {
                Some(origin) => origin.focus(window, cx),
                None => window.blur(cx),
            },
            Some(Focus::Input) => field.focus(window, cx),
            Some(Focus::RestoreIfLost | Focus::SelectAll | Focus::CaretAtEnd) | None => {}
        }
        for effect in effects {
            match effect {
                Effect::Save(text) => cx.emit(Save {
                    item: item.clone(),
                    text: text.into(),
                }),
                Effect::Wake(_) => {}
            }
        }
        cx.notify();
        finished
    }

    /// Start from a key pressed on an item: Enter, F2 or a character, which
    /// replaces the text. Use this where a row or a grid hears the keys, and
    /// [`Self::display`] otherwise. Returns whether the key was used.
    pub fn key(
        &mut self,
        event: &KeyDownEvent,
        item: K,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.key_from(event, item, value, None, window, cx)
    }

    fn key_from(
        &mut self,
        event: &KeyDownEvent,
        item: K,
        value: &str,
        holder: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // The Enter that closed the field must not open it again.
        let Some(start) = starts(event).filter(|_| !is_held(event, cx)) else {
            return false;
        };
        self.open(item, value, start, holder, window, cx);
        true
    }

    /// Bind the text of an item, which shows `value`. Enter, F2, typing, a
    /// double click and a screen reader's click open its field, and focus comes
    /// back to `focus` afterwards. Give the element a role, a name and a value.
    pub fn display(
        model: &Entity<Self>,
        element: Stateful<Div>,
        item: K,
        value: impl Into<SharedString>,
        focus: &FocusHandle,
    ) -> Stateful<Div> {
        let value = value.into();
        let open = {
            let (model, item, value) = (model.clone(), item.clone(), value.clone());
            let focus = focus.clone();
            move |window: &mut Window, cx: &mut App| {
                model.update(cx, |this, cx| {
                    let (item, holder) = (item.clone(), Some(focus.clone()));
                    this.open(item, &value, Start::SelectAll, holder, window, cx);
                });
            }
        };
        let (model, focus) = (model.clone(), focus.clone());
        element
            .track_focus(&focus)
            .on_click({
                let open = open.clone();
                move |event: &ClickEvent, window, cx| {
                    if !event.is_keyboard() && event.click_count() == 2 {
                        open(window, cx);
                    }
                }
            })
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                open(window, cx);
            })
            .on_key_down(move |event, window, cx| {
                // Keys of a button or a field inside belong to it.
                if !focus.is_focused(window) {
                    return;
                }
                let used = model.update(cx, |this, cx| {
                    let (item, holder) = (item.clone(), Some(focus.clone()));
                    this.key_from(event, item, &value, holder, window, cx)
                });
                if used {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
    }

    /// Bind the open field. `input` carries its name and state. Give it the
    /// padding and text style of the display, so the text stays where it was.
    /// A disabled or read-only field closes without saving.
    pub fn field(
        model: &Entity<Self>,
        input: Input,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let fixed = input.is_fixed();
        if fixed {
            model.update(cx, |this, cx| this.cancel(window, cx));
        }
        let this = model.read(cx);
        let (editor, error) = (this.editor.clone(), this.error.clone());
        let keys = model.clone();
        let input = match error {
            Some(error) => input.error(error),
            None => input,
        };
        input
            .on_key(move |event, window, cx| {
                keys.update(cx, |this, cx| this.field_key(event, window, cx))
            })
            .build(&editor, window, cx)
    }

    fn field_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let stroke = &event.keystroke;
        let shift = stroke.modifiers.shift;
        if stroke.modifiers.modified() && stroke.modifiers != gpui::Modifiers::shift() {
            return false;
        }
        match stroke.key.as_str() {
            // The press that opened the field is not one to close it.
            "enter" => {
                if !is_held(event, cx) {
                    self.act(Act::Return, window, cx);
                }
            }
            "escape" => {
                self.act(Act::Escape, window, cx);
            }
            "tab" => {
                let field = self.editor.focus_handle(cx);
                let origin = self.origin.clone();
                if self.act(Act::Tab, window, cx) {
                    // Move on from the field, which is still on screen.
                    field.focus(window, cx);
                    if shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    if field.is_focused(window)
                        && let Some(origin) = origin
                    {
                        origin.focus(window, cx);
                    }
                }
            }
            _ => return false,
        }
        true
    }
}

fn starts(event: &KeyDownEvent) -> Option<Start> {
    let stroke = &event.keystroke;
    let mods = stroke.modifiers;
    let text = stroke.key_char.as_deref();
    // AltGr arrives as Control and Alt, along with the character it types.
    let modified = mods.platform || (mods.control && !mods.alt) || (mods.alt && text.is_none());
    let key = match stroke.key.as_str() {
        "enter" => "Enter",
        "f2" => "F2",
        key => text.unwrap_or(key),
    };
    let key = Key {
        key,
        shift: mods.shift,
        ..Key::default()
    };
    key.start(modified)
}
