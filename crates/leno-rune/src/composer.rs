//! The box people write a message in. Keep a [`Composer`] in app state and call
//! [`Composer::bind`] in the view. The app keeps the files and the messages. Bind the
//! parts with the [`Shown`] it returns.
//!
//! The text is a [`TextEdit`] from [`crate::token_input::editor`], so
//! [`crate::trigger_menu`] can write mentions into it.

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use rune::{El, LiveRegion, TextEdit, Tx};

pub use leno::pattern::composer::{Draft, Press, Refusal, Upload};

use crate::button::{self, Status};
use crate::errand;
use crate::file_input::{self, Chosen, FileInput, Fit, Rules};
use crate::input::{self, Event};
use crate::token_input::{self, TokenText};

/// What a composer shows now.
#[derive(Clone, Debug, Default)]
pub struct Options<'a> {
    /// Which files to take. `None` takes none.
    pub rules: Option<Rules>,
    /// A key and the upload of each file the app holds, in order. Keys are unique.
    pub files: &'a [(String, Upload)],
    /// The app answers the last message, and the button stops it.
    pub answering: bool,
    pub disabled: bool,
    /// Return adds a line, and Cmd+Return or Ctrl+Return sends. Without it Return sends,
    /// and Shift+Return adds a line.
    pub enter_adds_line: bool,
}

/// The text of a message, and the focus and the drag of its composer.
#[derive(Debug)]
pub struct Composer {
    edit: TextEdit,
    key: String,
    files: FileInput,
    action: Rc<Action>,
}

/// The button that sends and stops.
#[derive(Debug, Default)]
struct Action {
    held: Cell<bool>,
    /// Focus has to leave it.
    leaves: Cell<bool>,
    left: Cell<usize>,
}

type Get<S> = Rc<dyn Fn(&mut S) -> &mut Composer>;
type Send<S> = Rc<dyn Fn(&mut S, TokenText, &mut Tx) -> bool>;

impl Composer {
    /// `key` is the key of the text. It must be unique in the window.
    pub fn new(key: impl Into<String>) -> Self {
        let key = key.into();
        Self {
            edit: token_input::editor(""),
            files: FileInput::new(format!("{key}-files")),
            action: Rc::default(),
            key,
        }
    }

    /// The text. Build a `text_input` over it, bound with [`Shown::text`].
    pub fn edit(&self) -> &TextEdit {
        &self.edit
    }

    pub fn edit_mut(&mut self) -> &mut TextEdit {
        &mut self.edit
    }

    /// The key of the text, to move focus to it.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The button that opens the dialog and the files have keys from this.
    pub fn files(&self) -> &FileInput {
        &self.files
    }

    /// The key of the button that sends.
    pub fn action_key(&self) -> String {
        format!("{}-send", self.key)
    }

    /// Whether the files being dragged over the composer fit. `None` without a drag.
    pub fn dragged(&self) -> Option<Fit> {
        self.files.dragged()
    }

    /// Take what the app shows now. `get` returns this composer. `on_send` returns
    /// whether the app accepts the message: the text clears only then. `on_choose` gets
    /// files from a dialog, a drop or a paste.
    pub fn bind<S: 'static>(
        &self,
        options: Options<'_>,
        get: impl Fn(&mut S) -> &mut Self + 'static,
        on_send: impl Fn(&mut S, TokenText, &mut Tx) -> bool + 'static,
        on_choose: impl Fn(&mut S, Chosen, &mut Tx) + 'static,
    ) -> Shown<S> {
        let Options {
            rules,
            files,
            answering,
            disabled,
            enter_adds_line,
        } = options;
        let keys: Vec<_> = files.iter().map(|(key, _)| key.clone()).collect();
        let options = file_input::Options {
            disabled: disabled || rules.is_none(),
            rules: rules.unwrap_or_default(),
            files: &keys,
            home: Some(&self.key),
        };
        let home = self.key.clone();
        let files_shown = self.files.bind(options, move |s: &mut S, chosen, tx| {
            tx.focus(home.clone(), tx.focus_visible());
            on_choose(s, chosen, tx);
        });
        let now = Now {
            uploads: files.iter().map(|(_, upload)| *upload).collect(),
            answering,
            disabled,
        };
        let text = &self.edit.text;
        let shown = Shown {
            key: self.key.clone(),
            action_key: self.action_key(),
            files: files_shown,
            refusal: now.draft(text).check().err(),
            acts: now.draft(text).press(0).is_some(),
            now,
            enter_adds_line,
            action: self.action.clone(),
            get: Rc::new(get),
            send: Rc::new(on_send),
        };
        // The answer can end while focus is on the button that stopped it.
        if !disabled && !shown.acts && self.action.held.take() {
            self.action.leaves.set(true);
            self.action.left.set(self.action.left.get() + 1);
        }
        shown
    }
}

#[derive(Clone)]
struct Now {
    uploads: Rc<[Upload]>,
    answering: bool,
    disabled: bool,
}

impl Now {
    fn draft<'a>(&'a self, text: &'a str) -> Draft<'a> {
        Draft {
            text,
            files: &self.uploads,
            answering: self.answering,
            disabled: self.disabled,
        }
    }
}

/// The bindings for one view.
#[must_use]
pub struct Shown<S> {
    key: String,
    action_key: String,
    files: file_input::Shown<S>,
    now: Now,
    refusal: Option<Refusal>,
    acts: bool,
    enter_adds_line: bool,
    action: Rc<Action>,
    get: Get<S>,
    send: Send<S>,
}

impl<S> Clone for Shown<S> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            action_key: self.action_key.clone(),
            files: self.files.clone(),
            now: self.now.clone(),
            refusal: self.refusal,
            acts: self.acts,
            enter_adds_line: self.enter_adds_line,
            action: self.action.clone(),
            get: self.get.clone(),
            send: self.send.clone(),
        }
    }
}

impl<S: 'static> Shown<S> {
    /// Bind the element around everything else. Give it the name of the composer. It
    /// takes dropped files, and copied ones while focus is inside.
    pub fn field(&self, element: El) -> El {
        let (home, action, serial) = (
            self.key.clone(),
            self.action.clone(),
            self.action.left.get(),
        );
        let leave = errand::run(&self.action_key, serial, move |tx| {
            if action.leaves.take() {
                tx.focus(home.clone(), tx.focus_visible());
            }
        });
        self.files.field(self.files.drops(element)).child(leave)
    }

    /// Bind the `text_input` over [`Composer::edit`]. Give it an accessible name.
    pub fn text(&self, element: El) -> El {
        let (get, shown) = (self.get.clone(), self.clone());
        let element = element.key(self.key.clone()).disabled(self.now.disabled);
        let element = input::textarea(
            element,
            move |s: &mut S| &mut get(s).edit,
            move |s, event, tx| {
                // A held key sends once.
                if event == Event::Submit && !tx.key_repeat() {
                    shown.submit(s, tx);
                }
            },
        );
        self.files
            .text(element.return_inserts_newline(self.enter_adds_line))
    }

    /// Bind the files and the button that opens the dialog with these.
    pub fn files(&self) -> &file_input::Shown<S> {
        &self.files
    }

    /// Bind the button that sends, and that stops while the app answers. Give it an
    /// accessible name for what it does now.
    pub fn action(&self, element: El, on_stop: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let (shown, action) = (self.clone(), self.action.clone());
        let element = match self.refusal.and_then(Refusal::explain) {
            Some(words) if !self.acts => element.description(words),
            Some(_) | None => element,
        };
        let element = element.key(self.action_key.clone()).on_focus_within_change(
            move |_: &mut S, inside, tx| {
                action.held.set(inside);
                tx.live_only();
            },
        );
        // A press leaves focus in the text, also while the button does nothing.
        let element = element.preserve_focus_on_press(true);
        button::bind(element, self.status(), move |s: &mut S, tx| {
            let composer = (shown.get)(s);
            composer.edit.finish_composition();
            let clicks = usize::try_from(tx.press_clicks()).unwrap_or(usize::MAX);
            let press = shown.now.draft(&composer.edit.text).press(clicks);
            tx.focus(shown.key.clone(), tx.focus_visible());
            match press {
                Some(Press::Send) => shown.submit(s, tx),
                Some(Press::Stop) => on_stop(s, tx),
                None => {}
            }
        })
    }

    /// How to draw the button: disabled while it does nothing.
    pub fn status(&self) -> Status {
        if self.acts {
            Status::Enabled
        } else {
            Status::Disabled
        }
    }

    /// Send the message, or say why not.
    fn submit(&self, s: &mut S, tx: &mut Tx) {
        let composer = (self.get)(s);
        if let Err(refusal) = self.now.draft(&composer.edit.text).check() {
            if let Some(words) = refusal.explain() {
                tx.announce(words, LiveRegion::Polite);
            }
            return;
        }
        let message = token_input::value(&composer.edit);
        if (self.send)(s, message, tx) {
            let edit = &mut (self.get)(s).edit;
            edit.clear();
            edit.clear_history();
        }
    }
}
