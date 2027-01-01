// SPDX-License-Identifier: MIT-0

//! Text that becomes a field in place. Keep one [`Model`] in app state for any
//! number of texts, pass every [`Event`] to `Model::on`, and keep the text it
//! returns yourself.

use super::field_box::{Look, field_box};
use super::spinner::Spinner;
use super::style::{Part, Theme, label, restyle, text_style};
use super::theme::{DISABLED, Density, FOCUS, SPACE, TYPE, Text};
pub use leno_rune::inline_edit::{Event, InlineEdit as Model, Save, Start};
use leno_rune::inline_edit::{display, field};
use rune::{Color, Cursor, El, LiveRegion, Tx, col, row, text_input};

/// One text. It fills its container, and the text stays in place when the field
/// opens.
#[must_use]
pub struct Editable<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    placeholder: &'a str,
    error: &'a str,
    font: Option<Text>,
    disabled: bool,
    pending: bool,
    box_style: Option<Part<'a>>,
}

impl<'a> Editable<'a> {
    /// `name` says what the text is, such as "Project name".
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            placeholder: "",
            error: "",
            font: None,
            disabled: false,
            pending: false,
            box_style: None,
        }
    }

    /// Shown while the text is empty.
    pub fn placeholder(mut self, text: &'a str) -> Self {
        self.placeholder = text;
        self
    }

    /// Shown below. The model's own check replaces it while the field is open.
    pub fn error(mut self, text: &'a str) -> Self {
        self.error = text;
        self
    }

    /// Draw the text in another style, such as `TYPE.heading` for a title.
    pub fn font(mut self, font: Text) -> Self {
        self.font = Some(font);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show that the last text is being saved. It keeps focus and cannot be
    /// edited until then.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// Restyle the box, which the text and the field share.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Draw the text of `item`, which is `value` now. Use `()` when the model
    /// has one text. `get` must return the same model.
    pub fn build<S: 'static, K: Clone + PartialEq + 'static>(
        &self,
        model: &Model<K>,
        item: K,
        value: &str,
        get: impl Fn(&mut S) -> &mut Model<K> + Clone + 'static,
        send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
    ) -> El {
        let editing = model.is_editing(&item);
        let open = editing && !self.disabled && !self.pending;
        let error = match model.error() {
            Some(refused) if open => refused,
            Some(_) | None => self.error,
        };
        let line = if open {
            self.field(model, error, get, send)
        } else {
            let line = self.text(item, value, error, send.clone());
            if editing {
                // It was disabled while the field was open.
                line.on_mount(move |s: &mut S, tx| send(s, Event::Cancel, tx))
            } else {
                line
            }
        };
        let t = &self.theme;
        let root = col()
            .w_full()
            .min_w(0.0)
            .gap(SPACE.inline)
            .child(restyle(line, self.box_style));
        if error.is_empty() {
            return root;
        }
        root.child(
            label(error, TYPE.small, t.error)
                .key(self.error_key())
                .w_full()
                .px(t.control().padding)
                .wrap()
                .live_region(LiveRegion::Polite),
        )
    }

    fn error_key(&self) -> String {
        format!("{}-error", self.key)
    }

    fn face(&self) -> Text {
        self.font.unwrap_or(self.theme.sizes().field)
    }

    fn height(&self) -> f32 {
        let least = self.face().line_height + 2.0 * SPACE.inline;
        self.theme.control().height.max(least)
    }

    /// The measures that keep the text in place.
    fn frame(&self) -> El {
        row()
            .w_full()
            .h(self.height())
            .px(self.theme.control().padding)
            .center_y()
    }

    fn field<S: 'static, K: Clone + PartialEq + 'static>(
        &self,
        model: &Model<K>,
        error: &str,
        get: impl Fn(&mut S) -> &mut Model<K> + Clone + 'static,
        send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
    ) -> El {
        let (t, font) = (&self.theme, self.face());
        let mut editor = text_input(model.edit(), text_style(font))
            .label(self.name)
            .color(t.ink)
            .placeholder(self.placeholder, t.muted)
            .grow(1.0)
            .shrink()
            .h_full()
            .py((self.height() - font.line_height) / 2.0);
        if !error.is_empty() {
            editor = editor.described_by(self.error_key());
        }
        let look = Look {
            focused: model.edit().focused,
            invalid: !error.is_empty(),
            disabled: false,
        };
        field_box(t, self.frame(), model.key(), look)
            .key(format!("{}-box", self.key))
            .child(field(editor, model, get, send))
    }

    fn text<S: 'static, K: Clone + 'static>(
        &self,
        item: K,
        value: &str,
        error: &str,
        send: impl Fn(&mut S, Event<K>, &mut Tx) + Clone + 'static,
    ) -> El {
        let (t, font) = (&self.theme, self.face());
        let (shown, color) = if value.is_empty() {
            (self.placeholder, t.muted)
        } else {
            (value, t.ink)
        };
        let state = if self.disabled {
            "Disabled"
        } else if self.pending {
            "Saving"
        } else {
            "Press Enter to edit"
        };
        let text = label(shown, font, color)
            .key(format!("{}-text", self.key))
            .grow(1.0)
            .min_w(0.0)
            .truncate()
            .a11y_hidden();
        let line = self
            .frame()
            .gap(SPACE.inline)
            .radius(t.control().radius)
            .border(1.0, Color::TRANSPARENT)
            .role("textbox")
            .label(self.name)
            .a11y_value(value)
            .focus_ring(FOCUS.width, -FOCUS.width, t.focus)
            .child(text);
        let line = if error.is_empty() {
            line.description(state)
        } else {
            line.invalid(true).described_by(self.error_key())
        };
        if self.disabled {
            return line.key(self.key).disabled(true).opacity(DISABLED);
        }
        if self.pending {
            let spinner = Spinner::new(*t).label("Saving");
            return line
                .key(self.key)
                .busy(true)
                .focusable(true)
                .child(spinner.build(&format!("{}-spinner", self.key)));
        }
        let line = line
            .cursor(Cursor::Text)
            .hover_tracks_bounds()
            .hover(t.hover);
        display(line, self.key, item, value, send)
    }
}
