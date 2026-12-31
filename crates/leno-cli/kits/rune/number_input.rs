// SPDX-License-Identifier: MIT-0

//! A field for a number, with buttons that step it.

use super::field::{Field, field_options};
use super::field_box::{Look, affix, field_box};
use super::icons;
use super::style::{Part, Theme, restyle, text_style};
use super::theme::{DISABLED, SPACE};
use leno_rune::{label::Label, number};
use rune::{Align, El, Icon, Tx, TxHandler, row, text_input};

pub use leno_rune::number::{Event, Model, Number, Step};

/// A centered number between a minus and a plus button.
///
/// The arrow keys step the value. Shift with an arrow key and the Page keys
/// step a page. Typed text settles on Return and blur.
#[must_use]
pub struct NumberInput<'a> {
    field: Field<'a>,
    box_style: Option<Part<'a>>,
    placeholder: String,
    number: Number,
}

impl<'a> NumberInput<'a> {
    /// The label and message derive their keys as in [`Field::new`]. The buttons
    /// use `{key}-decrease` and `{key}-increase`.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
            placeholder: String::new(),
            number: Number::new(),
        }
    }

    /// Set the limits, step and format. Give the [`Model`] the same value.
    pub fn number(mut self, number: Number) -> Self {
        self.number = number;
        self
    }

    /// Show a hint while the field is empty.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = hint.into();
        self
    }

    /// Restyle the box around the number.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    field_options!();

    /// Fill the available width. `get` must return the same model as `model`,
    /// which updates itself. The handler hears of each settled value once.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = self.field.resolve(&theme);
        let control = theme.control();
        let font = theme.sizes().field;
        let disabled = self.field.disabled;
        let edit = model.edit();
        let editor = text_input(edit, text_style(font).features("'tnum' 1"))
            .color(theme.ink)
            .placeholder(self.placeholder.as_str(), theme.muted)
            .align(Align::Center)
            .grow(1.0)
            .shrink()
            .h_full()
            .py((control.height - font.line_height) / 2.0)
            .disabled(disabled);
        let (key, target) = self.field.label();
        let editor = Label { key: &key, target }.control(self.field.describe(editor));
        let button = |part: &str, name: &str, glyph: &'static Icon, step| {
            let key = format!("{}-{part}", self.field.key);
            let name = format!("{name} {}", self.field.name());
            let usable = self.number.can(model.draft(self.number), step);
            let face = affix(&theme, &key, &name, glyph);
            let shown = if usable || disabled {
                face
            } else {
                face.opacity(DISABLED)
            };
            let button =
                number::stepper(shown, step, model, self.number, get.clone(), send.clone());
            let holder = row();
            if usable {
                holder.child(button)
            } else {
                // A press on a button at its limit would go on to the text.
                let stop = TxHandler::any(|tx: &mut Tx| tx.live_only());
                holder.on_background_press(stop).child(button)
            }
        };
        let look = Look {
            focused: edit.focused,
            invalid: self.field.invalid(),
            disabled,
        };
        let line = row().center_y().h(control.height).px(SPACE.tight);
        let line = field_box(&theme, line, target, look)
            .child(button("decrease", "Decrease", &icons::MINUS, Step::Down))
            .child(number::control(
                editor,
                model,
                self.number,
                get.clone(),
                send.clone(),
            ))
            .child(button("increase", "Increase", &icons::PLUS, Step::Up));
        self.field.stack(&theme, restyle(line, self.box_style))
    }
}
