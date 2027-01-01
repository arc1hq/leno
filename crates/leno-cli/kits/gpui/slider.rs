// SPDX-License-Identifier: MIT-0

//! A track with one or more thumbs. Store a [`Model`] in the view. It keeps the
//! values, and [`Slider::on_commit`] reports them once a drag or key settles.

use std::rc::Rc;

use gpui::{
    App, BoxShadow, Div, SharedString, Stateful, StyleRefinement, Window, div, linear_color_stop,
    linear_gradient, prelude::*, px, relative,
};
pub use leno_gpui::slider::{Change, Orientation, Slider as Model, Steps};

use super::{
    style::{Theme, restyle, ring},
    theme::{DISABLED, FOCUS},
};

type Send = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

/// Appearance and names for one slider. It fills its container's width, or its
/// height when the model is vertical.
#[must_use]
pub struct Slider {
    theme: Theme,
    name: SharedString,
    thumbs: Vec<SharedString>,
    text: Option<Box<dyn Fn(f32) -> String>>,
    change: Option<Send>,
    commit: Option<Send>,
    track_style: StyleRefinement,
    range_style: StyleRefinement,
    thumb_style: StyleRefinement,
}

impl Slider {
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            thumbs: Vec::new(),
            text: None,
            change: None,
            commit: None,
            track_style: StyleRefinement::default(),
            range_style: StyleRefinement::default(),
            thumb_style: StyleRefinement::default(),
        }
    }

    /// Name each thumb of a range, in value order. Thumbs without a name use the slider's.
    pub fn thumbs<N: Into<SharedString>>(mut self, names: impl IntoIterator<Item = N>) -> Self {
        self.thumbs = names.into_iter().map(Into::into).collect();
        self
    }

    /// Announce each value as text, such as a price or a duration.
    pub fn value_text(mut self, text: impl Fn(f32) -> String + 'static) -> Self {
        self.text = Some(Box::new(text));
        self
    }

    /// Follow every move, including a cancelled drag that puts the values back.
    pub fn on_change(mut self, send: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(send));
        self
    }

    /// Receive the values once a drag, key or assistive action settles on them.
    pub fn on_commit(mut self, send: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.commit = Some(Rc::new(send));
        self
    }

    /// Restyle the track.
    pub fn style_track(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.track_style = style(self.track_style);
        self
    }

    /// Restyle the filled part of the track.
    pub fn style_range(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.range_style = style(self.range_style);
        self
    }

    /// Restyle every thumb. Set its size in the theme, which also places it.
    pub fn style_thumb(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.thumb_style = style(self.thumb_style);
        self
    }

    /// Draw the model's current values. Its inset is set for you.
    pub fn build(self, model: &Model, window: &mut Window, _: &mut App) -> Stateful<Div> {
        let m = self.theme.metrics.slider;
        model.set_inset(m.inset());
        let vertical = model.orientation() == Orientation::Vertical;
        let (change, commit) = (self.change.clone(), self.commit.clone());
        let send = move |kind, values: &[f32], window: &mut Window, cx: &mut App| {
            let send = match kind {
                Change::Live => &change,
                Change::Commit => &commit,
            };
            if let Some(send) = send {
                send(values, window, cx);
            }
        };
        let id = model.id();
        let root = div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .aria_label(self.name.clone())
            .relative()
            .flex_none()
            .map(|el| {
                if vertical {
                    el.w(px(m.thumb)).h_full()
                } else {
                    el.w_full().h(px(m.thumb))
                }
            })
            .child(self.track(model, vertical))
            .children((0..model.values().len()).map(|at| {
                let thumb = self.thumb(model, at, vertical, window);
                model.thumb(thumb, at, send.clone())
            }));
        model.control(root, send)
    }

    fn track(&self, model: &Model, vertical: bool) -> Div {
        let m = self.theme.metrics.slider;
        let t = &self.theme;
        let last = model.values().len().saturating_sub(1);
        let end = |at| model.fraction(at).unwrap_or_default();
        let (first, last_end) = (end(0), end(last));
        // Each edge is a fraction of the track and the pixels to add to it.
        let center = |f: f32| (f, m.inset() * (1. - 2. * f));
        let (from, to) = if last > 0 {
            (center(first.min(last_end)), center(first.max(last_end)))
        } else if vertical || model.is_rtl() {
            (center(first), (1., 0.))
        } else {
            ((0., 0.), center(first))
        };
        let key = format!("{}-range", model.id());
        let range = div()
            .debug_selector(move || key)
            .absolute()
            .rounded_full()
            .bg(t.accent);
        let range = if vertical {
            range
                .w_full()
                .top(relative(from.0))
                .mt(px(from.1))
                .bottom(relative(1. - to.0))
                .mb(px(-to.1))
        } else {
            range
                .h_full()
                .left(relative(from.0))
                .ml(px(from.1))
                .right(relative(1. - to.0))
                .mr(px(-to.1))
        };
        let range = restyle(range, &self.range_style);
        let edge = px((m.thumb - m.track) / 2.);
        let track = div()
            .absolute()
            .rounded_full()
            .bg(t.well)
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), t.groove)
                    .blur_radius(px(1.))
                    .inset(),
            ])
            .when(model.is_disabled(), |el| el.opacity(DISABLED));
        let track = if vertical {
            track.left(edge).w(px(m.track)).h_full()
        } else {
            track.top(edge).h(px(m.track)).w_full()
        };
        restyle(track, &self.track_style).child(range)
    }

    fn thumb(&self, model: &Model, at: usize, vertical: bool, window: &Window) -> Stateful<Div> {
        let m = self.theme.metrics.slider;
        let t = &self.theme;
        let id = model.id();
        let group = SharedString::from(format!("{id}-thumb-{at}"));
        let ringed = model.active() == Some(at) || model.is_focus_visible(at, window);
        // A spread shadow keeps the thumb's own radius, which would square it off.
        let halo = FOCUS.width + FOCUS.offset;
        let halo = div()
            .absolute()
            .inset(px(m.reach - halo))
            .rounded_full()
            .border(px(FOCUS.width))
            .border_color(t.focus)
            .bg(t.bg);
        let live = !model.is_disabled() && !model.is_read_only();
        let key = format!("{group}-face");
        let face = div()
            .debug_selector(move || key)
            .size(px(m.thumb))
            .rounded_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(t.thumb, 0.),
                linear_color_stop(t.thumb.blend(t.thumb_shade), 1.),
            ))
            .border_1()
            .border_color(t.thumb_edge)
            .shadow(vec![
                ring(t.thumb_ring, 0.5),
                BoxShadow::new(px(0.), px(1.), t.thumb_shadow).blur_radius(px(1.)),
            ])
            .when(live && !ringed, |el| {
                el.group_hover(group.clone(), |s| s.border_color(t.thumb_edge_hover))
            })
            .when(model.is_disabled(), |el| el.opacity(DISABLED));
        // GPUI fades each part on its own, so the track would show through the face.
        let back =
            (model.is_disabled()).then(|| div().absolute().inset_0().rounded_full().bg(t.bg));
        let f = model.fraction(at).unwrap_or_default();
        let shift = px(m.inset() * (1. - 2. * f) - m.hit() / 2.);
        let text = self.text.as_ref().zip(model.values().get(at).copied());
        let key = group.clone();
        div()
            .id(("thumb", at))
            .debug_selector(move || key.to_string())
            .group(group)
            .aria_label(self.thumbs.get(at).unwrap_or(&self.name).clone())
            .when_some(text, |el, (text, value)| el.aria_value(text(value)))
            .absolute()
            .size(px(m.hit()))
            .flex()
            .items_center()
            .justify_center()
            .map(|el| {
                if vertical {
                    el.left(px(-m.reach)).top(relative(f)).mt(shift)
                } else {
                    el.top(px(-m.reach)).left(relative(f)).ml(shift)
                }
            })
            .when(ringed, |el| el.child(halo))
            .child(
                div()
                    .relative()
                    .children(back)
                    .child(restyle(face, &self.thumb_style)),
            )
    }
}
