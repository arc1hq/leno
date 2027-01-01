// SPDX-License-Identifier: MIT-0

//! An infinite surface for node editors and whiteboards. People pan and zoom
//! it, arrange its items, and link them.

use std::rc::Rc;

use gpui::{
    App, Bounds, ClickEvent, Div, Hsla, PathBuilder, Pixels, SharedString, Stateful,
    StyleRefinement, Window, canvas, div, fill, point, prelude::*, px, size,
};
pub use leno_gpui::canvas::{
    Canvas as Model, Change, End, Fit, Grid, Item, Limits, Mode, Options, Padding, Port, Side, Zoom,
};
use leno_gpui::{
    canvas::{Curve, Handle, Handler, Joins, PortRole},
    choices::{self, Status},
    toolbar::{Item as Stop, Stops, Toolbar},
};

use super::{
    button::ButtonKind,
    controls::Controls,
    icons::{CORNERS_OUT, Icon, MINUS, PLUS},
    popup::surface,
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, FOCUS, SPACE, TYPE, inner_radius},
};

/// What the surface shows behind its items.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Background {
    #[default]
    Dots,
    Plain,
}

/// A surface that holds items at canvas coordinates.
///
/// It fills the element that `build` returns. Give that a size, or let its
/// parent.
#[must_use]
pub struct Canvas<'a> {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    background: Background,
    options: Options,
    controls: bool,
    rtl: bool,
    items: &'a [Item],
    links: &'a [(End, End)],
    joins: Joins,
    change: Handler,
    item_style: StyleRefinement,
}

impl<'a> Canvas<'a> {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            background: Background::Dots,
            options: Options::default(),
            controls: true,
            rtl: false,
            items: &[],
            links: &[],
            joins: Rc::new(|from, to| from.item != to.item),
            change: Rc::new(|_, _, _| false),
            item_style: StyleRefinement::default(),
        }
    }

    pub fn background(mut self, background: Background) -> Self {
        self.background = background;
        self
    }

    /// Set the grid, the guides, the bounds, or make it read-only.
    pub fn options(mut self, options: Options) -> Self {
        self.options = options;
        self
    }

    /// Show or hide the zoom buttons. The keys work either way.
    pub fn controls(mut self, controls: bool) -> Self {
        self.controls = controls;
        self
    }

    /// Put the zoom buttons where a page that reads from the right starts.
    /// Canvas coordinates stay the same.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The items from back to front.
    pub fn items(mut self, items: &'a [Item]) -> Self {
        self.items = items;
        self
    }

    /// Draw a curve between each pair of ports.
    pub fn links(mut self, links: &'a [(End, End)]) -> Self {
        self.links = links;
        self
    }

    /// Whether a link may go from the first port, where people start it, to the
    /// second. By default, any two items link.
    pub fn joins(mut self, joins: impl Fn(&End, &End) -> bool + 'static) -> Self {
        self.joins = Rc::new(joins);
        self
    }

    /// Apply a change to your items and links and return `true`, or return
    /// `false` to refuse it. A new selection and view already show.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&Change, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.change = Rc::new(on_change);
        self
    }

    /// Restyle the card of each item.
    pub fn style_item(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.item_style = style(self.item_style);
        self
    }

    /// `content` draws an item that is in view. GPUI does not scale elements, so
    /// multiply your own sizes by the zoom it receives. Text that sets no size
    /// follows by itself.
    pub fn build<E: IntoElement>(
        self,
        model: &Model,
        mut content: impl FnMut(&Item, f32, &mut Window, &mut App) -> E,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = &self.theme;
        model.layout(self.items, &self.joins, self.options);
        let key = self.key.clone();
        let base = div()
            .id("surface")
            .debug_selector(move || format!("{key}-surface"))
            .size_full()
            .bg(t.bg);
        let base = model.bind(base, self.name.clone(), &self.change, window, cx);
        let zoom = model.view().transform().zoom;
        let shown = model.view().visible(self.items);
        let mut items = Vec::with_capacity(shown.len());
        for item in shown {
            let inner = content(item, zoom, window, cx);
            let card = self.card(model, item, zoom).child(inner);
            let body = div()
                .size_full()
                .child(card)
                .children(self.ports(model, item, zoom));
            items.push(model.item(item, body, &self.change, window, cx));
        }
        let base = base
            .child(self.backdrop(model))
            .children(items)
            .children(self.overlay(model, window));
        let key = self.key.clone();
        div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(base)
            .children(self.hint(model))
            .when(self.controls, |el| {
                el.child(self.zoom_controls(model, window, cx))
            })
    }

    fn card(&self, model: &Model, item: &Item, zoom: f32) -> Div {
        let t = &self.theme;
        let mut font = TYPE.body;
        font.size *= zoom;
        font.line_height *= zoom;
        let edge = if model.view().is_selected(&item.key) {
            t.accent
        } else {
            t.border
        };
        let card = typography(div(), font)
            .size_full()
            .overflow_hidden()
            .bg(t.surface)
            .text_color(t.ink)
            .rounded(px(t.radii.xl * zoom))
            .border_1()
            .border_color(edge);
        restyle(card, &self.item_style)
    }

    fn ports(&self, model: &Model, item: &Item, zoom: f32) -> Vec<Div> {
        let t = &self.theme;
        let m = t.metrics.canvas;
        let core = model.view();
        let drawing = core.wire(self.items).is_some();
        let [left, top, ..] = core.rect(item);
        let side = m.port * zoom;
        item.ports
            .iter()
            .map(|port| {
                let [x, y] = core.point(item, port);
                let role = core.role(&End::new(item.key.clone(), port.key.clone()));
                let held = matches!(role, Some(PortRole::Source | PortRole::Target));
                let name = format!("{}-{}-{}", self.key, item.key, port.key);
                div()
                    .debug_selector(move || name)
                    .absolute()
                    .left(px((x - left) * zoom - side / 2.))
                    .top(px((y - top) * zoom - side / 2.))
                    .size(px(side))
                    .rounded_full()
                    .border(px(m.link))
                    .map(|el| {
                        if held {
                            el.bg(t.accent).border_color(t.accent)
                        } else {
                            el.bg(t.surface).border_color(t.choice_edge)
                        }
                    })
                    .when(drawing && role.is_none(), |el| el.opacity(DISABLED))
            })
            .collect()
    }

    /// The dots and the links, under the items.
    fn backdrop(&self, model: &Model) -> impl IntoElement + use<> {
        let t = self.theme;
        let m = t.metrics.canvas;
        let core = model.view();
        let dots = (self.background == Background::Dots).then(|| core.dots(m.step));
        let find = |end: &End| {
            let item = self.items.iter().find(|item| item.key == end.item)?;
            let port = item.ports.iter().find(|port| port.key == end.port)?;
            Some((item, port))
        };
        let curves: Vec<Curve> = self
            .links
            .iter()
            .filter_map(|(from, to)| Some(core.curve(find(from)?, find(to)?)))
            .filter(|curve| core.sees(curve.bounds()))
            .map(|curve| curve.map(|at| core.place(at)))
            .collect();
        layer(move |bounds, window| {
            if let Some((gap, first)) = dots {
                speckle(bounds, gap, first, m.dot, t.border, window);
            }
            for curve in &curves {
                stroke(bounds, curve, m.link, t.choice_edge, window);
            }
        })
    }

    /// What lies on top of every item.
    fn overlay(&self, model: &Model, window: &Window) -> Vec<Div> {
        let t = self.theme;
        let sizes = t.metrics.canvas;
        let core = model.view();
        let mut parts = Vec::new();
        // First, so that the handles and lines stay whole.
        if model.is_focus_visible(window) {
            let key = core.current();
            let item = self.items.iter().find(|item| Some(&item.key) == key);
            let name = format!("{}-focus", self.key);
            let ring = div().debug_selector(move || name);
            parts.push(if let Some(item) = item {
                let radius = t.radii.xl * core.transform().zoom;
                // The ports again, as the ring runs across them.
                let idle = core.wire(self.items).is_none();
                let above = idle.then(|| self.ports(model, item, core.transform().zoom));
                place(ring, core.frame(core.rect(item)))
                    .child(halo(&t, radius))
                    .children(above.into_iter().flatten())
            } else {
                ring.absolute()
                    .inset_0()
                    .border(px(FOCUS.width))
                    .border_color(t.focus)
            });
        }
        let wire = core
            .wire(self.items)
            .map(|(curve, _)| curve.map(|at| core.place(at)));
        let guides: Vec<_> = core
            .guides()
            .iter()
            .map(|ends| ends.map(|at| core.place(at)))
            .collect();
        if wire.is_some() || !guides.is_empty() {
            let name = format!("{}-lines", self.key);
            let lines = layer(move |bounds, window| {
                if let Some(curve) = &wire {
                    stroke(bounds, curve, sizes.link, t.accent, window);
                }
                for [[x, y], [right, bottom]] in &guides {
                    let origin = bounds.origin + point(px(*x), px(*y));
                    let extent = size(px((right - x).max(1.)), px((bottom - y).max(1.)));
                    window.paint_quad(fill(Bounds::new(origin, extent), t.accent));
                }
            });
            parts.push(
                div()
                    .debug_selector(move || name)
                    .absolute()
                    .inset_0()
                    .child(lines),
            );
        }
        if let Some(item) = core.resizing(self.items) {
            let frame = core.frame(core.rect(item));
            let busy = core.mode() == Some(Mode::Resize);
            let corners = [
                Handle::NorthWest,
                Handle::NorthEast,
                Handle::SouthWest,
                Handle::SouthEast,
            ];
            parts.extend(corners.map(|handle| {
                let [left, top] = handle.point(frame);
                div()
                    .absolute()
                    .left(px(left - sizes.handle / 2.))
                    .top(px(top - sizes.handle / 2.))
                    .size(px(sizes.handle))
                    .rounded(px(t.radii.xs))
                    .bg(if busy { t.accent } else { t.surface })
                    .border_1()
                    .border_color(t.accent)
            }));
        }
        if let Some(rect) = core.lasso() {
            let name = format!("{}-lasso", self.key);
            let lasso = place(div(), rect).debug_selector(move || name);
            parts.push(lasso.bg(t.hover).border_1().border_color(t.accent));
        }
        parts
    }

    /// What the keys do in the current mode. The model announces it too.
    fn hint(&self, model: &Model) -> Option<Div> {
        let t = &self.theme;
        let words = words(model.view().mode()?);
        let key = self.key.clone();
        let pill = surface(typography(div(), TYPE.small), t)
            .debug_selector(move || format!("{key}-hint"))
            .text_color(t.muted)
            .px(px(t.metrics.tooltip.padding_x))
            .py(px(t.metrics.tooltip.padding_y))
            .child(words);
        Some(
            div()
                .absolute()
                .top(px(t.metrics.canvas.inset))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(pill),
        )
    }

    fn zoom_controls(&self, model: &Model, window: &mut Window, cx: &mut App) -> Div {
        let t = &self.theme;
        let m = t.metrics.toolbar;
        let key = format!("{}-zoom", self.key);
        let part = |name: &str| SharedString::from(format!("{key}-{name}"));
        let [out, actual, closer, fit] = ["out", "actual", "in", "fit"].map(part);
        let stop = |key: &SharedString| Stop {
            key: key.clone(),
            enabled: true,
        };
        let stops = [&out, &actual, &closer, &fit].map(stop);
        let stops = Toolbar::new(key.clone())
            .rtl(self.rtl)
            .stops(&stops, window, cx);
        let percent = SharedString::from(format!("{}%", model.view().percent()));
        let digits = div()
            // As wide as the longest percentage, so the buttons stay in place.
            .min_w(px(t.control().font.size * 3.))
            .flex()
            .justify_center()
            .child(percent.clone());
        let glyph = |icon: &'static Icon| icon.draw(t.control().icon, t.ink);
        let reset = SharedString::from(format!("{percent}, zoom to 100%"));
        let buttons = [
            self.zoom_button(model, &stops, (0, Zoom::Out), (out, "Zoom out".into()))
                .child(glyph(&MINUS)),
            self.zoom_button(model, &stops, (1, Zoom::Actual), (actual, reset))
                .child(digits),
            self.zoom_button(model, &stops, (2, Zoom::In), (closer, "Zoom in".into()))
                .child(glyph(&PLUS)),
            self.zoom_button(model, &stops, (3, Zoom::Fit), (fit, "Zoom to fit".into()))
                .child(glyph(&CORNERS_OUT)),
        ];
        let name = key.clone();
        let bar = surface(div(), t)
            .id(SharedString::from(key))
            .debug_selector(move || name)
            .occlude()
            .flex()
            .when(self.rtl, Styled::flex_row_reverse)
            .items_center()
            .gap(px(m.gap))
            .p(px(m.inset));
        div()
            .absolute()
            .bottom(px(t.metrics.canvas.inset))
            .map(|el| {
                let inset = px(t.metrics.canvas.inset);
                if self.rtl {
                    el.right(inset)
                } else {
                    el.left(inset)
                }
            })
            .child(stops.root(bar, "Zoom").children(buttons))
    }

    fn zoom_button(
        &self,
        model: &Model,
        stops: &Stops,
        (at, zoom): (usize, Zoom),
        (key, name): (SharedString, SharedString),
    ) -> Stateful<Div> {
        let t = self.theme;
        let radius = inner_radius(t.radii.xl, t.metrics.toolbar.inset);
        let id = key.clone();
        let face = Controls::new(t)
            .compact(true)
            .button_row(key, name, ButtonKind::Ghost)
            .debug_selector(move || id.to_string())
            .flex_none()
            .px(px(SPACE.inline))
            .rounded(px(radius));
        let (model, send) = (model.clone(), self.change.clone());
        let press = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            model.zoom(zoom, &send, window, cx);
        };
        stops.bind(at, choices::button(face, Status::Enabled, press))
    }
}

fn place(part: Div, [x, y, w, h]: [f32; 4]) -> Div {
    part.absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

fn words(mode: Mode) -> &'static str {
    match mode {
        Mode::Move => "Arrow keys move. Enter keeps the place, Escape puts it back.",
        Mode::Resize => "Arrow keys resize. Enter keeps the size, Escape puts it back.",
        Mode::Link => "Arrow keys choose a port. Enter links, Escape stops.",
    }
}

fn layer(paint: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint(bounds, window),
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn speckle(
    bounds: Bounds<Pixels>,
    gap: f32,
    first: [f32; 2],
    dot: f32,
    ink: Hsla,
    window: &mut Window,
) {
    let lines = |start: f32, length: Pixels| {
        std::iter::successors(Some(start), move |at| Some(at + gap))
            .take_while(move |at| px(*at) < length)
    };
    for x in lines(first[0], bounds.size.width) {
        for y in lines(first[1], bounds.size.height) {
            let origin = bounds.origin + point(px(x - dot / 2.), px(y - dot / 2.));
            let spot = Bounds::new(origin, size(px(dot), px(dot)));
            window.paint_quad(fill(spot, ink).corner_radii(px(dot / 2.)));
        }
    }
}

fn stroke(bounds: Bounds<Pixels>, curve: &Curve, width: f32, ink: Hsla, window: &mut Window) {
    let at = |[x, y]: [f32; 2]| bounds.origin + point(px(x), px(y));
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(curve.from));
    path.cubic_bezier_to(at(curve.to), at(curve.leave), at(curve.enter));
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}
