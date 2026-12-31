// SPDX-License-Identifier: MIT-0

//! A title that shows and hides the content below it.

use gpui::{
    AnimationExt, AnyElement, App, Div, ElementId, Role, SharedString, Stateful, StyleRefinement,
    Window, div, prelude::*, px,
};
use leno_gpui::{choices::Status, disclosure::Disclosure};

use super::{
    icons,
    style::{Theme, halo, restyle, spring, typography},
    theme::DISABLED,
};

const GROUP: &str = "leno-disclosure";

/// One row and its panel, as wide as the container.
#[must_use]
pub struct Collapsible {
    row: Row,
    title: SharedString,
    open: bool,
    disabled: bool,
}

impl Collapsible {
    pub fn new(theme: Theme, title: impl Into<SharedString>, open: bool) -> Self {
        Self {
            row: Row::new(&theme),
            title: title.into(),
            open,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.row.rtl = rtl;
        self
    }

    /// Restyle the row with the title and the chevron.
    pub fn style_trigger(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row.trigger_style = style(self.row.trigger_style);
        self
    }

    /// Restyle the box around the content. It slides with the content.
    pub fn style_panel(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row.panel_style = style(self.row.panel_style);
        self
    }

    /// The handler receives the proposed state. Closed content is not mounted.
    pub fn build(
        self,
        id: impl Into<ElementId>,
        content: impl IntoElement,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let id = id.into();
        let section = Section {
            id: id.clone(),
            title: self.title,
            open: self.open,
            disabled: self.disabled,
        };
        let (trigger, panel) = self.row.draw(section, content, on_change, window, cx);
        column(id).child(trigger).children(panel)
    }
}

pub(crate) fn column(id: ElementId) -> Stateful<Div> {
    div().id(id).flex().flex_col().w_full().min_w_0()
}

/// What every row of one control has in common.
pub(crate) struct Row {
    pub theme: Theme,
    pub rtl: bool,
    pub trigger_style: StyleRefinement,
    pub panel_style: StyleRefinement,
}

pub(crate) struct Section {
    pub id: ElementId,
    pub title: SharedString,
    pub open: bool,
    pub disabled: bool,
}

impl Row {
    pub fn new(theme: &Theme) -> Self {
        Self {
            theme: *theme,
            rtl: false,
            trigger_style: StyleRefinement::default(),
            panel_style: StyleRefinement::default(),
        }
    }

    pub fn draw(
        &self,
        section: Section,
        content: impl IntoElement,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Option<AnyElement>) {
        let t = &self.theme;
        let m = t.metrics.disclosure;
        let status = if section.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        // Padding belongs to the content, or it would stay while the panel slides.
        let body = typography(div(), m.content)
            .w_full()
            .pb(px(m.padding))
            .text_color(t.ink);
        let body = restyle(body, &self.panel_style).child(content);
        let parts = Disclosure::new(section.id.clone(), section.title.clone(), section.open)
            .status(status)
            .slide(m.slide.seconds * t.motion_scale())
            .bind(
                |el, ringed| self.trigger(el, section, ringed),
                body,
                on_change,
                window,
                cx,
            );
        (parts.trigger, parts.panel)
    }

    fn trigger(&self, el: Stateful<Div>, section: Section, ringed: bool) -> Stateful<Div> {
        let t = &self.theme;
        let m = t.metrics.disclosure;
        let chevron = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(m.title.line_height))
            .text_color(t.muted)
            .when(!section.disabled, |el| {
                el.group_hover(GROUP, |s| s.text_color(t.ink))
            })
            .with_spring(
                "turn",
                spring(t, m.turn, f32::from(section.open)),
                move |el, open| el.child(icons::CARET_DOWN.turned(m.icon, open / 2.)),
            );
        let title = div()
            .flex_1()
            .min_w_0()
            .when(self.rtl, Styled::text_right)
            .child(section.title);
        let row = typography(el, m.title)
            .group(GROUP)
            .relative()
            .flex()
            .items_start()
            .when(self.rtl, Styled::flex_row_reverse)
            .w_full()
            .gap(px(m.gap))
            .py(px(m.padding))
            .text_color(t.ink)
            .when(section.disabled, |el| el.opacity(DISABLED));
        restyle(row, &self.trigger_style)
            .child(title)
            .child(chevron)
            .when(ringed, |el| el.child(halo(t, t.radii.lg)))
    }
}

/// Wrap a row's trigger in a heading, so that the rows form an outline.
pub(crate) fn heading(level: u8, title: SharedString, trigger: Stateful<Div>) -> Stateful<Div> {
    div()
        .id("heading")
        .role(Role::Heading)
        .aria_level(level.into())
        .aria_label(title)
        .w_full()
        .child(trigger)
}
