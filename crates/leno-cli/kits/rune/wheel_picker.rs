// SPDX-License-Identifier: MIT-0

//! A wheel of options that turns under the pointer, and wheels side by side,
//! such as hours and minutes. Store a [`Model`] in app state for each wheel and
//! pass every [`Event`] to `Model::on`, which returns true once a new option is
//! committed.

use super::style::{Part, Theme, restyle, text_style};
use super::theme::{DISABLED, FOCUS, SPACE};
use leno_rune::wheel_picker::{Row, control, group};
use rune::{Direction, El, Tx, col, el, row, text};

pub use leno_rune::wheel_picker::{Event, WheelPicker as Model};

/// Appearance and name for one wheel. It fills its container's width.
#[must_use]
pub struct WheelPicker<'a> {
    theme: Theme,
    name: &'a str,
    rows: u16,
    band_style: Option<Part<'a>>,
}

impl<'a> WheelPicker<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            rows: 5,
            band_style: None,
        }
    }

    /// How many options are in view. The default is 5. An even number shows one
    /// more, so that one is at the center.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows.max(3) | 1;
        self
    }

    /// Restyle the band behind the option at the center. Wheels in a
    /// [`WheelGroup`] share the group's band instead.
    pub fn style_band(mut self, style: Part<'a>) -> Self {
        self.band_style = Some(style);
        self
    }

    pub fn build<S: 'static>(
        self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let band = band(&self.theme, self.band_style);
        self.wheel(model, Some(band), send)
    }

    fn wheel<S: 'static>(
        self,
        model: &Model,
        band: Option<El>,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let rows = f32::from(self.rows);
        let fade = (rows - 1.0) / 2.0 / rows;
        let root = el()
            .w_full()
            .radius(t.radii.md)
            .label(self.name)
            .focus_ring(FOCUS.width, FOCUS.offset, t.focus)
            .children(band);
        let root = if model.is_disabled() {
            root.opacity(DISABLED)
        } else {
            root
        };
        model.set_animated(t.motion_scale() > 0.0);
        control(
            root,
            model,
            (t.sizes().select_row, self.rows.into()),
            |strip| strip.mask_fade_y(fade, fade),
            |row| option(&t, model.id(), row),
            send,
        )
    }
}

/// Wheels side by side that set one value together, over one band. They share
/// its width equally.
#[must_use]
pub struct WheelGroup<'a> {
    theme: Theme,
    name: &'a str,
    direction: Option<Direction>,
    models: Vec<&'a Model>,
    wheels: Vec<El>,
    band_style: Option<Part<'a>>,
}

impl<'a> WheelGroup<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            direction: None,
            models: Vec::new(),
            wheels: Vec::new(),
            band_style: None,
        }
    }

    /// Add a wheel after the others.
    pub fn wheel<S: 'static>(
        mut self,
        wheel: WheelPicker<'_>,
        model: &'a Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> Self {
        self.wheels.push(wheel.wheel(model, None, send));
        self.models.push(model);
        self
    }

    /// Put the first wheel on the right. The default follows the surrounding view.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.direction = Some(if rtl { Direction::Rtl } else { Direction::Ltr });
        self
    }

    /// Restyle the band behind the options at the center.
    pub fn style_band(mut self, style: Part<'a>) -> Self {
        self.band_style = Some(style);
        self
    }

    /// The key must be unique in the window.
    pub fn build<S: 'static>(self, key: &str) -> El {
        let cells = self
            .wheels
            .into_iter()
            .map(|wheel| col().grow(1.0).flex_basis(0.0).min_w(0.0).child(wheel));
        let root = row()
            .key(key)
            .label(self.name)
            .w_full()
            .items_center()
            .gap(SPACE.inline)
            .child(band(&self.theme, self.band_style))
            .children(cells);
        let root = match self.direction {
            Some(direction) => root.dir(direction),
            None => root,
        };
        group::<S>(root, &self.models)
    }
}

/// The mark behind the center row, drawn like a highlighted option of a list.
fn band(t: &Theme, style: Option<Part<'_>>) -> El {
    let band = el()
        .w_full()
        .h(t.sizes().select_row)
        .radius(t.radii.sm)
        .fill(t.item_highlight);
    col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .justify_center()
        .a11y_hidden()
        .child(restyle(band, style))
}

fn option(t: &Theme, id: &str, option: Row) -> El {
    let font = text_style(t.sizes().field).features("'tnum' 1");
    let line = text(option.label.to_owned())
        .font(font)
        .color(t.ink)
        .truncate();
    row()
        .key(format!("{id}-option-{}", option.index))
        .w_full()
        .h_full()
        .center()
        .px(SPACE.inline)
        .opacity(if option.enabled { 1.0 } else { DISABLED })
        .child(line)
}
