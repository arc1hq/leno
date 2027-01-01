//! The box people write a message in. Keep a [`Composer`] in the view and call
//! [`Composer::bind`] on every render. The app keeps the files and the messages. Bind
//! the parts with the [`Shown`] it returns.
//!
//! Give the [`Composer::editor`] to a [`crate::trigger_menu::TriggerMenu`] for mentions,
//! and subscribe to it for changes to the text.

use std::rc::Rc;

use gpui::{App, Div, Entity, FocusHandle, Focusable, SharedString, Stateful, Window, prelude::*};
pub use leno::pattern::composer::{Draft, Press, Refusal, Upload};

use crate::{
    Status, choices,
    file_input::{self, Chosen, FileInput, Fit, Rules},
    input::{Editor, Input, TokenText, describe},
};

/// What a composer shows now.
#[derive(Clone, Debug, Default)]
pub struct Options<'a> {
    /// Which files to take. `None` takes none.
    pub rules: Option<Rules>,
    /// A key and the upload of each file the app holds, in order. Keys are unique.
    pub files: &'a [(SharedString, Upload)],
    /// The app answers the last message, and the button stops it.
    pub answering: bool,
    pub disabled: bool,
    /// Enter adds a line, and Cmd+Enter or Ctrl+Enter sends. Without it Enter sends, and
    /// Shift+Enter adds a line.
    pub enter_adds_line: bool,
}

struct State {
    editor: Entity<Editor>,
    files: FileInput,
    action: FocusHandle,
}

/// A clonable handle to the text, the focus and the drag of one composer.
#[derive(Clone)]
pub struct Composer(Rc<State>);

type Send = Rc<dyn Fn(TokenText, &mut Window, &mut App) -> bool>;

impl Composer {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self(Rc::new(State {
            editor: cx.new(|cx| Editor::multiline("", window, cx)),
            files: FileInput::new(cx),
            action: cx.focus_handle(),
        }))
    }

    /// The text. Build an [`Input`] against it, bound with [`Shown::input`].
    pub fn editor(&self) -> &Entity<Editor> {
        &self.0.editor
    }

    /// Whether the files being dragged over the composer fit. `None` without a drag.
    pub fn dragged(&self) -> Option<Fit> {
        self.0.files.dragged()
    }

    /// Take what the app shows now. `on_send` returns whether the app accepts the
    /// message: the text clears only then. `on_choose` gets files from a dialog, a drop
    /// or a paste.
    pub fn bind(
        &self,
        options: Options<'_>,
        on_send: impl Fn(TokenText, &mut Window, &mut App) -> bool + 'static,
        on_choose: impl Fn(&Chosen, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Shown {
        let Options {
            rules,
            files,
            answering,
            disabled,
            enter_adds_line,
        } = options;
        let text = self.0.editor.focus_handle(cx);
        self.0.editor.update(cx, |editor, _| {
            editor.set_return_submits(!enter_adds_line);
        });
        let keys: Vec<_> = files.iter().map(|(key, _)| key.clone()).collect();
        let options = file_input::Options {
            disabled: disabled || rules.is_none(),
            rules: rules.unwrap_or_default(),
            files: &keys,
            home: Some(text.clone()),
        };
        let home = text.clone();
        let choose = move |chosen: &Chosen, window: &mut Window, cx: &mut App| {
            home.focus(window, cx);
            on_choose(chosen, window, cx);
        };
        let shown = Shown {
            composer: self.clone(),
            files: self.0.files.bind(options, choose, window, cx),
            uploads: files.iter().map(|(_, upload)| *upload).collect(),
            answering,
            disabled,
            send: Rc::new(on_send),
        };
        // The answer can end while focus is on the button that stopped it.
        if !disabled && !shown.acts(cx) && self.0.action.is_focused(window) {
            text.focus(window, cx);
        }
        shown
    }
}

/// The bindings for one render.
#[derive(Clone)]
#[must_use]
pub struct Shown {
    composer: Composer,
    files: file_input::Shown,
    uploads: Rc<[Upload]>,
    answering: bool,
    disabled: bool,
    send: Send,
}

impl Shown {
    /// Bind the element around everything else. Give it an ID and the name of the
    /// composer. It takes dropped files, and copied ones while focus is inside.
    pub fn field(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.files.field(self.files.drops(element))
    }

    /// Bind an element around the [`Input`]. It takes copied files before the text does.
    pub fn text(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.files.text(element)
    }

    /// Bind the input that is built against [`Composer::editor`].
    pub fn input(&self, input: Input) -> Input {
        let shown = self.clone();
        input
            .disabled(self.disabled)
            .on_submit(move |window, cx| shown.submit(window, cx))
    }

    /// Bind the files and the button that opens the dialog with these.
    pub fn files(&self) -> &file_input::Shown {
        &self.files
    }

    /// Bind the button that sends, and that stops while the app answers. Give it an ID
    /// and an accessible name for what it does now.
    pub fn action(
        &self,
        element: Stateful<Div>,
        on_stop: impl Fn(&mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Stateful<Div> {
        let (shown, status) = (self.clone(), self.status(cx));
        let action = &self.composer.0.action;
        let button = choices::button(element, status, move |click, window, cx| {
            let editor = &shown.composer.0.editor;
            editor.update(cx, |editor, cx| editor.finish(window, cx));
            let press = shown
                .draft(editor.read(cx).text())
                .press(click.click_count());
            editor.focus_handle(cx).focus(window, cx);
            match press {
                Some(Press::Send) => shown.submit(window, cx),
                Some(Press::Stop) => on_stop(window, cx),
                None => {}
            }
        })
        .track_focus(&action.clone().tab_stop(status == Status::Enabled));
        let refusal = self.draft(self.composer.0.editor.read(cx).text()).check();
        match refusal.err().and_then(Refusal::explain) {
            Some(words) if status == Status::Disabled => {
                button.aria_description(describe("Disabled", false, "", words))
            }
            Some(_) | None => button,
        }
    }

    /// How to draw the button: disabled while it does nothing.
    pub fn status(&self, cx: &App) -> Status {
        if self.acts(cx) {
            Status::Enabled
        } else {
            Status::Disabled
        }
    }

    fn acts(&self, cx: &App) -> bool {
        let text = self.composer.0.editor.read(cx).text();
        self.draft(text).press(0).is_some()
    }

    fn draft<'a>(&'a self, text: &'a str) -> Draft<'a> {
        Draft {
            text,
            files: &self.uploads,
            answering: self.answering,
            disabled: self.disabled,
        }
    }

    /// Send the message, or say why not.
    fn submit(&self, window: &mut Window, cx: &mut App) {
        let editor = &self.composer.0.editor;
        let message = editor.read(cx).value();
        if let Err(refusal) = self.draft(message.text()).check() {
            if let Some(words) = refusal.explain() {
                self.composer.0.files.say(words);
                window.refresh();
            }
        } else if (self.send)(message, window, cx) {
            editor.update(cx, |editor, cx| editor.set_text("", window, cx));
        }
    }
}
