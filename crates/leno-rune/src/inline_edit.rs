//! Text that becomes a field in place, such as a title, a table cell or a tree
//! row. Keep one [`InlineEdit`] in application state for a whole list, and name
//! each text by an item. Bind the text with [`display`] and, while
//! [`InlineEdit::is_editing`], put a [`field`] in its place. Pass every
//! [`Event`] to [`InlineEdit::on`], which returns the text to keep.

#[cfg(test)]
mod tests;

use leno::Ms;
use leno::behavior::inline_edit::{Effect, Focus, InlineEdit as Model, Input, Key as Stroke};
use rune::{El, Key, KeyEvent, TextEdit, Tx};

pub use leno::behavior::inline_edit::Start;

use crate::input;
use crate::listbox::modifiers;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<K> {
    /// Open the field of an item that shows `value`. `key` is the element that
    /// gets focus back, such as the text or its row.
    Start {
        item: K,
        value: String,
        start: Start,
        key: String,
    },
    Change,
    Return,
    Tab,
    Blur,
    /// Save a changed draft and close.
    Commit,
    /// Close without saving, such as when the item is removed.
    Cancel,
}

/// An accepted text that differs from the value the edit started with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save<K> {
    pub item: K,
    pub text: String,
}

/// One edit at a time. It holds the draft and the field's editor.
#[derive(Clone, Debug)]
pub struct InlineEdit<K> {
    key: String,
    edit: TextEdit,
    model: Model,
    item: Option<K>,
    error: Option<String>,
    /// The element that gets focus when the field closes.
    origin: String,
}

impl<K: Clone + PartialEq> InlineEdit<K> {
    /// `key` is the field's key.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            edit: TextEdit::new(""),
            model: Model::new(),
            item: None,
            error: None,
            origin: String::new(),
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    /// The item whose field is open.
    pub fn item(&self) -> Option<&K> {
        self.item.as_ref()
    }

    pub fn is_editing(&self, item: &K) -> bool {
        self.item.as_ref() == Some(item)
    }

    /// Why the draft was refused, until it changes.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// `check` refuses a changed text with a message, and the field stays open.
    /// Starting another item saves the open one first, or keeps it if refused.
    pub fn on(
        &mut self,
        event: Event<K>,
        check: impl Fn(&K, &str) -> Result<(), String>,
        tx: &mut Tx,
    ) -> Option<Save<K>> {
        let act = match event {
            Event::Start {
                item,
                value,
                start,
                key,
            } => {
                let save = if self.is_editing(&item) {
                    None
                } else {
                    self.act(Input::Commit, check, tx)
                };
                if self.item.is_none() {
                    self.open(item, &value, start, key);
                }
                tx.focus(self.key.as_str(), false);
                return save;
            }
            Event::Change => {
                self.changed();
                return None;
            }
            Event::Return => Input::Return,
            Event::Tab => Input::Tab,
            Event::Blur => Input::Blur,
            Event::Commit => Input::Commit,
            Event::Cancel => Input::Escape,
        };
        self.act(act, check, tx)
    }

    /// Open the field again with a text that could not be saved. It takes focus
    /// only if the user has not moved on. This returns false while another
    /// field is open.
    pub fn reopen(
        &mut self,
        item: K,
        value: &str,
        draft: &str,
        error: impl Into<String>,
        key: impl Into<String>,
        tx: &mut Tx,
    ) -> bool {
        if self.item.is_some() {
            return false;
        }
        let key = key.into();
        let stay = tx.focused().is_some_and(|focused| focused != key);
        self.open(item, value, Start::SelectAll, key);
        self.edit.replace_text(draft);
        self.edit.set_selection(draft.len(), 0);
        self.model.on(Ms(0), Input::Type(draft.to_owned()));
        self.error = Some(error.into());
        if !stay {
            tx.focus(self.key.as_str(), false);
        }
        true
    }

    fn open(&mut self, item: K, value: &str, start: Start, key: String) {
        self.model.start(value, start, false);
        self.item = Some(item);
        self.origin = key;
        self.error = None;
        self.edit.replace_text(value);
        // The caret stays before the text, so a long one shows its start.
        self.edit.set_selection(value.len(), 0);
        if let Start::Type(c) = start {
            self.edit.insert(c.encode_utf8(&mut [0; 4]));
        }
    }

    fn changed(&mut self) {
        if self.edit.is_composing() {
            return;
        }
        let text = &self.edit.text;
        if self.model.draft().is_some_and(|draft| draft != text) {
            self.model.on(Ms(0), Input::Type(text.clone()));
            self.error = None;
        }
    }

    fn act(
        &mut self,
        act: Input,
        check: impl Fn(&K, &str) -> Result<(), String>,
        tx: &mut Tx,
    ) -> Option<Save<K>> {
        let item = self.item.clone()?;
        self.changed();
        let mut error = None;
        let tab = act == Input::Tab;
        let outcome = self.model.on_if(Ms(0), act, |text, _| {
            error = check(&item, text).err();
            error.is_none()
        });
        self.error = error;
        let focused = self.edit.focused;
        if outcome.finished {
            self.item = None;
            // Rune focuses a field that comes back with this still set.
            self.edit.focused = false;
        }
        match outcome.focus {
            // Tab goes on from the field by itself.
            Some(Focus::RestoreIfLost) if !tab && focused => {
                tx.focus(self.origin.as_str(), tx.by_keys());
            }
            Some(Focus::Input) => tx.focus(self.key.as_str(), false),
            Some(Focus::RestoreIfLost | Focus::SelectAll | Focus::CaretAtEnd) | None => {}
        }
        outcome.effects.into_iter().find_map(|effect| match effect {
            Effect::Save(text) => Some(Save {
                item: item.clone(),
                text,
            }),
            Effect::Wake(_) => None,
        })
    }
}

/// How a key pressed on an item opens its field: Enter and F2 select the text,
/// and a character replaces it. Use this where a row or a grid hears the keys,
/// and [`display`] otherwise.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "other keys belong to the item"
)]
pub fn starts(event: &KeyEvent) -> Option<Start> {
    let held = modifiers(event.mods);
    let (key, modified) = match &event.key {
        Key::Enter => ("Enter", held.command || held.alt),
        Key::Function(2) => ("F2", held.command || held.alt),
        // Text that arrives with modifiers, such as from AltGr, is still typed.
        Key::Text(text) => (text.as_str(), false),
        _ => return None,
    };
    let key = Stroke {
        key,
        shift: held.shift,
        ..Stroke::default()
    };
    key.start(modified)
}

/// Bind the text of an item, which shows `value`. Enter, F2, typing, a double
/// click and a screen reader's click open its field, and focus comes back to
/// `key` afterwards. Give the element a role, a name and a value.
pub fn display<S: 'static, K: Clone + 'static>(
    element: El,
    key: &str,
    item: K,
    value: &str,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    let start = {
        let (key, value) = (key.to_owned(), value.to_owned());
        move |start| Event::Start {
            item: item.clone(),
            value: value.clone(),
            start,
            key: key.clone(),
        }
    };
    let (click, press) = (start.clone(), send.clone());
    let (act, action) = (start.clone(), send.clone());
    element
        .key(key)
        .focusable(true)
        .on_double_press(move |s: &mut S, tx: &mut Tx| press(s, click(Start::SelectAll), tx))
        .on_press(move |s: &mut S, tx: &mut Tx| {
            // Neither the pointer nor a key: a screen reader.
            if tx.press_point().is_none() && !tx.by_keys() {
                action(s, act(Start::SelectAll), tx);
            }
        })
        .chain_on_key(move |s: &mut S, event, tx| {
            let Some(how) = starts(event) else {
                return false;
            };
            // The Enter that closed the field must not open it again.
            if !tx.key_repeat() {
                send(s, start(how), tx);
            }
            true
        })
}

/// Bind the open field, a `text_input` over [`InlineEdit::edit`]. `get` must
/// return the model. Give it the padding and text style of the display, so the
/// text stays where it was.
pub fn field<S: 'static, K: Clone + PartialEq + 'static>(
    element: El,
    model: &InlineEdit<K>,
    get: impl Fn(&mut S) -> &mut InlineEdit<K> + Clone + 'static,
    send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
) -> El {
    let (edit, keys, here) = (get.clone(), get.clone(), get);
    let key = model.key().to_owned();
    let events = send.clone();
    let element = element
        .key(model.key())
        .invalid(model.error().is_some())
        .chain_on_input_key(move |s: &mut S, event, tx| {
            if keys(s).edit.is_composing() {
                return false;
            }
            let held = modifiers(event.mods);
            if held.command || held.alt {
                return false;
            }
            if event.key == Key::Tab {
                send(s, Event::Tab, tx);
                // Once it is accepted, Rune moves on from here.
                return keys(s).item.is_some();
            }
            let act = if event.key == Key::Enter {
                Event::Return
            } else if event.key == Key::Escape {
                Event::Cancel
            } else {
                return false;
            };
            // The press that opened the field is not one to close it.
            if !tx.key_repeat() {
                send(s, act, tx);
            }
            true
        });
    input::control(
        element,
        move |s: &mut S| &mut edit(s).edit,
        move |s: &mut S, event, tx| match event {
            input::Event::Change => events(s, Event::Change, tx),
            input::Event::Focus(false) => {
                let (get, send) = (here.clone(), events.clone());
                let item = get(s).item.clone();
                // A row that scrolled away or was removed is no longer on
                // screen. Its draft waits.
                tx.read_layout(&key, move |s: &mut S, rect, tx| {
                    let model = get(s);
                    if rect.is_some() && model.item == item && !model.edit.focused {
                        send(s, Event::Blur, tx);
                    }
                });
            }
            input::Event::Focus(true) | input::Event::Submit => {}
        },
    )
}
