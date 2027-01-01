// SPDX-License-Identifier: MIT-0

//! A dialog that slides in from an edge of the window. Dragging its handle or
//! heading toward that edge closes it. Store one [`Model`] per drawer.

use super::button::{ButtonKind, trigger_row};
use super::controls::Controls;
use super::popup::{RING, description, elevated};
use super::style::{Part, Theme, label, restyle, spring, transition};
use super::theme::{Density, FOCUS, SHADOW, SPACE, TYPE};
use rune::{Cursor, Edge, El, ScrollSpec, Transition, col, el, row};

pub use leno_rune::drawer::{Drawer as Model, Side, SnapPoint, Snaps};

/// How far the surface reaches past the window's edge, for a drag away from it.
const BLEED: f32 = 48.0;

/// Create the model of a [`Drawer`], initially focused on close, or on the
/// handle with [`Drawer::snaps`].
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
    snaps: Option<Snaps>,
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
            snaps: None,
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

    /// Let the drawer rest at several sizes. Its handle then takes focus and
    /// resizes it with the arrow keys, and dragging the content by touch moves
    /// it once the content is at its start. [`SnapPoint::Content`] is the usual
    /// width on the left and right.
    pub fn snaps(mut self, snaps: Snaps) -> Self {
        self.snaps = Some(snaps);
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

    /// Restyle the grab handle of a drawer at the top or bottom or with snap points.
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
        let m = t.metrics.drawer;
        let snapping = self.snaps.is_some();
        let snaps = self.snaps.take().map(|snaps| {
            let snaps = snaps.gap(m.room);
            if self.upright() {
                snaps
            } else {
                snaps.content(m.width)
            }
        });
        model.set_snaps(self.side, snaps);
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
        let scale = t.motion_scale();
        let back = spring(m.enter, scale);
        let scrim = el().fill(t.scrim).live_opacity(model.shade().smooth(back));
        let fade = transition(Transition::opacity(), m.enter, m.exit, scale);
        let motion = transition(self.travel(), m.enter, m.exit, scale);
        let clear = if self.upright() { m.room } else { 0.0 };
        let side = self.side;
        let panel = self
            .panel(model, snapping, bind.clone())
            .live_offset(model.offset().smooth(back));
        let panel = match (snapping, self.upright()) {
            (false, _) => panel,
            (true, true) => panel.live_height(model.size().smooth(back)),
            (true, false) => panel.live_width(model.size().smooth(back)),
        };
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

    /// The strip that takes the pointer. The bar in it shows the focus of `handle`.
    fn grip(&self, handle: Option<&str>) -> El {
        let [long, thick] = self.theme.metrics.drawer.handle;
        let pill = el().radius(thick / 2.0).fill(self.theme.pressed);
        let strip = if self.upright() {
            row().w_full().h(thick * 3.0).justify_center()
        } else {
            row().h_full().w(thick * 3.0).items_center()
        };
        let pill = if self.upright() {
            pill.size(long, thick)
        } else {
            pill.size(thick, long)
        };
        let pill = match handle {
            Some(key) => pill.focus_ring_for(key, FOCUS.width, FOCUS.offset, self.theme.focus),
            None => pill,
        };
        match self.side {
            Side::Bottom => strip.items_end(),
            Side::Top => strip.items_start(),
            Side::Left => strip.justify_start(),
            Side::Right => strip.justify_end(),
        }
        .dir(rune::Direction::Ltr)
        .cursor(Cursor::Grab)
        .child(restyle(pill, self.handle))
    }

    fn panel<S: 'static>(
        &mut self,
        model: &Model,
        snapping: bool,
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
        let mut body = col().key(format!("{id}-body")).w_full().min_h(0.0).shrink();
        if snapping || !self.upright() {
            body = body.grow(1.0);
        }
        body = if snapping {
            // It measures the content, also while less of it shows.
            let content = col().w_full().px(m.padding).py(RING);
            let content = content.children(self.content.take());
            // Rune warns about a scroll area that a small drawer leaves no room.
            let body = body.min_h(1.0);
            let content = model.snap_part(content, format!("{id}-content"), bind.clone());
            model.snap_scroll(body.child(content))
        } else {
            body.px(m.padding)
                .py(RING)
                .scroll(ScrollSpec::default())
                .children(self.content.take())
        };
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
        let panel = if snapping {
            let header = model.snap_part(header, format!("{id}-header"), bind.clone());
            let actions = model.snap_part(actions, format!("{id}-actions"), bind.clone());
            let grip = self.grip(Some(&model.handle_id())).label(self.title);
            let grip = model.snap_handle(grip, bind.clone()).no_focus_ring();
            self.snapping(model, (grip, header, body, actions), bind)
        } else {
            let grip = self.upright().then(|| {
                let grip = self.grip(None).a11y_hidden().key(format!("{id}-handle"));
                model.grab(grip, self.side, bind)
            });
            let panel = col().child(self.ground());
            match (self.side, grip) {
                (Side::Bottom, Some(grip)) => {
                    panel.child(grip).child(header).child(body).child(actions)
                }
                (Side::Top | Side::Left | Side::Right | Side::Bottom, grip) => panel
                    .child(header)
                    .child(body)
                    .child(actions)
                    .children(grip),
            }
        };
        let panel = if self.upright() || snapping {
            panel
        } else {
            panel.w(m.width).max_w_frac(m.share)
        };
        restyle(popup.described(popup.labelled(panel)), self.panel)
    }

    /// Cuts off what does not fit, so that the handle stays in view.
    fn snapping<S: 'static>(
        &self,
        model: &Model,
        (grip, header, body, actions): (El, El, El, El),
        bind: impl Fn(&mut S) -> &mut Model + 'static,
    ) -> El {
        let rest = col()
            .key(format!("{}-parts", model.id()))
            .grow(1.0)
            .shrink()
            .min_h(0.0)
            .min_w(0.0)
            .clip_rounded(0.0)
            .child(header)
            .child(body)
            .child(actions);
        if self.upright() {
            let panel = col().child(self.ground());
            let grip = col().w_full().child(grip);
            let grip = model.snap_part(grip, format!("{}-grip", model.id()), bind);
            let rest = rest.w_full();
            return if self.side == Side::Top {
                panel.child(rest).child(grip)
            } else {
                panel.child(grip).child(rest)
            };
        }
        // The sides are physical, and the text keeps its direction.
        let (rest, grip) = (rest.h_full().unmirrored(), grip.unmirrored());
        let panel = row().child(self.ground());
        if self.side == Side::Left {
            panel.child(rest).child(grip)
        } else {
            panel.child(grip).child(rest)
        }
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
