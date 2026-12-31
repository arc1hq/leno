// SPDX-License-Identifier: MIT-0

//! Panes with dividers that people drag or move with the arrow keys.

use super::style::{Part, Theme, restyle};
use super::theme::FOCUS;
use leno_rune::resizable::Area;
use rune::{El, Tx, col, el, row};

pub use leno_rune::resizable::{Event, Model, Pane};

/// Panes side by side, or stacked with [`vertical`](Self::vertical).
///
/// The panes fill the element that `build` returns. Give it a size, or let its parent.
#[must_use]
pub struct Resizable<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    vertical: bool,
    grip: bool,
    disabled: bool,
    panes: Vec<(&'a str, Pane, El)>,
    line: Option<Part<'a>>,
    grip_style: Option<Part<'a>>,
}

impl<'a> Resizable<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            vertical: false,
            grip: false,
            disabled: false,
            panes: Vec::new(),
            line: None,
            grip_style: None,
        }
    }

    /// Stack the panes.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Draw a grip on each divider.
    pub fn grip(mut self, grip: bool) -> Self {
        self.grip = grip;
        self
    }

    /// Keep the panes at their sizes. Their content stays usable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Add a pane. The divider after it takes its name.
    pub fn pane(mut self, name: &'a str, pane: Pane, content: El) -> Self {
        self.panes.push((name, pane, content));
        self
    }

    /// Restyle the dividers. A held one arrives in its darker color.
    pub fn style_divider(mut self, style: Part<'a>) -> Self {
        self.line = Some(style);
        self
    }

    pub fn style_grip(mut self, style: Part<'a>) -> Self {
        self.grip_style = Some(style);
        self
    }

    fn stack(&self) -> El {
        if self.vertical { col() } else { row() }
    }

    /// Pass each event to [`Model::on`]. It returns `true` when a new layout is worth saving.
    pub fn build<S: 'static>(
        mut self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let m = self.theme.metrics.divider;
        let panes = std::mem::take(&mut self.panes);
        let area = Area::new(
            self.key,
            panes.iter().map(|(_, pane, _)| *pane),
            self.vertical,
            m.line,
        );
        let last = panes.len().saturating_sub(1);
        let overlap = (m.hit - m.line) / 2.0;
        let strip = |size: f32| {
            if self.vertical {
                el().h(size).w_full()
            } else {
                el().w(size).h_full()
            }
        };
        let mut inner = self.stack().grow(1.0).min_w(0.0).min_h(0.0);
        for (at, (name, _, content)) in panes.into_iter().enumerate() {
            let mut pane = area.pane(col().child(content.grow(1.0)), name, at, model);
            if at > 0 && !self.disabled {
                pane = pane.child(area.handle(
                    strip(overlap).absolute(0.0, 0.0).a11y_hidden(),
                    at - 1,
                    send.clone(),
                ));
            }
            inner = inner.child(pane);
            if at < last {
                inner = inner.child(self.divider(&area, name, at, model, send.clone(), &strip));
            }
        }
        let inner = area.area(inner, send);
        self.stack()
            .w_full()
            .h_full()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .key(self.key)
            .role("group")
            .label(self.name)
            .child(inner)
    }

    fn divider<S: 'static>(
        &self,
        area: &Area,
        name: &str,
        at: usize,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
        strip: &dyn Fn(f32) -> El,
    ) -> El {
        let t = &self.theme;
        let m = t.metrics.divider;
        let key = area.divider_key(at);
        let ink = if model.dragging() == Some(at) {
            t.focus
        } else {
            t.border
        };
        let line = strip(m.line)
            .key(format!("{key}-line"))
            .fill(ink)
            .group_fill(t.focus)
            .focus_ring_for(key.clone(), FOCUS.width, 0.0, t.focus);
        let mut face = self.stack().center().child(restyle(line, self.line));
        if self.grip {
            let [thick, long] = m.grip;
            let (w, h) = if self.vertical {
                (long, thick)
            } else {
                (thick, long)
            };
            let grip = el()
                .key(format!("{key}-grip"))
                .size(w, h)
                .radius(thick / 2.0)
                .fill(t.surface)
                .border(1.0, ink)
                .group_border(t.focus);
            face = face.child(
                row()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .child(restyle(grip, self.grip_style)),
            );
        }
        let hit = strip(m.hit)
            .absolute(
                if self.vertical {
                    0.0
                } else {
                    (m.line - m.hit) / 2.0
                },
                if self.vertical {
                    (m.line - m.hit) / 2.0
                } else {
                    0.0
                },
            )
            .child(face.w_full().h_full());
        let hit = if self.disabled {
            hit.key(key).role("separator").label(name).disabled(true)
        } else {
            area.divider(hit, name, at, model, send)
        };
        strip(m.line).child(hit)
    }
}
