// SPDX-License-Identifier: MIT-0

//! A labelled text field where people, files or tags stand in the text as chips.

use std::rc::Rc;

use gpui::{AnyElement, App, Div, Entity, SharedString, StyleRefinement, Window, px};
use leno_gpui::input::TokenFace;
pub use leno_gpui::input::{Editor, Event as InputEvent, Token, TokenText};

use super::{
    field::{Field, field_options},
    input::Input,
    style::Theme,
    textarea::Textarea,
};

pub(crate) type Icon = Rc<dyn Fn(&Token) -> Option<AnyElement>>;

/// Create its editor with [`Editor::new`] for one line or [`Editor::multiline`] for
/// several, and keep it in the view. Read the text and tokens from
/// [`Editor::value`]. Backspace, Delete, selection, copy and paste take a token as
/// one piece.
#[must_use]
pub struct TokenInput {
    field: Field,
    box_style: StyleRefinement,
    hint: SharedString,
    rows: u16,
    read_only: bool,
    icon: Option<Icon>,
}

impl TokenInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            rows: 3,
            read_only: false,
            icon: None,
        }
    }

    field_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Visible lines of a multiline editor. Longer text scrolls.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Draw a glyph before the label of a token, such as one for each kind. It
    /// fills a square as high as the label.
    pub fn icon(mut self, draw: impl Fn(&Token) -> Option<AnyElement> + 'static) -> Self {
        self.icon = Some(Rc::new(draw));
        self
    }

    /// Subscribe to [`InputEvent`] on the editor for focus, change and submit events.
    pub fn build(
        self,
        theme: Theme,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        let look = face(&t, self.icon);
        if editor.read(cx).is_multiline() {
            let mut area = Textarea::new("", "")
                .placeholder(self.hint)
                .rows(self.rows)
                .read_only(self.read_only);
            area.field = self.field;
            area.box_style = self.box_style;
            area.tokens = Some(Box::new(look));
            return area.build(theme, editor, window, cx);
        }
        let mut input = Input::new("", "")
            .placeholder(self.hint)
            .read_only(self.read_only);
        input.field = self.field;
        input.box_style = self.box_style;
        input.tokens = Some(Box::new(look));
        input.build(theme, editor, window, cx)
    }
}

/// The chip of a combobox, a little lower so that lines of chips stay apart.
pub(crate) fn face(t: &Theme, icon: Option<Icon>) -> impl Fn(&Token) -> TokenFace + 'static {
    let chip = t.metrics.chip;
    let height = chip.height.min(t.sizes().field.line_height - 2.);
    let (ink, fill, radius) = (t.ink, t.chip, t.radii.sm);
    move |token| {
        let icon = icon.as_ref().and_then(|draw| draw(token));
        TokenFace {
            ink,
            fill,
            radius: px(radius),
            height: px(height),
            padding: px(chip.padding),
            icon: icon.map(|icon| (px(chip.font.size), icon)),
        }
    }
}
