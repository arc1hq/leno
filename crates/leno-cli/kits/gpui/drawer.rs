// SPDX-License-Identifier: MIT-0

//! A modal panel that slides in from an edge of the window. Store a
//! [`Popup::dialog`] in the view.

use gpui::{
    App, ClickEvent, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px,
    relative,
};
use leno_gpui::panels::Surface;
pub use leno_gpui::{
    Side,
    panels::{Popup, SnapPoint, Snaps},
};

use super::{
    panel::Panel,
    popup::elevated,
    style::{Theme, halo, restyle},
    theme::{Density, SHADOW, SPACE},
};

/// The trigger, title, description, content and actions of one drawer. A drag
/// on the handle or the title moves it, and closes it past half way or on a
/// flick.
#[must_use]
pub struct Drawer {
    panel: Panel,
    side: Side,
    snaps: Option<Snaps>,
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
            snaps: None,
            style: StyleRefinement::default(),
        }
    }

    /// The edge to slide from. The default is the bottom.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Let the drawer rest at several sizes. Its handle then takes focus and
    /// resizes it with the arrow keys, and dragging the content by touch moves
    /// it once the content is at its start. [`SnapPoint::Content`] is the usual
    /// width on the left and right.
    pub fn snaps(mut self, snaps: Snaps) -> Self {
        self.snaps = Some(snaps);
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
        let (side, snaps, style) = (self.side, self.snaps, self.style);
        // The actions can be out of view at a small size.
        if snaps.is_some() && !popup.has_initial_focus() {
            popup.set_initial_focus(Some(popup.handle_focus().clone()));
        }
        self.panel.bind(
            popup,
            move |panel, popup, window| surface(panel, side, snaps, &style, popup, window),
            window,
            cx,
        )
    }
}

fn surface(
    mut panel: Panel,
    side: Side,
    snaps: Option<Snaps>,
    style: &StyleRefinement,
    popup: &Popup,
    window: &Window,
) -> Surface {
    let t = panel.theme;
    let m = t.metrics.drawer;
    let viewport = window.viewport_size();
    let upright = matches!(side, Side::Left | Side::Right);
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
    .aria_label(panel.title.clone())
    .aria_description(panel.description.clone());
    let body = attach(body, side, &t);
    let width = px(m.width).min(viewport.width * m.share);
    let snapping = snaps.is_some();
    let body = match (upright, snapping) {
        (true, false) => body.h_full().w(width),
        (false, false) => {
            // A window too short for the room above still shows half the drawer.
            let height = (viewport.height - px(m.room)).max(viewport.height / 2.);
            body.w_full().max_h(height)
        }
        (_, true) => body.size_full(),
    };
    let body = restyle(body, style).when(snapping, Styled::size_full);
    let handle = handle(&t, side, snapping, &panel.title, popup, window);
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
            .when(snapping, |el| el.track_scroll(popup.snap_scroll()))
            .px(px(m.padding))
            .py(px(SPACE.group))
            .mb(px(-SPACE.group))
            .child(content)
    });
    let actions = panel
        .actions(popup)
        .debug_selector(|| format!("{}-actions", popup.id()))
        .p(px(m.padding))
        .when(upright || snapping, Styled::mt_auto);
    let parts = |el: Stateful<Div>| {
        el.child(popup.drag_area(header))
            .children(content)
            .child(actions)
    };
    let body = if snapping {
        // What does not fit is cut off, so the handle stays in view.
        let inner = div().id("parts").flex().flex_col().flex_auto();
        let inner = parts(inner.min_w_0().min_h_0().overflow_hidden());
        match side {
            Side::Bottom => body.child(handle).child(inner),
            Side::Top => body.child(inner).child(handle),
            Side::Left => body.flex_row().child(inner).child(handle),
            Side::Right => body.flex_row().child(handle).child(inner),
        }
    } else {
        match side {
            Side::Bottom => parts(body.child(handle)),
            Side::Top => parts(body).child(handle),
            Side::Left | Side::Right => parts(body),
        }
    };
    let snaps = snaps.map(|snaps| snaps.gap(px(m.room)));
    let surface = match snaps {
        Some(snaps) if upright => Surface::new(body).snaps(snaps.content(width)),
        Some(snaps) => Surface::new(body).snaps(snaps),
        None => Surface::new(body),
    };
    surface.edge(side).backdrop(div().bg(t.scrim)).motion(
        m.enter.seconds * t.motion_scale(),
        m.exit.seconds * t.motion_scale(),
    )
}

/// Round the corners away from the edge.
fn attach(body: Stateful<Div>, side: Side, t: &Theme) -> Stateful<Div> {
    let room = px(t.metrics.drawer.room);
    let corner = px(t.radii.xl);
    // More of the drawer, for a drag away from the edge.
    let bleed = div().absolute().bg(t.surface);
    let body = body.rounded(px(0.));
    match side {
        Side::Bottom => body
            .rounded_t(corner)
            .child(bleed.top(relative(1.)).left_0().right_0().h(room)),
        Side::Top => body
            .rounded_b(corner)
            .child(bleed.bottom(relative(1.)).left_0().right_0().h(room)),
        Side::Left => body
            .rounded_r(corner)
            .child(bleed.right(relative(1.)).top_0().bottom_0().w(room)),
        Side::Right => body
            .rounded_l(corner)
            .child(bleed.left(relative(1.)).top_0().bottom_0().w(room)),
    }
}

/// The bar that says the drawer can be dragged. With snap points it is a control.
fn handle(
    t: &Theme,
    side: Side,
    snapping: bool,
    name: &SharedString,
    popup: &Popup,
    window: &Window,
) -> Stateful<Div> {
    let [long, thick] = t.metrics.drawer.handle;
    let focused =
        popup.handle_focus().is_focused(window) && window.last_input_was_keyboard() && snapping;
    let upright = matches!(side, Side::Left | Side::Right);
    let bar = div()
        .relative()
        .map(|el| {
            if upright {
                el.w(px(thick)).h(px(long))
            } else {
                el.w(px(long)).h(px(thick))
            }
        })
        .rounded_full()
        .bg(t.pressed)
        .when(focused, |el| el.child(halo(t, thick)));
    let grip = div()
        .id("handle")
        .debug_selector(|| format!("{}-handle", popup.id()))
        .flex()
        .flex_none()
        .justify_center()
        .cursor_grab()
        .child(bar);
    let grip = match side {
        Side::Bottom => grip.w_full().pt(px(SPACE.stack)),
        Side::Top => grip.w_full().pb(px(SPACE.stack)),
        Side::Left => grip.h_full().items_center().pr(px(SPACE.stack)),
        Side::Right => grip.h_full().items_center().pl(px(SPACE.stack)),
    };
    if snapping {
        popup.snap_handle(grip.aria_label(name.clone()))
    } else {
        popup.drag_area(grip)
    }
}
