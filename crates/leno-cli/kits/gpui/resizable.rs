// SPDX-License-Identifier: MIT-0

//! Panes with dividers that people drag or move with the arrow keys.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Role, SharedString, Stateful, StyleRefinement, Window, container_query,
    div, prelude::*, px,
};
use leno_gpui::resizable::{Handler, Options};
pub use leno_gpui::resizable::{Pane, Resizable as Model};

use super::{
    style::{Theme, restyle, ring},
    theme::FOCUS,
};

/// Panes side by side, or stacked with [`vertical`](Self::vertical).
///
/// The panes fill the element that `build` returns. Give it a size, or let its
/// parent.
#[must_use]
pub struct Resizable {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    options: Options,
    grip: bool,
    panes: Vec<(SharedString, Pane, AnyElement)>,
    change: Handler,
    divider_style: StyleRefinement,
    grip_style: StyleRefinement,
}

impl Resizable {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            options: Options::default(),
            grip: false,
            panes: Vec::new(),
            change: Rc::new(|_, _, _| {}),
            divider_style: StyleRefinement::default(),
            grip_style: StyleRefinement::default(),
        }
    }

    /// Stack the panes.
    pub fn vertical(mut self) -> Self {
        self.options.vertical = true;
        self
    }

    /// Order the panes from right to left.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.options.rtl = rtl;
        self
    }

    /// Draw a grip on each divider.
    pub fn grip(mut self, grip: bool) -> Self {
        self.grip = grip;
        self
    }

    /// Keep the panes at their sizes. Their content stays usable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.options.disabled = disabled;
        self
    }

    /// Add a pane. The divider after it takes its name. A collapsed pane drops
    /// its content.
    pub fn pane(
        mut self,
        name: impl Into<SharedString>,
        pane: Pane,
        content: impl IntoElement,
    ) -> Self {
        self.panes
            .push((name.into(), pane, content.into_any_element()));
        self
    }

    /// Receive the shares once per finished change, for saving a layout. Pass
    /// them to [`Model::restored`] later.
    pub fn on_resize(
        mut self,
        on_resize: impl Fn(&[f32], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Rc::new(on_resize);
        self
    }

    /// Restyle the line of each divider.
    pub fn style_divider(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.divider_style = style(self.divider_style);
        self
    }

    pub fn style_grip(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.grip_style = style(self.grip_style);
        self
    }

    pub fn build(self, model: &Model, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        let limits: Vec<Pane> = self.panes.iter().map(|(_, pane, _)| *pane).collect();
        model.layout(&limits, self.options, cx);
        let key = self.key.clone();
        let model = model.clone();
        div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .role(Role::Group)
            .aria_label(self.name.clone())
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(container_query(move |size, window, cx| {
                let total = if self.options.vertical {
                    size.height
                } else {
                    size.width
                };
                self.fill(&model, total.as_f32(), window, cx)
            }))
    }

    fn fill(mut self, model: &Model, length: f32, window: &mut Window, cx: &mut App) -> Div {
        let m = self.theme.metrics.divider;
        let vertical = self.options.vertical;
        let panes = std::mem::take(&mut self.panes);
        let last = panes.len().saturating_sub(1);
        let lines = m.line * panes.iter().skip(1).map(|_| 1.).sum::<f32>();
        let sizes = model.sizes((length - lines).max(0.));
        let mut body = div().relative().size_full().flex().map(|el| {
            if vertical {
                el.flex_col()
            } else if self.options.rtl {
                el.flex_row_reverse()
            } else {
                el.flex_row()
            }
        });
        let mut handles = Vec::new();
        let mut edge = 0.;
        for (at, ((name, _, content), size)) in panes.into_iter().zip(sizes).enumerate() {
            let key = format!("{}-pane-{at}", self.key);
            let pane = div()
                .id(("pane", at))
                .debug_selector(move || key)
                .role(Role::Group)
                .aria_label(name.clone())
                .relative()
                .flex_none()
                .overflow_hidden()
                .map(|el| {
                    if vertical {
                        el.w_full().h(px(size))
                    } else {
                        el.h_full().w(px(size))
                    }
                })
                .children(model.pane(at, content, window, cx));
            body = body.child(pane);
            edge += size;
            if at < last {
                body = body.child(self.stop(model, at, name));
                handles.push(self.handle(model, at, edge, window));
                edge += m.line;
            }
        }
        body.children(handles)
    }

    /// The focus stop between two panes. It is as wide as the hit area, so a
    /// screen reader's cursor can be seen around it.
    fn stop(&self, model: &Model, at: usize, name: SharedString) -> Stateful<Div> {
        let m = self.theme.metrics.divider;
        let pull = px((m.line - m.hit) / 2.);
        let key = format!("{}-divider-{at}", self.key);
        let stop = div()
            .id(("divider", at))
            .debug_selector(move || key)
            .aria_label(name)
            .flex_none()
            .map(|el| {
                if self.options.vertical {
                    el.w_full().h(px(m.hit)).my(pull)
                } else {
                    el.h_full().w(px(m.hit)).mx(pull)
                }
            });
        model.divider(stop, at, &self.change)
    }

    fn handle(&self, model: &Model, at: usize, edge: f32, window: &Window) -> Div {
        let t = &self.theme;
        let m = t.metrics.divider;
        let vertical = self.options.vertical;
        let group = SharedString::from(format!("{}-divider-{at}", self.key));
        let focused = model.is_focus_visible(at, window);
        let held = model.dragging() == Some(at);
        let lit = held || focused;
        let hovers = model.dragging().is_none() && !self.options.disabled;
        let ink = if lit { t.focus } else { t.border };
        let key = format!("{group}-line");
        let line = div()
            .debug_selector(move || key)
            .flex_none()
            // The ring fills the line, and its color is translucent.
            .when(!focused, |el| el.bg(ink))
            .map(|el| {
                if vertical {
                    el.w_full().h(px(m.line))
                } else {
                    el.h_full().w(px(m.line))
                }
            })
            .when(hovers && !focused, |el| {
                el.group_hover(group.clone(), |s| s.bg(t.focus))
            })
            .when(focused, |el| el.shadow(vec![ring(t.focus, FOCUS.width)]));
        let grip = self.grip.then(|| {
            let [thick, long] = m.grip;
            let key = format!("{group}-grip");
            let grip = div()
                .debug_selector(move || key)
                .absolute()
                .rounded_full()
                .bg(t.surface)
                .border_1()
                .border_color(ink)
                .when(hovers, |el| {
                    el.group_hover(group.clone(), |s| s.border_color(t.focus))
                })
                .map(|el| {
                    if vertical {
                        el.w(px(long)).h(px(thick))
                    } else {
                        el.w(px(thick)).h(px(long))
                    }
                });
            restyle(grip, &self.grip_style)
        });
        let start = px(edge + (m.line - m.hit) / 2.);
        let handle = div()
            .group(group)
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .map(|el| {
                if vertical {
                    el.flex_col().left_0().top(start).w_full().h(px(m.hit))
                } else if self.options.rtl {
                    el.top_0().right(start).h_full().w(px(m.hit))
                } else {
                    el.top_0().left(start).h_full().w(px(m.hit))
                }
            })
            .child(restyle(line, &self.divider_style))
            .children(grip);
        model.handle(handle, at, &self.change)
    }
}
