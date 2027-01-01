// SPDX-License-Identifier: MIT-0

//! A wheel of options that turns under the pointer, and wheels side by side,
//! such as hours and minutes. Store a [`Model`] in the view for each wheel.

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Div, FontFeatures, SharedString, Stateful, StyleRefinement, Window, div,
    prelude::*, px,
};
pub use leno_gpui::wheel_picker::{Change, WheelPicker as Model};
use leno_gpui::wheel_picker::{Row, group};

use super::{
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, SPACE},
};

type Send = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Appearance and name for one wheel. It fills its container's width.
#[must_use]
pub struct WheelPicker {
    theme: Theme,
    name: SharedString,
    rows: u16,
    change: Option<Send>,
    commit: Option<Send>,
    band_style: StyleRefinement,
}

impl WheelPicker {
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            rows: 5,
            change: None,
            commit: None,
            band_style: StyleRefinement::default(),
        }
    }

    /// How many options are in view. The default is 5. An even number shows one
    /// more, so that one is at the center.
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows.max(3) | 1;
        self
    }

    /// Follow every option that a drag passes, including one that puts the
    /// option from before back.
    pub fn on_change(mut self, send: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(send));
        self
    }

    /// Receive the option once the wheel rests on a new one.
    pub fn on_commit(mut self, send: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.commit = Some(Rc::new(send));
        self
    }

    /// Restyle the band behind the option at the center. Wheels in a
    /// [`WheelGroup`] share the group's band instead.
    pub fn style_band(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.band_style = style(self.band_style);
        self
    }

    pub fn build(self, model: &Model, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let band = band(&self.theme, &self.band_style);
        self.wheel(model, Some(band), window, cx)
    }

    fn wheel(
        self,
        model: &Model,
        band: Option<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = self.theme;
        let id = model.id();
        let root = div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .aria_label(self.name)
            .w_full()
            .flex_none()
            .children(band)
            .when(model.is_focus_visible(window), |el| {
                el.child(halo(&t, t.radii.md))
            })
            .when(model.is_disabled(), |el| el.opacity(DISABLED));
        model.set_animated(t.motion_scale() > 0.);
        let (change, commit, rows) = (self.change, self.commit, self.rows);
        let key = model.id();
        model.control(
            root,
            (px(t.sizes().select_row), rows.into()),
            move |row| option(&t, &key, rows, row),
            move |kind, index, window, cx| {
                let send = match kind {
                    Change::Live => &change,
                    Change::Commit => &commit,
                };
                if let Some(send) = send {
                    send(&index, window, cx);
                }
            },
            cx,
        )
    }
}

/// Wheels side by side that set one value together, over one band. They share
/// its width equally.
#[must_use]
pub struct WheelGroup {
    theme: Theme,
    name: SharedString,
    rtl: bool,
    wheels: Vec<(WheelPicker, Model)>,
    band_style: StyleRefinement,
}

impl WheelGroup {
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            rtl: false,
            wheels: Vec::new(),
            band_style: StyleRefinement::default(),
        }
    }

    /// Add a wheel after the others.
    pub fn wheel(mut self, wheel: WheelPicker, model: &Model) -> Self {
        self.wheels.push((wheel, model.clone()));
        self
    }

    /// Put the first wheel on the right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Restyle the band behind the options at the center.
    pub fn style_band(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.band_style = style(self.band_style);
        self
    }

    pub fn build(
        self,
        id: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let id = id.into();
        let models: Vec<Model> = self.wheels.iter().map(|(_, model)| model.clone()).collect();
        let wheels: Vec<Stateful<Div>> = self
            .wheels
            .into_iter()
            .map(|(wheel, model)| wheel.wheel(&model, None, window, cx).flex_1().min_w_0())
            .collect();
        let root = div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .aria_label(self.name)
            .relative()
            .w_full()
            .flex()
            .when(self.rtl, Styled::flex_row_reverse)
            .items_center()
            .gap(px(SPACE.inline))
            .child(band(&self.theme, &self.band_style))
            .children(wheels);
        group(root, &models, self.rtl)
    }
}

/// The mark behind the center row, drawn like a highlighted option of a list.
fn band(t: &Theme, style: &StyleRefinement) -> Div {
    let band = div()
        .w_full()
        .h(px(t.sizes().select_row))
        .rounded(px(t.radii.sm))
        .bg(t.item_highlight);
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .child(restyle(band, style))
}

/// GPUI cannot mask content, so each row fades by its distance from the center.
fn option(t: &Theme, id: &SharedString, rows: u16, row: Row) -> AnyElement {
    let rows = f32::from(rows);
    let fade = (rows / 2. - row.offset.abs()) / ((rows - 1.) / 2.);
    let shown = if row.enabled { 1. } else { DISABLED };
    let key = format!("{id}-option-{}", row.index);
    let tabular = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
    let line = div()
        .debug_selector(move || key)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .px(px(SPACE.inline))
        .font_features(tabular)
        .text_color(t.ink)
        .opacity(fade.clamp(0., 1.) * shown)
        .child(div().min_w_0().truncate().child(row.label));
    typography(line, t.sizes().field).into_any_element()
}
