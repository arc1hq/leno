// SPDX-License-Identifier: MIT-0

//! Choose the part of an image to keep, such as for a profile picture. Keep a
//! [`Model`] and the [`Crop`] in app state. The crop is in the image's own
//! pixels, ready to cut it with.

use super::button::ButtonKind;
use super::controls::Controls;
use super::icons::{MINUS, PLUS};
use super::slider::{self, Slider, Steps};
use super::style::{Theme, disable_if};
use super::theme::{FOCUS, SPACE};
use leno_rune::{
    Proposal, button,
    image_cropper::{self, Area, Cropper},
};
use rune::{Color, Direction, El, FillRule, Icon, Path, Shadow, Shape, Tx, col, el, icon, row};

pub use leno_rune::image_cropper::{Change, Crop, Options, Reason, Zoom};

/// How dark the image is outside the frame, and how strong the lines in it are.
const SHADE: f32 = 0.5;
const LINES: f32 = 0.6;

/// Something the user did. Pass it to [`Model::on`].
#[derive(Clone, Debug)]
pub struct Event(Kind);

#[derive(Clone, Debug)]
enum Kind {
    Cropper(image_cropper::Event),
    Slider(slider::Event, Area, Steps),
}

/// What one image cropper shows. Make a new one for another image.
#[derive(Clone, Debug)]
pub struct Model {
    cropper: image_cropper::Model,
    zoom: slider::Model,
}

impl Model {
    pub fn new(key: &str) -> Self {
        Self {
            cropper: image_cropper::Model::new(),
            zoom: slider::Model::new(format!("{key}-zoom"), steps(1.0), [0.0]),
        }
    }

    /// Apply an event to your crop. Accept the change and store its crop, or drop
    /// it to refuse.
    pub fn on(&mut self, event: Event, crop: Crop, tx: &mut Tx) -> Option<Proposal<Change>> {
        match event.0 {
            Kind::Cropper(event) => self.cropper.on(event, crop, tx),
            Kind::Slider(event, area, steps) => {
                let shown = area.shown(&self.cropper);
                self.zoom = self.slider(&shown, crop, steps);
                let before = self.zoom.values.clone();
                self.zoom.on(event, tx);
                let value = self.zoom.values.first().copied()?;
                if self.zoom.values == before {
                    return None;
                }
                let event = area.zoom(Zoom::To(value.exp2()));
                self.cropper.on(event, crop, tx)
            }
        }
    }

    /// The crop to show now, which a drag may be changing. Draw a preview with it.
    pub fn crop(&self, crop: Crop, options: Options) -> Crop {
        Area::new("", "", options).shown(&self.cropper).crop(crop)
    }

    /// The zoom, where 1 shows the whole image.
    pub fn zoom(&self, crop: Crop, options: Options) -> f32 {
        Area::new("", "", options).shown(&self.cropper).zoom(crop)
    }

    fn slider(&self, shown: &Cropper, crop: Crop, steps: Steps) -> slider::Model {
        let mut slider = self.zoom.clone();
        slider.steps = steps;
        slider.disabled = shown.options.disabled || shown.max_zoom() <= 1.0;
        // While it is dragged, the slider has the value already.
        if slider.active().is_none() {
            slider.values = vec![shown.zoom(crop).log2()];
        }
        slider
    }
}

/// An image with a frame around the part to keep, and a slider to zoom.
///
/// It fills its parent, so give that a size.
#[must_use]
pub struct ImageCropper<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    image: El,
    options: Options,
    round: bool,
    controls: bool,
    rtl: bool,
}

impl<'a> ImageCropper<'a> {
    /// `image` draws the image at any size. `options` has its size in pixels. Show the
    /// cropper once you have the image: Rune draws pixels, so you load them.
    pub fn new(theme: Theme, key: &'a str, name: &'a str, image: El, options: Options) -> Self {
        Self {
            theme,
            key,
            name,
            image,
            options,
            round: false,
            controls: true,
            rtl: false,
        }
    }

    /// Show what a round picture would keep. The crop is still the box around it.
    pub fn round(mut self, round: bool) -> Self {
        self.round = round;
        self
    }

    /// Show or hide the zoom slider and the reset button. The keys and the wheel
    /// work either way.
    pub fn controls(mut self, controls: bool) -> Self {
        self.controls = controls;
        self
    }

    /// Mirror the controls. The image stays as it is.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// Pass each event to [`Model::on`] with your crop.
    pub fn build<S: 'static>(
        self,
        model: &Model,
        crop: Crop,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let area = Area::new(&format!("{}-surface", self.key), self.name, self.options);
        let shown = area.shown(&model.cropper);
        let controls =
            (self.controls).then(|| self.zoom_row(model, &area, &shown, crop, send.clone()));
        let t = self.theme;
        let base = el()
            .w_full()
            .h(0.0)
            .grow(1.0)
            .radius(t.radii.xl)
            .clip_rounded(t.radii.xl)
            .fill(t.soft);
        let surface = area.surface(base, crop, &model.cropper, move |s: &mut S, event, tx| {
            send(s, Event(Kind::Cropper(event)), tx);
        });
        let column = col()
            .key(self.key)
            .w_full()
            .h_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .gap(SPACE.stack);
        let disabled = self.options.disabled;
        let parts = self.parts(&shown, crop);
        // The controls dim themselves.
        column
            .child(disable_if(surface.children(parts), disabled))
            .children(controls)
    }

    /// What the surface shows, from back to front.
    fn parts(self, shown: &Cropper, crop: Crop) -> Vec<El> {
        let (Some(image), Some(frame)) = (shown.image(crop), shown.frame(crop)) else {
            return Vec::new();
        };
        let t = self.theme;
        let surface = format!("{}-surface", self.key);
        let shade = shade(
            image,
            frame,
            shown.surface(),
            self.round,
            t.thumb_edge.alpha(SHADE),
        );
        let mut parts = vec![
            place(self.image, image).key(format!("{}-image", self.key)),
            whole().shape(shade),
        ];
        let [left, top, w, h] = frame;
        if shown.is_dragging() {
            let line = t.thumb.alpha(LINES);
            let lines = thirds(w, h).fold(Shape::new(), |lines, at| lines.rect(at, line));
            let key = format!("{}-thirds", self.key);
            parts.push(place(el(), frame).key(key).shape(lines));
        }
        let ring = Shadow {
            spread: 1.0,
            color: t.thumb_edge_hover,
            ..Shadow::default()
        };
        parts.push(
            place(el(), frame)
                .key(format!("{}-frame", self.key))
                .border(1.0, t.thumb)
                .box_shadow(ring)
                .focus_ring_for(surface.clone(), FOCUS.width, -FOCUS.width, t.thumb),
        );
        let side = t.metrics.canvas.handle;
        let handles = (!self.options.disabled).then(|| marks(w, h, side));
        parts.extend(handles.into_iter().flatten().map(|[along, down]| {
            let at = [
                left + along - side / 2.0,
                top + down - side / 2.0,
                side,
                side,
            ];
            place(el(), at)
                .radius(t.radii.xs)
                .fill(t.thumb)
                .box_shadow(ring)
        }));
        parts.push(
            whole()
                .key(format!("{}-focus", self.key))
                .radius(t.radii.xl)
                .focus_ring_for(surface, FOCUS.width, -FOCUS.width, t.focus),
        );
        let hide = |part: El| part.inert().a11y_hidden().instant_changes();
        parts.into_iter().map(hide).collect()
    }

    fn zoom_row<S: 'static>(
        &self,
        model: &Model,
        area: &Area,
        shown: &Cropper,
        crop: Crop,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let steps = steps(shown.max_zoom());
        let mut zoom = model.slider(shown, crop, steps);
        zoom.rtl = self.rtl;
        let text = |value: f32| format!("{}%", (value.exp2() * 100.0).round());
        let slider = Slider::new(self.theme, "Zoom").value_text(&text);
        let slider = slider.build(&zoom, {
            let (area, send) = (area.clone(), send.clone());
            move |s: &mut S, event, tx| {
                send(s, Event(Kind::Slider(event, area.clone(), steps)), tx);
            }
        });
        let controls = Controls::new(self.theme).density(self.theme.density);
        let tell = |event: image_cropper::Event| {
            let send = send.clone();
            move |s: &mut S, tx: &mut Tx| send(s, Event(Kind::Cropper(event)), tx)
        };
        let step = |name: &str, glyph: &'static Icon, to, label: &str| {
            let controls = controls.disabled(zoom.disabled);
            let face = controls
                .button_row(ButtonKind::Ghost)
                .key(format!("{}-{name}", self.key))
                .label(label)
                .px(SPACE.inline)
                .child(
                    icon(glyph, self.theme.control().icon)
                        .color(self.theme.ink)
                        .a11y_hidden(),
                );
            button::bind(face, controls.status, tell(area.zoom(to)))
        };
        let reset = controls.disabled(self.options.disabled).button(
            &format!("{}-reset", self.key),
            "Reset",
            ButtonKind::Ghost,
            tell(area.reset()),
        );
        let direction = if self.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        row()
            .dir(direction)
            .w_full()
            .center_y()
            .gap(SPACE.inline)
            .child(step("out", &MINUS, Zoom::Out, "Zoom out"))
            .child(row().w(0.0).grow(1.0).child(slider))
            .child(step("in", &PLUS, Zoom::In, "Zoom in"))
            .child(reset)
    }
}

/// The slider moves by doublings, so that each step looks the same.
fn steps(most: f32) -> Steps {
    Steps::new(0.0, most.max(1.0).log2(), 0.05).large_step(0.5)
}

fn whole() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

fn place(part: El, [x, y, w, h]: [f32; 4]) -> El {
    part.unmirrored().absolute(x, y).size(w, h)
}

/// The lines at the thirds of the frame.
fn thirds(w: f32, h: f32) -> impl Iterator<Item = [f32; 4]> {
    [1.0, 2.0].into_iter().flat_map(move |n| {
        let [x, y] = [w, h].map(|length| (length * n / 3.0).round());
        [[x, 0.0, 1.0, h], [0.0, y, w, 1.0]]
    })
}

/// Where the handles are: on the corners, and on the edges if there is room.
fn marks(w: f32, h: f32, side: f32) -> impl Iterator<Item = [f32; 2]> {
    let room = [w, h].map(|length| length >= side * 6.0);
    let places = (0_u8..3).flat_map(|x| (0_u8..3).map(move |y| (x, y)));
    places
        .filter(move |place| match place {
            (1, 1) => false,
            (1, _) => room[0],
            (_, 1) => room[1],
            _ => true,
        })
        .map(move |(x, y)| [f32::from(x) * w / 2.0, f32::from(y) * h / 2.0])
}

/// Darken the image outside the frame.
fn shade(image: [f32; 4], frame: [f32; 4], surface: [f32; 4], round: bool, ink: Color) -> Shape {
    // The part in view is enough, and a close image is many times larger.
    let [left, top] = [0, 1].map(|i| image[i].max(frame[i].min(0.0)));
    let [right, bottom] = [0, 1]
        .map(|i| (image[i] + image[i + 2]).min((frame[i] + frame[i + 2]).max(surface[i + 2])));
    let [x, y, w, h] = frame;
    let path = Path::new()
        .move_to([left, top])
        .line_to([right, top])
        .line_to([right, bottom])
        .line_to([left, bottom])
        .close();
    let path = if round {
        // How far the handles of a quarter of an ellipse reach.
        let bend = 0.552_28;
        let (rx, ry) = (w / 2.0, h / 2.0);
        let (cx, cy) = (x + rx, y + ry);
        let at = |h: f32, v: f32| [cx + h * rx, cy + v * ry];
        path.move_to(at(-1.0, 0.0))
            .cubic_to(at(-1.0, -bend), at(-bend, -1.0), at(0.0, -1.0))
            .cubic_to(at(bend, -1.0), at(1.0, -bend), at(1.0, 0.0))
            .cubic_to(at(1.0, bend), at(bend, 1.0), at(0.0, 1.0))
            .cubic_to(at(-bend, 1.0), at(-1.0, bend), at(-1.0, 0.0))
    } else {
        path.move_to([x, y])
            .line_to([x, y + h])
            .line_to([x + w, y + h])
            .line_to([x + w, y])
    };
    Shape::new().fill_path_with(&path.close(), FillRule::EvenOdd, ink)
}
