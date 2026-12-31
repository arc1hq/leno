// SPDX-License-Identifier: MIT-0

//! A modal panel that slides in from an edge of the window. Store a
//! [`Popup::dialog`] in the view.

use gpui::{
    App, ClickEvent, Div, SharedString, StyleRefinement, Window, div, prelude::*, px, relative,
};
use leno_gpui::panels::Surface;
pub use leno_gpui::{Side, panels::Popup};

use super::{
    panel::Panel,
    popup::elevated,
    style::{Theme, restyle},
    theme::{Density, SHADOW, SPACE},
};

/// The trigger, title, description, content and actions of one drawer. A drag
/// on the handle or the title moves it, and closes it past half way or on a
/// flick.
#[must_use]
pub struct Drawer {
    panel: Panel,
    side: Side,
    style: StyleRefinement,
}

impl Drawer {
    pub fn new(
        theme: Theme,
        trigger: impl Into<SharedString>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        close: impl Into<SharedString>,
    ) -> Self {
        Self {
            panel: Panel::new(theme, trigger, title, description, close),
            side: Side::default(),
            style: StyleRefinement::default(),
        }
    }

    /// The edge to slide from. The default is the bottom.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.panel = self.panel.density(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Disable the trigger. An open drawer can still close.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.panel = self.panel.disabled(disabled);
        self
    }

    /// Place a decorative glyph before the trigger label.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.panel = self.panel.leading(element);
        self
    }

    /// Display an icon beside the title.
    pub fn media(mut self, element: impl IntoElement) -> Self {
        self.panel = self.panel.media(element);
        self
    }

    /// Add an element below the description. It scrolls when it does not fit.
    pub fn content(mut self, element: impl IntoElement) -> Self {
        self.panel = self.panel.content(element);
        self
    }

    /// Add a second action. It runs after the drawer closes.
    pub fn confirm(
        mut self,
        label: impl Into<SharedString>,
        confirm: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.panel = self.panel.confirm(label, confirm);
        self
    }

    /// Restyle the panel, such as its width.
    pub fn style_panel(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.style = style(self.style);
        self
    }

    /// Bind the trigger and the drawer together.
    pub fn build(self, popup: &Popup, window: &mut Window, cx: &mut App) -> Div {
        let (side, style) = (self.side, self.style);
        self.panel.bind(
            popup,
            move |panel, popup, window| surface(panel, side, &style, popup, window),
            window,
            cx,
        )
    }
}

fn surface(
    mut panel: Panel,
    side: Side,
    style: &StyleRefinement,
    popup: &Popup,
    window: &Window,
) -> Surface {
    let t = panel.theme;
    let m = t.metrics.drawer;
    let viewport = window.viewport_size();
    let upright = matches!(side, Side::Left | Side::Right);
    // More of the drawer, for a drag away from the edge.
    let bleed = div().absolute().bg(t.surface);
    let (corner, square) = (px(t.radii.xl), px(0.));
    let body = elevated(
        div().id(popup.id()),
        &t,
        SHADOW.modal_near,
        SHADOW.modal_far,
    )
    .debug_selector(|| popup.id().to_string())
    .relative()
    .flex()
    .flex_col()
    .flex_none()
    .rounded(square)
    .aria_label(panel.title.clone())
    .aria_description(panel.description.clone());
    let body = match side {
        Side::Bottom => body
            .rounded_t(corner)
            .child(bleed.top(relative(1.)).left_0().right_0().h(px(m.room))),
        Side::Top => body
            .rounded_b(corner)
            .child(bleed.bottom(relative(1.)).left_0().right_0().h(px(m.room))),
        Side::Left => body
            .rounded_r(corner)
            .child(bleed.right(relative(1.)).top_0().bottom_0().w(px(m.room))),
        Side::Right => body
            .rounded_l(corner)
            .child(bleed.left(relative(1.)).top_0().bottom_0().w(px(m.room))),
    };
    let body = if upright {
        body.h_full().w(px(m.width).min(viewport.width * m.share))
    } else {
        // A window too short for the room above still shows half the drawer.
        let height = (viewport.height - px(m.room)).max(viewport.height / 2.);
        body.w_full().max_h(height)
    };
    let body = restyle(body, style);
    let [width, height] = m.handle;
    let handle = |id: &'static str| {
        let bar = div()
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .bg(t.pressed);
        let grip = div()
            .id(id)
            .debug_selector(|| format!("{}-handle", popup.id()))
            .flex()
            .flex_none()
            .w_full()
            .justify_center()
            .cursor_grab()
            .child(bar);
        popup.drag_area(grip)
    };
    let description = panel.describe();
    let header = div()
        .id("header")
        .debug_selector(|| format!("{}-header", popup.id()))
        .flex_none()
        .px(px(m.padding))
        .pt(px(m.padding))
        .child(panel.header())
        .child(description);
    let content = panel.content.take().map(|content| {
        div()
            .id(format!("{}-body", popup.id()))
            .debug_selector(|| format!("{}-body", popup.id()))
            .min_h_0()
            .overflow_y_scroll()
            .px(px(m.padding))
            .py(px(SPACE.group))
            .mb(px(-SPACE.group))
            .child(content)
    });
    let actions = panel
        .actions(popup)
        .p(px(m.padding))
        .when(upright, Styled::mt_auto);
    let body = body
        .when(side == Side::Bottom, |el| {
            el.child(handle("handle").pt(px(SPACE.stack)))
        })
        .child(popup.drag_area(header))
        .children(content)
        .child(actions)
        .when(side == Side::Top, |el| {
            el.child(handle("handle").pb(px(SPACE.stack)))
        });
    Surface::new(body)
        .edge(side)
        .backdrop(div().bg(t.scrim))
        .motion(
            m.enter.seconds * t.motion_scale(),
            m.exit.seconds * t.motion_scale(),
        )
}
