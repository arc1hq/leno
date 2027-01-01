// SPDX-License-Identifier: MIT-0

//! An infinite surface for node editors and whiteboards. People pan and zoom
//! it, arrange its items, and link them.

use super::button::ButtonKind;
use super::controls::Controls;
use super::icons::{CORNERS_OUT, MINUS, PLUS};
use super::popup::surface;
use super::style::{Part, Theme, label, restyle};
use super::theme::{DISABLED, FOCUS, SPACE, TYPE, inner_radius};
use leno_rune::{
    button,
    canvas::{Area, Core, Curve, Handle, PortRole},
    toolbar,
};
use rune::{Color, El, LineCap, Orientation, Path, Shape, Tx, el, icon, row};

pub use leno_rune::canvas::{
    Change, End, Event, Fit, Grid, Item, Limits, Mode, Model, Options, Padding, Port, Scene, Side,
    Zoom,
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
/// The surface fills the element that `build` returns. Give it a size, or let its parent.
#[must_use]
pub struct Canvas<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    background: Background,
    options: Options,
    controls: bool,
    items: &'a [Item],
    links: &'a [(End, End)],
    item_style: Option<Part<'a>>,
}

impl<'a> Canvas<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            background: Background::Dots,
            options: Options::default(),
            controls: true,
            items: &[],
            links: &[],
            item_style: None,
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

    /// Restyle the card of each item. A selected one arrives with its darker border.
    pub fn style_item(mut self, style: Part<'a>) -> Self {
        self.item_style = Some(style);
        self
    }

    /// `content` draws an item that is in view. Pass each event to [`Model::on`] with your
    /// items, and apply the changes that you accept.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        content: impl Fn(&Item) -> El,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = &self.theme;
        let core = model.view();
        let area = Area::new(self.key, self.name, self.options);
        let count = self.items.len();
        let place = |item: &Item| {
            let at = self.items.iter().position(|at| at.key == item.key);
            (at.map_or(1, |at| at + 1), count)
        };
        let items = core.visible(self.items).into_iter().map(|item| {
            let card = self.card(core, item).child(content(item));
            let body = el().child(card).children(self.ports(core, item, None));
            area.item(body, item, place(item), model, send.clone())
        });
        let world = area.world(el().non_scaling_strokes(true), model);
        let base = whole().fill(t.bg);
        let base = area
            .surface(base, self.items, model, send.clone())
            .child(self.backdrop(core))
            .child(world.children(items))
            .children(self.overlay(core));
        el().w_full()
            .h_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .child(base)
            .children(self.hint(core))
            .children(
                self.controls
                    .then(|| self.zoom_controls(&area, core, &send)),
            )
    }

    fn card(&self, core: &Core<String>, item: &Item) -> El {
        let t = &self.theme;
        let edge = if core.is_selected(&item.key) {
            t.accent
        } else {
            t.border
        };
        let card = whole()
            .key("card")
            .fill(t.surface)
            .border(1.0, edge)
            .clip_rounded(t.radii.xl)
            .radius(t.radii.xl);
        restyle(card, self.item_style)
    }

    /// The ports in the units of the canvas, or in points at a zoom.
    fn ports(&self, core: &Core<String>, item: &Item, zoom: Option<f32>) -> Vec<El> {
        let t = &self.theme;
        let sizes = t.metrics.canvas;
        let drawing = core.wire(self.items).is_some();
        let [left, top, ..] = core.rect(item);
        let (scale, layer) = zoom.map_or((1.0, ""), |zoom| (zoom, "-top"));
        let side = sizes.port * scale;
        let ports = item.ports.iter().map(|port| {
            let [x, y] = core.point(item, port);
            let role = core.role(&End::new(item.key.clone(), port.key.clone()));
            let held = matches!(role, Some(PortRole::Source | PortRole::Target));
            let (fill, edge) = if held {
                (t.accent, t.accent)
            } else {
                (t.surface, t.choice_edge)
            };
            let dot = el()
                .key(format!("{}-{}-{}{layer}", self.key, item.key, port.key))
                .unmirrored()
                .absolute(
                    (x - left) * scale - side / 2.0,
                    (y - top) * scale - side / 2.0,
                )
                .size(side, side)
                .radius(side / 2.0)
                .fill(fill)
                .border(sizes.link, edge)
                .inert()
                .a11y_hidden();
            if drawing && role.is_none() {
                dot.opacity(DISABLED)
            } else {
                dot
            }
        });
        ports.collect()
    }

    /// The dots and the links, under the items.
    fn backdrop(&self, core: &Core<String>) -> El {
        let t = &self.theme;
        let sizes = t.metrics.canvas;
        let mut shape = Shape::new();
        if self.background == Background::Dots {
            shape = speckle(shape, core, sizes.step, sizes.dot, t.border);
        }
        let find = |end: &End| {
            let item = self.items.iter().find(|item| item.key == end.item)?;
            let port = item.ports.iter().find(|port| port.key == end.port)?;
            Some((item, port))
        };
        for (from, to) in self.links {
            let (Some(from), Some(to)) = (find(from), find(to)) else {
                continue;
            };
            let curve = core.curve(from, to);
            if core.sees(curve.bounds()) {
                let curve = curve.map(|at| core.place(at));
                shape = stroke(shape, &curve, sizes.link, t.choice_edge);
            }
        }
        whole().inert().a11y_hidden().shape(shape)
    }

    /// What lies on top of every item.
    fn overlay(&self, core: &Core<String>) -> Vec<El> {
        let t = &self.theme;
        let sizes = t.metrics.canvas;
        // First, so that the handles and lines stay whole.
        let mut parts = vec![self.focus(core)];
        parts.extend(self.top_ports(core));
        let mut lines = Shape::new();
        if let Some((curve, _)) = core.wire(self.items) {
            lines = stroke(lines, &curve.map(|at| core.place(at)), sizes.link, t.accent);
        }
        for ends in core.guides() {
            let [from, to] = ends.map(|at| core.place(at));
            lines = lines.line(from, to, 1.0, LineCap::Butt, t.accent);
        }
        if !lines.is_empty() {
            let key = format!("{}-lines", self.key);
            parts.push(whole().key(key).shape(lines));
        }
        if let Some(item) = core.resizing(self.items) {
            let frame = core.frame(core.rect(item));
            let fill = if core.mode() == Some(Mode::Resize) {
                t.accent
            } else {
                t.surface
            };
            let corners = [
                Handle::NorthWest,
                Handle::NorthEast,
                Handle::SouthWest,
                Handle::SouthEast,
            ];
            parts.extend(corners.map(|handle| {
                let [x, y] = handle.point(frame);
                let half = sizes.handle / 2.0;
                el().key(format!("{}-handle-{handle:?}", self.key))
                    .unmirrored()
                    .absolute(x - half, y - half)
                    .size(sizes.handle, sizes.handle)
                    .radius(t.radii.xs)
                    .fill(fill)
                    .border(1.0, t.accent)
            }));
        }
        if let Some([x, y, w, h]) = core.lasso() {
            let lasso = el().unmirrored().absolute(x, y).size(w, h).fill(t.hover);
            let key = format!("{}-lasso", self.key);
            parts.push(lasso.key(key).border(1.0, t.accent));
        }
        let hide = |part: El| part.inert().a11y_hidden();
        parts.into_iter().map(hide).collect()
    }

    /// The ports of the current item again, as the focus ring runs across them.
    fn top_ports(&self, core: &Core<String>) -> Option<El> {
        let item = self
            .current(core)
            .filter(|_| core.wire(self.items).is_none())?;
        let [x, y, w, h] = core.frame(core.rect(item));
        let layer = el().unmirrored().absolute(x, y).size(w, h);
        let ports = self.ports(core, item, Some(core.transform().zoom));
        Some(layer.key(format!("{}-ports", self.key)).children(ports))
    }

    fn current(&self, core: &Core<String>) -> Option<&Item> {
        let key = core.current()?;
        self.items.iter().find(|item| &item.key == key)
    }

    /// The focus ring goes around the item that the keys act on.
    fn focus(&self, core: &Core<String>) -> El {
        let style = &self.theme;
        let (ring, offset) = if let Some(item) = self.current(core) {
            let [x, y, w, h] = core.frame(core.rect(item));
            let radius = style.radii.xl * core.transform().zoom;
            let ring = el().unmirrored().absolute(x, y).size(w, h).radius(radius);
            (ring, FOCUS.offset)
        } else {
            (whole(), -FOCUS.width)
        };
        ring.key(format!("{}-focus", self.key)).focus_ring_for(
            self.key,
            FOCUS.width,
            offset,
            style.focus,
        )
    }

    /// What the keys do in the current mode. The model announces it too.
    fn hint(&self, core: &Core<String>) -> Option<El> {
        let t = self.theme;
        let words = words(core.mode()?);
        let pill = surface(t)
            .key(format!("{}-hint", self.key))
            .px(t.metrics.tooltip.padding_x)
            .py(t.metrics.tooltip.padding_y)
            .child(label(words, TYPE.small, t.muted));
        Some(
            row()
                .key(format!("{}-help", self.key))
                .pin(Some(0.0), Some(t.metrics.canvas.inset), Some(0.0), None)
                .center()
                .inert()
                .a11y_hidden()
                .child(pill),
        )
    }

    fn zoom_controls<S: 'static>(
        &self,
        area: &Area,
        core: &Core<String>,
        send: &(impl Fn(&mut S, Event, &mut Tx) + Clone + 'static),
    ) -> El {
        let t = self.theme;
        let bar = t.metrics.toolbar;
        let controls = Controls::new(t).compact(true);
        let radius = inner_radius(t.radii.xl, bar.inset);
        let button = |name: &str, title: &str, zoom: Zoom, face: El| {
            let (area, send) = (area.clone(), send.clone());
            let face = controls
                .button_row(ButtonKind::Ghost)
                .key(format!("{}-zoom-{name}", self.key))
                .label(title)
                .px(SPACE.inline)
                .radius(radius)
                .child(face.a11y_hidden());
            button::bind(face, button::Status::Enabled, move |s: &mut S, tx| {
                send(s, area.zoom(zoom), tx);
            })
        };
        let glyph = |symbol| icon(symbol, t.control().icon).color(t.ink);
        let font = t.control().font;
        let percent = format!("{}%", core.percent());
        let digits = row()
            // As wide as the longest percentage, so the buttons stay in place.
            .min_w(font.size * 3.0)
            .center()
            .child(label(percent.as_str(), font, t.ink));
        let reset = format!("{percent}, zoom to 100%");
        let line = row()
            .key(format!("{}-zoom", self.key))
            .label("Zoom")
            .center_y()
            .gap(bar.gap)
            .child(button("out", "Zoom out", Zoom::Out, glyph(&MINUS)))
            .child(button("actual", &reset, Zoom::Actual, digits))
            .child(button("in", "Zoom in", Zoom::In, glyph(&PLUS)))
            .child(button("fit", "Zoom to fit", Zoom::Fit, glyph(&CORNERS_OUT)));
        let line = toolbar::toolbar(line, Orientation::Horizontal);
        let inset = t.metrics.canvas.inset;
        row()
            .key(format!("{}-controls", self.key))
            .pin(Some(inset), None, None, Some(inset))
            .child(surface(t).padding(bar.inset).child(line))
    }
}

fn words(mode: Mode) -> &'static str {
    match mode {
        Mode::Move => "Arrow keys move. Enter keeps the place, Escape puts it back.",
        Mode::Resize => "Arrow keys resize. Enter keeps the size, Escape puts it back.",
        Mode::Link => "Arrow keys choose a port. Enter links, Escape stops.",
    }
}

fn whole() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

fn speckle(mut shape: Shape, core: &Core<String>, step: f32, dot: f32, ink: Color) -> Shape {
    let (gap, [left, top]) = core.dots(step);
    let [_, _, width, height] = core.surface();
    let lines = |start: f32, length: f32| {
        std::iter::successors(Some(start), move |at| Some(at + gap))
            .take_while(move |at| *at < length)
    };
    let half = dot / 2.0;
    for x in lines(left, width) {
        for y in lines(top, height) {
            shape = shape.rounded_rect([x - half, y - half, dot, dot], half, ink);
        }
    }
    shape
}

fn stroke(shape: Shape, curve: &Curve, width: f32, ink: Color) -> Shape {
    let Curve {
        from,
        leave,
        enter,
        to,
    } = *curve;
    let path = Path::new().move_to(from).cubic_to(leave, enter, to);
    shape.stroke_path(&path, width, LineCap::Round, ink)
}
