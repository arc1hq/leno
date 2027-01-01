//! Text editing. Keep an [`Entity<Editor>`] in each view, subscribe to
//! [`Event`] and build the field against the same entity on every render.
//! [`Editor::multiline`] wraps and scrolls its text. [`Editor::new`] stays on one line.
//!
//! An editor also holds people, files or tags as tokens that select, move, delete
//! and copy as one piece. Give [`Input::tokens`] their look, and read and write
//! them with [`Editor::value`], [`Editor::set_value`] and [`Editor::replace`].

mod clipboard;
mod document;
mod grow;
mod keyboard;
mod layout;
mod native;
mod pointer;

use document::{Document, Mode, Replacement};
use gpui::{
    App, Bounds, Context, Div, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    Hsla, KeyDownEvent, MouseButton, Pixels, Role, SharedString, Stateful, Task, WeakEntity,
    Window, div, prelude::*, px,
};
pub use layout::TokenFace;
use layout::{Caret, Drawn, Faces, Layout, Look};
pub use leno::behavior::token_text::{Token, TokenText};
use std::{ops::Range, rc::Rc, time::Duration};

use crate::{held::released, trigger_menu::TriggerMenu};

/// Changes fire only when the committed text changes. Read it from [`Editor::text`].
/// Enter submits a single line. A multiline editor submits on Ctrl+Enter or, on macOS, Cmd+Enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Change,
    Focus(bool),
    Submit,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Access {
    #[default]
    Editable,
    ReadOnly,
    Disabled,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Display {
    masked: bool,
    centered: bool,
    /// Whether tokens have a look, and a paste may bring some.
    tokens: bool,
}

/// What makes a multiline field as tall as it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Height {
    Given,
    Text,
}

/// What the last edit came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    User,
    /// The app, or undo.
    Other,
}

/// What submits a multiline editor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Submit {
    Chord,
    Return,
}

type Filter = Rc<dyn Fn(&str) -> bool>;
type Action = Box<dyn Fn(&mut Window, &mut App)>;
type KeyHandler = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App) -> bool>;

/// Model for one text field in one window. The editor owns selection, composition,
/// undo history, scrolling and keyboard focus.
pub struct Editor {
    document: Document,
    focus: FocusHandle,
    access: Access,
    display: Display,
    filter: Option<Filter>,
    layout: Option<Layout>,
    /// Column kept while moving through shorter lines.
    goal: Option<Pixels>,
    upstream: bool,
    reveal: bool,
    drag: Option<pointer::Drag>,
    caret_visible: bool,
    blink: Option<Task<()>>,
    source: Source,
    submit: Submit,
    /// The list that opens at the caret of this editor.
    menu: Option<WeakEntity<TriggerMenu>>,
}

impl EventEmitter<Event> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Editor {
    /// Create this entity once with `cx.new(|cx| Editor::new(text, window, cx))`.
    pub fn new(text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_mode(&text.as_ref().into(), Mode::SingleLine, window, cx)
    }

    /// An editor whose value keeps line breaks, normalized to `\n`. Text wraps at the
    /// width of the built [`Input`] and scrolls vertically within its height.
    pub fn multiline(text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_mode(&text.as_ref().into(), Mode::Multiline, window, cx)
    }

    fn with_mode(
        text: &TokenText,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |this, _, cx| {
            this.reset_caret(cx);
            cx.emit(Event::Focus(true));
            cx.notify();
        })
        .detach();
        cx.on_blur(&focus, window, |this, window, cx| {
            this.drag = None;
            if this.is_composing() {
                this.edit(window, cx, Document::commit);
            }
            this.blink = None;
            cx.emit(Event::Focus(false));
            cx.notify();
        })
        .detach();
        Self {
            document: Document::new(text, mode),
            focus,
            access: Access::Editable,
            display: Display::default(),
            filter: None,
            layout: None,
            goal: None,
            upstream: false,
            reveal: false,
            drag: None,
            caret_visible: true,
            blink: None,
            source: Source::User,
            submit: Submit::Chord,
            menu: None,
        }
    }

    /// The last committed value. IME preedit is visible in the field only. Each
    /// token is one U+FFFC object character in it.
    pub fn text(&self) -> &str {
        self.document.committed()
    }

    /// The last committed text with its tokens.
    pub fn value(&self) -> TokenText {
        self.document.value()
    }

    /// The selected bytes of the visible text. Empty at the caret.
    pub fn selection(&self) -> Range<usize> {
        self.document.selection()
    }

    /// Where the caret would stand before this byte of the visible text, in
    /// window coordinates. `None` before the first paint and while that line is
    /// scrolled out of view.
    pub fn bounds_at(&self, index: usize) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let index = self.document.snap(index);
        let at = layout.fragments(&(index..index), false).next()?;
        let view = layout.viewport;
        let middle = at.center();
        let seen = middle.y >= view.top() && middle.y <= view.bottom();
        (seen && at.right() >= view.left() && at.left() <= view.right()).then_some(at)
    }

    pub fn is_multiline(&self) -> bool {
        self.document.is_multiline()
    }

    pub fn is_composing(&self) -> bool {
        self.document.marked().is_some()
    }

    /// Take what an input method has written so far into the text.
    pub(crate) fn finish(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.is_composing() {
            self.edit(window, cx, Document::commit);
        }
    }

    /// Undo edits that leave text `accepts` refuses. A composition is only
    /// checked once it ends, and [`Self::set_text`] is never checked.
    pub fn set_filter(&mut self, accepts: impl Fn(&str) -> bool + 'static) {
        self.filter = Some(Rc::new(accepts));
    }

    /// Whether the text draws as bullets. Set it with [`Input::masked`].
    pub fn is_masked(&self) -> bool {
        self.display.masked && !self.document.is_multiline()
    }

    /// Whether the caret is before the first character with nothing selected.
    pub fn is_at_start(&self) -> bool {
        self.document.selection() == (0..0)
    }

    /// Replace the selection of a writable field, as typing does.
    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, text, window, cx);
    }

    /// Replace bytes of the text from application state, as one undo step. The caret
    /// goes after it. A composition is dropped, and a token that the range touches
    /// goes as a whole.
    pub fn replace(
        &mut self,
        range: Range<usize>,
        with: impl Into<TokenText>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let with = with.into();
        self.edit(window, cx, |doc| {
            doc.cancel();
            let end = doc.snap(range.end);
            let range = doc.snap(range.start).min(end)..end;
            doc.splice(Some(range), &with, Replacement::Commit);
        });
        self.source = Source::Other;
    }

    /// Let plain Enter submit a multiline editor. Shift+Enter still breaks the line.
    pub fn set_return_submits(&mut self, submits: bool) {
        self.submit = if submits {
            Submit::Return
        } else {
            Submit::Chord
        };
    }

    pub(crate) fn is_by_user(&self) -> bool {
        self.source == Source::User
    }

    pub(crate) fn attach(&mut self, menu: WeakEntity<TriggerMenu>) {
        self.menu = Some(menu);
    }

    pub(crate) fn menu(&self) -> Option<&WeakEntity<TriggerMenu>> {
        self.menu.as_ref()
    }

    /// Select the whole value, for typing to replace it.
    pub fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(window, cx, |doc| doc.select(0..doc.text().len()));
    }

    /// Select the whole value with the caret before it, so a long text shows its start.
    pub(crate) fn select_from_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(window, cx, |doc| doc.select(doc.text().len()..0));
    }

    /// Replace the value from application state and start a new undo history.
    pub fn set_text(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) {
        self.set_value(text.as_ref(), window, cx);
    }

    /// [`Self::set_text`] for text with tokens.
    pub fn set_value(
        &mut self,
        value: impl Into<TokenText>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.into();
        if !self.focus.is_focused(window)
            && let Some(layout) = &mut self.layout
        {
            layout.scroll_to(px(0.));
        }
        let filter = self.filter.take();
        self.edit(window, cx, |doc| {
            *doc = Document::new(&value, doc.mode());
        });
        self.source = Source::Other;
        self.filter = filter;
    }

    /// Clear a writable field as a single undoable edit and restore focus.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.access != Access::Editable {
            return;
        }
        self.focus.focus(window, cx);
        self.edit(window, cx, |doc| {
            doc.replace(Some(0..doc.text().len()), "", Replacement::Commit);
        });
    }

    fn reset_caret(&mut self, cx: &mut Context<Self>) {
        self.caret_visible = true;
        self.blink = None;
        if self.access != Access::Editable
            || !self.document.selection().is_empty()
            || self.is_composing()
        {
            return;
        }
        self.blink = Some(cx.spawn(async move |editor, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(530))
                    .await;
                if editor
                    .update(cx, |this, cx| {
                        this.caret_visible = !this.caret_visible;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn caret(&self) -> Caret {
        Caret {
            index: self.document.head(),
            upstream: self.upstream,
        }
    }

    fn move_to(&mut self, caret: Caret, extend: bool, window: &Window, cx: &mut Context<Self>) {
        self.edit(window, cx, |doc| doc.move_to(caret.index, extend));
        self.upstream = caret.upstream;
    }

    fn edit(&mut self, window: &Window, cx: &mut Context<Self>, apply: impl FnOnce(&mut Document)) {
        let old = self.document.snapshot();
        let composing = self.is_composing();
        let before = self.filter.is_some().then(|| self.document.clone());
        apply(&mut self.document);
        if let Some(mut before) = before
            && let Some(accepts) = &self.filter
            && !self.is_composing()
            && !self.document.holds(&old)
            && !accepts(self.document.committed())
        {
            before.cancel();
            self.document = before;
        }
        self.source = Source::User;
        self.goal = None;
        self.upstream = false;
        self.reveal = true;
        let changed = !self.document.holds(&old);
        if changed {
            cx.emit(Event::Change);
        }
        if changed || composing || self.is_composing() {
            window.notify_text_input_changed(&self.focus);
        } else {
            window.notify_text_selection_changed(&self.focus);
        }
        if self.focus.is_focused(window) {
            self.reset_caret(cx);
        }
        cx.notify();
    }

    fn configure(
        editor: &Entity<Self>,
        access: Access,
        display: Display,
        window: &mut Window,
        cx: &mut App,
    ) {
        if editor.read(cx).display != display {
            editor.update(cx, |this, _| {
                this.display = display;
                window.notify_text_input_changed(&this.focus);
            });
        }
        if editor.read(cx).access != access {
            editor.update(cx, |this, cx| {
                this.access = access;
                if this.is_composing() {
                    this.edit(window, cx, Document::commit);
                } else if this.focus.is_focused(window) {
                    this.reset_caret(cx);
                }
            });
        }
        if access == Access::Disabled && editor.read(cx).focus.is_focused(window) {
            window.blur(cx);
        }
    }
}

/// The accessible description of a field. GPUI has no required or invalid state, so
/// `required` reads "Required" and a non-empty `error` reads "Invalid: " and the message.
pub fn describe(state: &str, required: bool, error: &str, description: &str) -> SharedString {
    let invalid = if error.is_empty() {
        String::new()
    } else {
        format!("Invalid: {error}")
    };
    let required = if required { "Required" } else { "" };
    let mut text = String::new();
    for part in [state, required, &invalid, description] {
        if !text.is_empty() && !part.is_empty() {
            text.push_str(if text.ends_with(['.', '!', '?']) {
                " "
            } else {
                ". "
            });
        }
        text.push_str(part);
    }
    text.into()
}

/// A text editing surface. Size the returned div and set its text style as needed.
/// The caller also sets the height of a multiline editor. Padding on the div accepts clicks.
#[must_use]
pub struct Input {
    id: SharedString,
    label: SharedString,
    hint: SharedString,
    description: SharedString,
    error: SharedString,
    required: bool,
    placeholder: Option<Hsla>,
    selection: Option<Hsla>,
    disabled: bool,
    read_only: bool,
    display: Display,
    faces: Option<Faces>,
    on_key: Option<KeyHandler>,
    on_submit: Option<Action>,
    height: Height,
}

impl Input {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: SharedString::default(),
            description: SharedString::default(),
            error: SharedString::default(),
            required: false,
            placeholder: None,
            selection: None,
            disabled: false,
            read_only: false,
            display: Display::default(),
            faces: None,
            on_key: None,
            on_submit: None,
            height: Height::Given,
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Supplementary text for assistive technology.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }

    /// Describe the field as invalid. An empty message marks it valid.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = message.into();
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn colors(mut self, placeholder: Hsla, selection: Hsla) -> Self {
        self.placeholder = Some(placeholder);
        self.selection = Some(selection);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Allow focus, selection and copy while preventing edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Draw a bullet for each character of a single-line field. The text can’t be
    /// copied or cut, and assistive technology and input methods get bullets too.
    pub fn masked(mut self, masked: bool) -> Self {
        self.display.masked = masked;
        self
    }

    /// Center a line that is shorter than the field.
    pub fn centered(mut self, centered: bool) -> Self {
        self.display.centered = centered;
        self
    }

    /// Draw each token as a box with its label, and take tokens from a paste.
    /// Without this a token reads as its label in the text.
    pub fn tokens(mut self, face: impl Fn(&Token) -> TokenFace + 'static) -> Self {
        self.faces = Some(Rc::new(face));
        self.display.tokens = true;
        self
    }

    /// See each key before the editor, except while composing. Return `true` to
    /// keep it from the editor and from the elements around the field.
    pub fn on_key(
        mut self,
        handle: impl Fn(&KeyDownEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_key = Some(Box::new(handle));
        self
    }

    /// Act on the key that submits, before the subscribers of [`Event::Submit`].
    pub fn on_submit(mut self, submit: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Box::new(submit));
        self
    }

    /// Make a multiline field as tall as its text. Give the returned div the least and
    /// the most height. Longer text scrolls.
    pub fn grows(mut self, grows: bool) -> Self {
        self.height = if grows { Height::Text } else { Height::Given };
        self
    }

    pub(crate) fn is_fixed(&self) -> bool {
        self.disabled || self.read_only
    }

    pub fn build(
        self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let (access, status) = if self.disabled {
            (Access::Disabled, "Disabled")
        } else if self.read_only {
            (Access::ReadOnly, "Read only")
        } else {
            (Access::Editable, "")
        };
        let description = describe(status, self.required, &self.error, &self.description);
        Editor::configure(editor, access, self.display, window, cx);
        let state = editor.read(cx);
        let multiline = state.document.is_multiline();
        let value = state.document.committed();
        let (single, value) = if state.is_masked() {
            (Role::PasswordInput, Drawn::masked(value).into_text())
        } else if state.document.tokens().next().is_some() {
            (Role::TextInput, state.value().label().into())
        } else {
            (Role::TextInput, value.clone())
        };
        let wheel = editor.clone();
        let look = Look {
            hint: self.hint.clone(),
            placeholder: self.placeholder,
            selection: self.selection,
            faces: self.faces,
        };
        let grows = self.height == Height::Text && multiline;
        let surface = div()
            .debug_selector(|| self.id.to_string())
            .id(self.id)
            .role(if multiline {
                Role::MultilineTextInput
            } else {
                single
            })
            .aria_label(self.label)
            .aria_value(value)
            .aria_placeholder(self.hint)
            .when(!description.is_empty(), |el| {
                el.aria_description(description)
            })
            .when(multiline, |el| {
                el.on_scroll(move |event, _, cx| {
                    wheel.update(cx, |this, cx| this.wheel(event, cx));
                })
            })
            .min_w(px(0.))
            .map(|el| {
                if grows {
                    el.flex()
                        .flex_col()
                        .child(grow::grown(editor.clone(), look))
                } else {
                    el.h(window.line_height())
                        .child(layout::canvas(editor.clone(), look))
                }
            });
        if self.disabled {
            return surface;
        }
        let pointer = editor.clone();
        let keyboard = editor.clone();
        let (on_key, on_submit) = (self.on_key, self.on_submit);
        let menu = state.menu.as_ref().and_then(WeakEntity::upgrade);
        let surface = surface
            .track_focus(&state.focus)
            .tab_stop(true)
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                pointer.update(cx, |this, cx| this.pointer_down(event, window, cx));
            })
            .on_key_down(move |event, window, cx| {
                if let Some(handle) = &on_key
                    && !event.prefer_character_input
                {
                    // Every key belongs to the input method while it composes.
                    if keyboard.read(cx).is_composing() {
                        cx.stop_propagation();
                        return;
                    }
                    if handle(event, window, cx) {
                        window.prevent_default();
                        cx.stop_propagation();
                        return;
                    }
                }
                if TriggerMenu::key(&keyboard, event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                let submits = keyboard.update(cx, |this, cx| this.key_down(event, window, cx));
                if submits && let Some(submit) = &on_submit {
                    submit(window, cx);
                }
            });
        match menu {
            Some(menu) => menu.read(cx).describe(released(surface)),
            None => surface,
        }
    }
}
