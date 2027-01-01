// SPDX-License-Identifier: MIT-0

//! A label and message around a control.

use super::style::{Part, Theme, disable_if, label, restyle};
use super::theme::{Density, SPACE, TYPE};
use leno_rune::label::Label;
use rune::{El, LiveRegion, Transition, TxHandler, col, row};

/// A label, a control and a line of help or validation text.
///
/// [`Input`](super::input::Input) and [`Textarea`](super::textarea::Textarea) already include one.
/// Wrap other controls, such as a radio group or a [`Select`](super::select::Select).
#[must_use]
pub struct Field<'a> {
    pub(crate) key: String,
    pub(crate) density: Option<Density>,
    pub(crate) disabled: bool,
    name: String,
    description: String,
    status: String,
    error: String,
    required: bool,
    label_style: Option<Part<'a>>,
    message_style: Option<Part<'a>>,
}

impl<'a> Field<'a> {
    /// Pass the key of the wrapped control. Pressing the label focuses it.
    /// The parts use the derived keys `{key}-label`, `{key}-description` and `{key}-error`.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            density: None,
            disabled: false,
            name: name.into(),
            description: String::new(),
            status: String::new(),
            error: String::new(),
            required: false,
            label_style: None,
            message_style: None,
        }
    }

    /// Show help below the control. An error takes its place.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }

    /// Display a short, politely announced message beside the label.
    pub fn status(mut self, text: impl Into<String>) -> Self {
        self.status = text.into();
        self
    }

    /// Show and politely announce a validation message. An empty string clears it.
    /// Pass the same text to [`Select::error`](super::select::Select::error) to mark the trigger.
    pub fn error(mut self, text: impl Into<String>) -> Self {
        self.error = text.into();
        self
    }

    /// Mark the label with an asterisk and expose the required state.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Match the density of the control. Labels and messages use the same type at both.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Match a compact control.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Dim the text and ignore label presses. Disable the wrapped control separately.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the label.
    pub fn style_label(mut self, style: Part<'a>) -> Self {
        self.label_style = Some(style);
        self
    }

    /// Restyle the description or error below the control.
    pub fn style_message(mut self, style: Part<'a>) -> Self {
        self.message_style = Some(style);
        self
    }

    /// Fill the available width with the label above `control` and the message below it.
    pub fn build(self, theme: Theme, control: El) -> El {
        let dim = |part| disable_if(part, self.disabled);
        let root = self
            .describe(col())
            .role("group")
            .label(self.name.as_str())
            .child(dim(self.header(&theme)))
            .child(control);
        frame(match self.message_line(&theme) {
            Some(line) => root.child(dim(line)),
            None => root,
        })
    }

    pub(crate) fn resolve(&self, theme: &Theme) -> Theme {
        theme.with_density(self.density.unwrap_or(theme.density))
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn invalid(&self) -> bool {
        !self.error.is_empty()
    }

    pub(crate) fn label(&self) -> (String, &str) {
        (format!("{}-label", self.key), &self.key)
    }

    fn message(&self) -> Option<(String, &str)> {
        if self.invalid() {
            Some((format!("{}-error", self.key), &self.error))
        } else if self.description.is_empty() {
            None
        } else {
            Some((format!("{}-description", self.key), &self.description))
        }
    }

    pub(crate) fn describe(&self, control: El) -> El {
        let control = control.required(self.required);
        match self.message() {
            Some((key, _)) => control.described_by(key).invalid(self.invalid()),
            None => control,
        }
    }

    fn title(&self, theme: &Theme) -> El {
        let (key, target) = self.label();
        let caption = Label { key: &key, target };
        let title = label(self.name.as_str(), TYPE.body_strong, theme.ink).truncate();
        let title = restyle(title, self.label_style);
        if !self.required {
            return caption.root(title.grow(1.0));
        }
        let target = target.to_owned();
        row()
            .grow(1.0)
            .min_w(0.0)
            .gap(SPACE.tight)
            .child(caption.root(title))
            .child(
                label("*", TYPE.body_strong, theme.error)
                    .grow(1.0)
                    .preserve_focus_on_press(true)
                    .on_background_press(TxHandler::any(move |tx| tx.focus(target.clone(), false)))
                    .a11y_hidden(),
            )
    }

    fn header(&self, theme: &Theme) -> El {
        row()
            .w_full()
            .center_y()
            .gap(SPACE.inline)
            .child(self.title(theme))
            .child(
                label(self.status.as_str(), TYPE.body_strong, theme.accent)
                    .live_region(LiveRegion::Polite)
                    .truncate(),
            )
    }

    pub(crate) fn message_line(&self, theme: &Theme) -> Option<El> {
        let (key, text) = self.message()?;
        let color = if self.invalid() {
            theme.error
        } else {
            theme.muted
        };
        let line = label(text, TYPE.small, color)
            .key(key)
            .w_full()
            .min_w(0.0)
            .wrap()
            .transition(Transition::none());
        let line = restyle(line, self.message_style);
        Some(if self.invalid() {
            line.live_region(LiveRegion::Polite)
        } else {
            line
        })
    }

    /// The layout without a group, for editors that carry their own name and description.
    pub(crate) fn stack(&self, theme: &Theme, control: El) -> El {
        let root = frame(col()).child(self.header(theme)).child(control);
        let root = match self.message_line(theme) {
            Some(line) => root.child(line),
            None => root,
        };
        disable_if(root, self.disabled)
    }
}

fn frame(root: El) -> El {
    root.w_full().min_w(0.0).gap(SPACE.inline)
}

/// The options that every labelled field shares, for a type with a `field`.
macro_rules! field_options {
    () => {
        /// Display a short, politely announced message beside the label.
        pub fn status(mut self, message: impl Into<String>) -> Self {
            self.field = self.field.status(message);
            self
        }

        /// Show help below the control. An error takes its place.
        pub fn description(mut self, text: impl Into<String>) -> Self {
            self.field = self.field.description(text);
            self
        }

        /// Mark the field invalid and show the reason. An empty string clears it.
        pub fn error(mut self, text: impl Into<String>) -> Self {
            self.field = self.field.error(text);
            self
        }

        /// Mark the label with an asterisk and expose the required state.
        pub fn required(mut self, required: bool) -> Self {
            self.field = self.field.required(required);
            self
        }

        /// Use compact dimensions.
        pub fn compact(self, compact: bool) -> Self {
            self.density(super::theme::Density::new(compact))
        }

        /// Use the shared density for this control.
        pub fn density(mut self, density: super::theme::Density) -> Self {
            self.field = self.field.density(density);
            self
        }

        /// Block pointer and keyboard input across the entire field.
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.field = self.field.disabled(disabled);
            self
        }

        /// Restyle the label.
        pub fn style_label(mut self, style: super::style::Part<'a>) -> Self {
            self.field = self.field.style_label(style);
            self
        }

        /// Restyle the description or error below the control.
        pub fn style_message(mut self, style: super::style::Part<'a>) -> Self {
            self.field = self.field.style_message(style);
            self
        }
    };
}
pub(crate) use field_options;
