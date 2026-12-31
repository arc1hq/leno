// SPDX-License-Identifier: MIT-0

//! A titled panel that opens and closes.

use super::icons;
use super::style::{Part, Theme, feedback, label, restyle, spring};
use super::theme::DISABLED;
use leno_rune::{Status, disclosure};
use rune::{El, SpringPair, Transition, Tx, col, icon, row};

/// The part of a closing panel's motion that fades. The rest stays solid.
const FADE: f32 = 0.01;

/// A row that shows and hides the content below it.
#[must_use]
pub struct Collapsible<'a> {
    row: Row<'a>,
    title: &'a str,
    open: bool,
    disabled: bool,
}

impl<'a> Collapsible<'a> {
    pub fn new(theme: Theme, title: &'a str, open: bool) -> Self {
        Self {
            row: Row {
                theme,
                level: None,
                trigger_style: None,
                panel_style: None,
            },
            title,
            open,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle the row that opens the panel.
    pub fn style_trigger(mut self, style: Part<'a>) -> Self {
        self.row.trigger_style = Some(style);
        self
    }

    /// Restyle the box around the content.
    pub fn style_panel(mut self, style: Part<'a>) -> Self {
        self.row.panel_style = Some(style);
        self
    }

    /// The handler receives the proposed state. Keep it and rebuild to open or close.
    pub fn build<S: 'static>(
        self,
        key: &str,
        content: El,
        on_change: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let status = if self.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        self.row
            .build(key, self.title, self.open, status, content, on_change)
    }
}

/// The row and panel that collapsibles and accordions share.
pub(crate) struct Row<'a> {
    pub theme: Theme,
    /// Wrap the trigger in a heading of this level.
    pub level: Option<u8>,
    pub trigger_style: Option<Part<'a>>,
    pub panel_style: Option<Part<'a>>,
}

impl Row<'_> {
    pub fn build<S: 'static>(
        &self,
        key: &str,
        title: &str,
        open: bool,
        status: Status,
        content: El,
        on_change: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> El {
        let slide = spring(
            self.theme.metrics.disclosure.slide,
            self.theme.motion_scale(),
        );
        let trigger = restyle(self.trigger(title, open, status), self.trigger_style);
        let mut trigger = disclosure::trigger(trigger, key, open, status, on_change);
        if let Some(level) = self.level {
            trigger = row()
                .w_full()
                .role("heading")
                .level(level.into())
                .label(title)
                .child(trigger);
        }
        let mut region = col()
            .key(format!("{key}-region"))
            .w_full()
            .clip_y()
            .motion(slide)
            .transition(Transition::none());
        if open {
            region = region.child(self.panel(key, content));
        } else {
            region = region.h(0.0);
        }
        col().w_full().motion(slide).child(trigger).child(region)
    }

    fn trigger(&self, title: &str, open: bool, status: Status) -> El {
        let t = &self.theme;
        let m = t.metrics.disclosure;
        let turn = spring(m.turn, t.motion_scale());
        let chevron = row().h(m.title.line_height).center_y().child(
            icon(&icons::CARET_DOWN, m.icon)
                .color(t.muted)
                .group_color(t.ink)
                .icon_rotation(if open { std::f32::consts::PI } else { 0.0 })
                .motion(turn),
        );
        let face = row()
            .w_full()
            .py(m.padding)
            .gap(m.gap)
            .items_start()
            .radius(t.radii.lg)
            .label(title)
            .child(
                label(title, m.title, t.ink)
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0)
                    .a11y_hidden(),
            )
            .child(chevron.a11y_hidden());
        let face = feedback(face, *t, status, false);
        if status == Status::Enabled {
            face.hover_group_pointer().hover_tracks_bounds()
        } else {
            face.opacity(DISABLED)
        }
    }

    /// Content shows whole while the region uncovers it, and leaving content stays
    /// until the region has covered it.
    fn panel(&self, key: &str, content: El) -> El {
        let m = self.theme.metrics.disclosure;
        let panel = col().w_full().pb(m.padding).child(content);
        let panel = disclosure::panel(restyle(panel, self.panel_style), key);
        let scale = self.theme.motion_scale();
        if scale == 0.0 {
            return panel.instant_changes().transition(Transition::none());
        }
        let springs = SpringPair::new(rune::Spring::NONE, spring(m.slide, scale));
        panel
            .instant_entrances()
            .transition(Transition::identity().springs(springs).fade_last(FADE))
    }
}
