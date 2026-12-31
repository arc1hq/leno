// SPDX-License-Identifier: MIT-0

//! A field for a short code, one slot per character.

use super::field::{Field, field_options};
use super::field_box::field_surface;
use super::style::{Part, Theme, label, restyle, text_style};
use super::theme::{FOCUS, SPACE};
use leno_rune::{label::Label, otp};
use rune::{Color, Direction, El, Tx, el, row, text_input};

pub use leno_rune::otp::{Event, Kind, Model, Rules};

const DASH: [f32; 2] = [SPACE.stack, SPACE.tight];

/// Slots for a verification code. Assistive technology, paste and autofill see
/// one text field that holds the whole code.
#[must_use]
pub struct OtpInput<'a> {
    field: Field<'a>,
    rules: Rules,
    split: Option<usize>,
    slot_style: Option<Part<'a>>,
}

impl<'a> OtpInput<'a> {
    /// The label and message derive their keys as in [`Field::new`].
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            rules: Rules::default(),
            split: None,
            slot_style: None,
        }
    }

    /// The number of characters. The default is six.
    pub fn length(mut self, length: usize) -> Self {
        self.rules.length = length.max(1);
        self
    }

    /// Which characters the code takes. The default is digits.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.rules.kind = kind;
        self
    }

    /// Put a dash after every `slots` characters.
    pub fn split(mut self, slots: usize) -> Self {
        self.split = (slots > 0).then_some(slots);
        self
    }

    /// Draw bullets, and keep the code out of the clipboard and assistive technology.
    pub fn masked(mut self, masked: bool) -> Self {
        self.rules.masked = masked;
        self
    }

    /// Restyle every slot.
    pub fn style_slot(mut self, style: Part<'a>) -> Self {
        self.slot_style = Some(style);
        self
    }

    field_options!();

    /// `get` must return the same model as `model`, which updates itself. The
    /// handler hears of each change, and of [`Event::Complete`] once the last
    /// slot fills.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = self.field.resolve(&theme);
        let slot = theme.sizes().slot;
        let code = model.code(self.rules);
        let focused = model.edit().focused && !self.field.disabled;
        let active = focused.then(|| model.active(self.rules));
        let mut line = row().dir(Direction::Ltr).center_y();
        let mut starts = Vec::with_capacity(code.length());
        let mut gaps = 0.0;
        for at in 0..code.length() {
            if at > 0 {
                let dash = self.split.is_some_and(|every| at.is_multiple_of(every));
                gaps += if dash {
                    line = line.child(Self::dash(&theme));
                    2.0 * slot.break_gap + DASH[0]
                } else {
                    line = line.child(el().w(slot.gap));
                    slot.gap
                };
            }
            starts.push(gaps);
            line = line.child(self.slot(&theme, code.slot(at), active == Some(at)));
        }
        let clear = Color::TRANSPARENT;
        let editor = text_input(model.edit(), text_style(slot.font))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .py((slot.size - slot.font.line_height) / 2.0)
            .color(clear)
            .caret_color(clear)
            .selection_color(clear)
            .disabled(self.field.disabled);
        let (key, target) = self.field.label();
        let editor = Label { key: &key, target }.control(self.field.describe(editor));
        let nearest = move |x: f32, width: f32| {
            // Slots get narrower together when the field is short of room.
            let slots: f32 = starts.iter().map(|_| 1.0_f32).sum();
            let size = (width - gaps) / slots;
            let mut middle = size / 2.0;
            let off = starts.iter().map(|gap| {
                let off = (gap + middle - x).abs();
                middle += size;
                off
            });
            off.enumerate()
                .min_by(|(_, a), (_, b)| a.total_cmp(b))
                .map_or(0, |(at, _)| at)
        };
        let editor = otp::control(editor, target, self.rules, nearest, get, send);
        let slots = line.shrink().min_w(0.0).a11y_hidden();
        let line = row().self_start().max_w_full();
        let line = line.child(slots).child(editor);
        self.field.stack(&theme, line)
    }

    fn slot(&self, theme: &Theme, value: Option<char>, active: bool) -> El {
        let slot = theme.sizes().slot;
        let invalid = self.field.invalid();
        let mut face = field_surface(
            theme,
            row()
                .center()
                .size(slot.size, slot.size)
                .min_w(0.0)
                .shrink(),
            active,
            invalid,
            self.field.disabled,
        );
        if active {
            face = face.box_shadow(rune::Shadow {
                spread: FOCUS.field_width,
                color: if invalid {
                    theme.field_error_ring
                } else {
                    theme.field_ring
                },
                ..rune::Shadow::default()
            });
        }
        let face = match value {
            Some(_) if self.rules.masked => face.child(label("•", slot.font, theme.ink)),
            Some(value) => face.child(label(value, slot.font, theme.ink)),
            None if active => face.child(caret(theme)),
            None => face,
        };
        restyle(face, self.slot_style)
    }

    fn dash(theme: &Theme) -> El {
        let [width, height] = DASH;
        row().px(theme.sizes().slot.break_gap).child(
            el().size(width, height)
                .radius(height / 2.0)
                .fill(theme.muted.alpha(0.5)),
        )
    }
}

fn caret(theme: &Theme) -> El {
    el().size(1.0, theme.sizes().slot.font.size).fill(theme.ink)
}
