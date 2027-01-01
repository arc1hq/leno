// SPDX-License-Identifier: MIT-0

//! A labelled text field where people, files or tags stand in the text as chips.

use super::field::{Field, field_options};
use super::input::Input;
use super::style::{Part, Theme, restyle};
use super::textarea::Textarea;
use leno_rune::{input::Event as InputEvent, token_input};
use rune::{El, Icon, PillStyle, TextEdit, Tx};

pub use leno_rune::token_input::{Token, TokenText, editor, replace, value};

/// How strong the ink of a chip is. On a field it looks like the `chip` color.
const CHIP: f32 = 0.075;

pub(crate) type IconOf<'a> = &'a dyn Fn(&Token) -> Option<&'static Icon>;

/// Draw the tokens of an editor over `model` as chips.
pub(crate) fn chips(t: &Theme, editor: El, model: &TextEdit, icon: Option<IconOf<'_>>) -> El {
    let chip = PillStyle::new()
        // Rune draws a chip over the selection, which has to show through.
        .bg(t.ink.alpha(CHIP))
        .fg(t.ink)
        .radius(t.radii.sm)
        .pad_x(t.metrics.chip.padding);
    token_input::look(editor, model, |token| {
        match icon.and_then(|icon| icon(token)) {
            Some(glyph) => chip.icon(glyph),
            None => chip,
        }
    })
}

/// Create its editor with [`editor`], and read the text and tokens with [`value`].
/// Backspace, Delete, selection, copy and paste take a token as one piece.
#[must_use]
pub struct TokenInput<'a> {
    field: Field<'a>,
    box_style: Option<Part<'a>>,
    placeholder: String,
    rows: Option<u16>,
    return_submits: bool,
    icon: Option<IconOf<'a>>,
    bind: Option<Part<'a>>,
}

impl<'a> TokenInput<'a> {
    /// A field on one line. The label and message derive their keys as in [`Field::new`].
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: None,
            placeholder: String::new(),
            rows: None,
            return_submits: false,
            icon: None,
            bind: None,
        }
    }

    field_options!();

    /// Show a hint while the editor is empty.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = hint.into();
        self
    }

    /// Wrap the text and show this many lines. Longer text scrolls.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Let Return submit a field with several lines. Shift-Return still breaks the line.
    pub fn return_submits(mut self, submits: bool) -> Self {
        self.return_submits = submits;
        self
    }

    /// Draw a glyph before the label of a token, such as one for each kind.
    pub fn icon(mut self, icon: IconOf<'a>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Bind more to the editor, such as a trigger menu.
    pub fn bind(mut self, bind: Part<'a>) -> Self {
        self.bind = Some(bind);
        self
    }

    /// Restyle the box around the editor.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Fill the available width. `edit` must return the same editor as `model`.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &TextEdit,
        edit: impl Fn(&mut S) -> &mut TextEdit + Clone + 'static,
        send: impl Fn(&mut S, InputEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        let (icon, more) = (self.icon, self.bind);
        let bind = |editor: El| restyle(chips(&t, editor, model, icon), more);
        if let Some(rows) = self.rows {
            let mut area = Textarea::new("", "")
                .placeholder(self.placeholder)
                .rows(rows)
                .return_submits(self.return_submits)
                .bind(&bind);
            area.field = self.field;
            area.box_style = self.box_style;
            return area.build(theme, model, edit, send);
        }
        let mut input = Input::new("", "").placeholder(self.placeholder).bind(&bind);
        input.field = self.field;
        input.box_style = self.box_style;
        input.build(theme, model, edit, send)
    }
}
