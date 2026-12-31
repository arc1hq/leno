// SPDX-License-Identifier: MIT-0

//! Small helpers shared by the components.

use super::theme::{self, DISABLED, FOCUS};
use leno_rune::button::Status;
use rune::{Color, Cursor, El, SpringPair, TextStyle, Transition, text};

/// View settings and semantic colors projected into Rune's color space.
pub type Theme = theme::Theme<Color>;

/// Adjusts one part of a control, after Leno applies the default style.
///
/// The part arrives in its current state, such as an invalid box with a red
/// border. Shadows add to the default ones.
pub type Part<'a> = &'a dyn Fn(El) -> El;

/// Convert a customized palette once before rendering controls.
pub fn palette(colors: impl Into<theme::Theme>) -> Theme {
    colors.into().map(|color| {
        let color = color.normalized();
        Color::srgb(color.rgb).alpha(color.alpha)
    })
}

/// Render a line of text using the complete type scale, including tracking and line height.
pub fn label(value: impl Into<String>, font: theme::Text, color: Color) -> El {
    text(value.into()).font(text_style(font)).color(color)
}

pub(crate) fn text_style(font: theme::Text) -> TextStyle {
    TextStyle::new(font.size, font.weight)
        .lh(font.line_height)
        .tracking(font.tracking)
}

/// Add focus and pointer feedback to a flat control. Set `changes` to false
/// for an already selected option whose activation does nothing.
pub fn feedback(base: El, theme: Theme, status: Status, changes: bool) -> El {
    interactive(base, theme.focus, status, changes.then_some(theme.hover))
}

pub(crate) fn interactive(base: El, focus: Color, status: Status, hover: Option<Color>) -> El {
    let face = base
        .cursor(Cursor::Default)
        .focus_ring(FOCUS.width, FOCUS.offset, focus);
    if status == Status::Busy {
        return face;
    }
    if status != Status::Enabled {
        return face.disabled(status == Status::Disabled).opacity(DISABLED);
    }
    match hover {
        Some(color) => face.hover_tracks_bounds().hover(color).press(color),
        None => face,
    }
}

pub(crate) fn disable_if(content: El, disabled: bool) -> El {
    if disabled {
        content.disabled(true).opacity(DISABLED).inert()
    } else {
        content
    }
}

pub(crate) fn restyle(part: El, style: Option<Part<'_>>) -> El {
    match style {
        Some(style) => style(part),
        None => part,
    }
}

pub(crate) fn spring(value: theme::Spring, scale: f32) -> rune::Spring {
    rune::Spring::try_new(value.seconds * scale, value.bounce).unwrap_or(rune::Spring::NONE)
}

pub(crate) fn transition(
    effect: Transition,
    enter: theme::Spring,
    exit: theme::Spring,
    scale: f32,
) -> Transition {
    if scale == 0.0 {
        return Transition::none();
    }
    effect.springs(SpringPair::new(spring(enter, scale), spring(exit, scale)))
}
