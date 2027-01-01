//! Text editing. Keep an [`Entity<Editor>`] in each view, subscribe to
//! [`Event`] and build the field against the same entity on every render.
//! [`Editor::multiline`] wraps and scrolls its text. [`Editor::new`] stays on one line.

mod document;
mod keyboard;
mod layout;
mod native;
mod pointer;

use document::{Document, Mode, Replacement};
use gpui::{
    App, Context, Div, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, Hsla,
    KeyDownEvent, MouseButton, Pixels, Role, SharedString, Stateful, Task, Window, div, prelude::*,
    px,
};
use layout::{Caret, Layout, Look, Mask};
use std::{rc::Rc, time::Duration};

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
}

type Filter = Rc<dyn Fn(&str) -> bool>;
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
        Self::with_mode(text.as_ref(), Mode::SingleLine, window, cx)
    }

    /// An editor whose value keeps line breaks, normalized to `\n`. Text wraps at the
    /// width of the built [`Input`] and scrolls vertically within its height.
    pub fn multiline(text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_mode(text.as_ref(), Mode::Multiline, window, cx)
    }

    fn with_mode(text: &str, mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
        }
    }

    /// The last committed value. IME preedit is visible in the field only.
    pub fn text(&self) -> &str {
        self.document.committed()
    }

    pub fn is_composing(&self) -> bool {
        self.document.marked().is_some()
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
        if !self.focus.is_focused(window)
            && let Some(layout) = &mut self.layout
        {
            layout.scroll_to(px(0.));
        }
        let filter = self.filter.take();
        self.edit(window, cx, |doc| {
            *doc = Document::new(text.as_ref(), doc.mode());
        });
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
        let old = self.document.committed().clone();
        let composing = self.is_composing();
        let before = self.filter.is_some().then(|| self.document.clone());
        apply(&mut self.document);
        if let Some(mut before) = before
            && let Some(accepts) = &self.filter
            && !self.is_composing()
            && self.document.committed() != &old
            && !accepts(self.document.committed())
        {
            before.cancel();
            self.document = before;
        }
        self.goal = None;
        self.upstream = false;
        self.reveal = true;
        let changed = self.document.committed() != &old;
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
    on_key: Option<KeyHandler>,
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
            on_key: None,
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

    /// See each key before the editor, except while composing. Return `true` to
    /// keep it from the editor and from the elements around the field.
    pub fn on_key(
        mut self,
        handle: impl Fn(&KeyDownEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_key = Some(Box::new(handle));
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
            (Role::PasswordInput, Mask::new(value).into_text())
        } else {
            (Role::TextInput, value.clone())
        };
        let wheel = editor.clone();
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
            .aria_placeholder(self.hint.clone())
            .when(!description.is_empty(), |el| {
                el.aria_description(description)
            })
            .when(multiline, |el| {
                el.on_scroll(move |event, _, cx| {
                    wheel.update(cx, |this, cx| this.wheel(event, cx));
                })
            })
            .min_w(px(0.))
            .h(window.line_height())
            .child(layout::canvas(
                editor.clone(),
                Look {
                    hint: self.hint,
                    placeholder: self.placeholder,
                    selection: self.selection,
                },
            ));
        if self.disabled {
            return surface;
        }
        let pointer = editor.clone();
        let keyboard = editor.clone();
        let on_key = self.on_key;
        surface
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
                keyboard.update(cx, |this, cx| this.key_down(event, window, cx));
            })
    }
}
