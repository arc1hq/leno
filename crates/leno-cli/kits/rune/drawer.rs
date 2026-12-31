// SPDX-License-Identifier: MIT-0

//! A dialog that slides in from an edge of the window. Dragging its handle or
//! heading toward that edge closes it. Store one [`Model`] per drawer.

use super::button::{ButtonKind, trigger_row};
use super::controls::Controls;
use super::popup::{RING, description, elevated};
use super::style::{Part, Theme, label, restyle, spring, transition};
use super::theme::{Density, SHADOW, SPACE, TYPE};
use rune::{Cursor, Edge, El, ScrollSpec, Transition, col, el, row};

pub use leno_rune::drawer::{Drawer as Model, Side};

/// How far the surface reaches past the window's edge, for a drag away from it.
const BLEED: f32 = 48.0;

/// Create the model of a [`Drawer`], initially focused on close.
pub fn model(id: impl Into<String>) -> Model {
    let model = Model::new(id);
    let close = format!("{}-close", model.id());
    model.initial_focus(close)
}

/// A trigger and the labelled, described drawer it opens. Escape and a press
/// on the scrim close it too, and focus returns to the trigger.
#[must_use]
pub struct Drawer<'a> {
    theme: Theme,
    trigger: &'a str,
    title: &'a str,
    description: &'a str,
    close: &'a str,
    side: Side,
    disabled: bool,
    leading: Option<El>,
    content: Option<El>,
    actions: Vec<El>,
    panel: Option<Part<'a>>,
    surface: Option<Part<'a>>,
    handle: Option<Part<'a>>,
}

impl<'a> Drawer<'a> {
    /// Supply the trigger, heading, body text and close label.
    pub fn new(
        theme: Theme,
        trigger: &'a str,
        title: &'a str,
        description: &'a str,
        close: &'a str,
    ) -> Self {
        Self {
            theme,
            trigger,
            title,
            description,
            close,
            side: Side::Bottom,
            disabled: false,
            leading: None,
            content: None,
            actions: Vec::new(),
            panel: None,
            surface: None,
            handle: None,
        }
    }

    /// The edge it slides from. The left and right stay put in right-to-left layouts.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Use compact trigger and action buttons.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for the trigger and actions.
    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    /// Disable the trigger. An already open drawer can still be dismissed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Place a glyph before the trigger label.
    pub fn leading(mut self, glyph: El) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Insert application content below the heading. It scrolls when the window is short.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    /// Add a button after the close button.
    pub fn action(mut self, button: El) -> Self {
        self.actions.push(button);
        self
    }

    /// Restyle the panel's size and spacing.
    pub fn style_panel(mut self, style: Part<'a>) -> Self {
        self.panel = Some(style);
        self
    }

    /// Restyle the fill, corners and shadow behind the content.
    pub fn style_surface(mut self, style: Part<'a>) -> Self {
        self.surface = Some(style);
        self
    }

    /// Restyle the grab handle of a top or bottom drawer.
    pub fn style_handle(mut self, style: Part<'a>) -> Self {
        self.handle = Some(style);
        self
    }

    fn upright(&self) -> bool {
        matches!(self.side, Side::Top | Side::Bottom)
    }

    pub fn build<S: 'static>(
        mut self,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let mut button = trigger_row(&t, self.disabled);
        if let Some(glyph) = self.leading.take() {
            button = button.child(glyph);
        }
        let button = button
            .label(self.trigger)
            .child(label(self.trigger, t.control().font, t.ink).a11y_hidden());
        let root = col().child(model.trigger(button, bind.clone()));
        if !model.is_open() {
            return root;
        }
        let m = t.metrics.drawer;
        let scale = t.motion_scale();
        let back = spring(m.enter, scale);
        let scrim = el().fill(t.scrim).live_opacity(model.shade().smooth(back));
        let fade = transition(Transition::opacity(), m.enter, m.exit, scale);
        let motion = transition(self.travel(), m.enter, m.exit, scale);
        let clear = if self.upright() { m.room } else { 0.0 };
        let side = self.side;
        let panel = self
            .panel(model, bind.clone())
            .live_offset(model.offset().smooth(back));
        root.child(model.backdrop(scrim, fade)).child(model.surface(
            panel,
            (side, clear),
            motion,
            bind,
        ))
    }

    fn travel(&self) -> Transition {
        let across = |x| {
            let mut slide = Transition::move_edge(Edge::Bottom);
            slide.insertion.offset_fraction = rune::Vec2::new(x, 0.0);
            slide.removal.offset_fraction = rune::Vec2::new(x, 0.0);
            slide
        };
        match self.side {
            Side::Top => Transition::move_edge(Edge::Top),
            Side::Bottom => Transition::move_edge(Edge::Bottom),
            Side::Left => across(-1.0),
            Side::Right => across(1.0),
        }
        .fade_last(0.01)
    }

    /// Behind the content, so that its corners stay physical in either direction.
    fn ground(&self) -> El {
        let r = self.theme.radii.xl;
        let corners = match self.side {
            Side::Top => [0.0, 0.0, r, r],
            Side::Bottom => [r, r, 0.0, 0.0],
            Side::Left => [0.0, r, r, 0.0],
            Side::Right => [r, 0.0, 0.0, r],
        };
        let past = |edge: Side| match (edge == self.side, opposite(edge) == self.side) {
            (true, _) => Some(-BLEED),
            (_, true) => None,
            (false, false) => Some(0.0),
        };
        let bleed = el()
            .pin(
                past(Side::Left),
                past(Side::Top),
                past(Side::Right),
                past(Side::Bottom),
            )
            .fill(self.theme.surface);
        let bleed = if self.upright() {
            bleed.h(BLEED)
        } else {
            bleed.w(BLEED)
        };
        let ground = elevated(&self.theme, SHADOW.modal_near, SHADOW.modal_far);
        restyle(ground.corners(corners), self.surface)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .dir(rune::Direction::Ltr)
            .a11y_hidden()
            .child(bleed)
    }

    fn grip(&self) -> El {
        let [w, h] = self.theme.metrics.drawer.handle;
        let pill = el().size(w, h).radius(h / 2.0).fill(self.theme.pressed);
        let strip = row()
            .w_full()
            .h(h * 3.0)
            .justify_center()
            .cursor(Cursor::Grab)
            .a11y_hidden();
        match self.side {
            Side::Bottom => strip.items_end(),
            Side::Top | Side::Left | Side::Right => strip.items_start(),
        }
        .child(restyle(pill, self.handle))
    }

    fn panel<S: 'static>(
        &mut self,
        model: &Model,
        bind: impl Fn(&mut S) -> &mut Model + Clone + 'static,
    ) -> El {
        let t = self.theme;
        let m = t.metrics.drawer;
        let id = model.id();
        let popup = model.popup();
        let title = label(self.title, TYPE.title, t.ink)
            .level(2)
            .min_w(0.0)
            .wrap();
        let room = t.metrics.panel.dialog_width;
        let header = col()
            .key(format!("{id}-header"))
            .w_full()
            .px(m.padding)
            .pt(m.padding)
            .pb(SPACE.group - RING)
            .gap(t.metrics.panel.description_gap)
            .child(popup.title(title).w_full())
            .child(popup.description(description(self.description, &t, room)));
        let header = model.grab(header, self.side, bind.clone());
        let mut body = col()
            .key(format!("{id}-body"))
            .w_full()
            .min_h(0.0)
            .shrink()
            .px(m.padding)
            .py(RING)
            .scroll(ScrollSpec::default());
        if !self.upright() {
            body = body.grow(1.0);
        }
        if let Some(content) = self.content.take() {
            body = body.child(content);
        }
        let close = Controls::new(t)
            .button_face(&format!("{id}-close"), self.close, ButtonKind::Primary)
            .center()
            .min_w(t.sizes().action_width);
        let actions = row()
            .w_full()
            .flex_wrap()
            .justify_end()
            .gap(SPACE.stack)
            .padding(m.padding)
            .pt(m.padding - RING)
            .child(model.close_button(close, bind.clone()))
            .children(std::mem::take(&mut self.actions));
        let grip = self
            .upright()
            .then(|| model.grab(self.grip().key(format!("{id}-handle")), self.side, bind));
        let mut panel = col().child(self.ground());
        panel = match (self.side, grip) {
            (Side::Bottom, Some(grip)) => {
                panel.child(grip).child(header).child(body).child(actions)
            }
            (Side::Top | Side::Left | Side::Right | Side::Bottom, grip) => panel
                .child(header)
                .child(body)
                .child(actions)
                .children(grip),
        };
        if !self.upright() {
            panel = panel.w(m.width).max_w_frac(m.share);
        }
        restyle(popup.described(popup.labelled(panel)), self.panel)
    }
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}
