// SPDX-License-Identifier: MIT-0

//! Choose the part of an image to keep, such as for a profile picture. Keep a
//! [`Model`] in the view and the [`Crop`] in your own data. The crop is in the
//! image's own pixels, ready to cut it with.

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, Bounds, ClickEvent, Corners, Div, ImageSource, ImgResourceLoader, Path, PathBuilder,
    Pixels, Point, RenderImage, SharedString, Stateful, Window, canvas, div, point, prelude::*, px,
    size,
};
pub use leno_gpui::image_cropper::{Change, Crop, Options, Reason, Zoom};
use leno_gpui::{
    choices,
    image_cropper::{Handler, ImageCropper as Cropper},
};

use super::{
    button::ButtonKind,
    controls::{Controls, Status},
    icons::{Icon, MINUS, PLUS},
    slider::{self, Slider, Steps},
    style::{Theme, ring},
    theme::{DISABLED, FOCUS, SPACE},
};

/// How dark the image is outside the frame, and how strong the lines in it are.
const SHADE: f32 = 0.5;
const LINES: f32 = 0.6;

/// What one image cropper shows. Make a new one for another image.
#[derive(Clone)]
pub struct Model {
    cropper: Cropper,
    zoom: slider::Model,
}

impl Model {
    pub fn new(id: impl Into<SharedString>, cx: &App) -> Self {
        let id = id.into();
        Self {
            cropper: Cropper::new(cx),
            zoom: slider::Model::new(format!("{id}-zoom"), steps(1.), [0.], cx),
        }
    }

    /// The crop to show now, which a drag may be changing. Draw a preview with it.
    pub fn crop(&self) -> Crop {
        self.cropper.crop()
    }

    /// The zoom, where 1 shows the whole image.
    pub fn zoom(&self) -> f32 {
        self.cropper.zoom()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.cropper.focus_handle().focus(window, cx);
    }
}

/// An image with a frame around the part to keep, and a slider to zoom.
///
/// It fills its parent, so give that a size.
#[must_use]
pub struct ImageCropper {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    image: ImageSource,
    options: Options,
    round: bool,
    controls: bool,
    rtl: bool,
    change: Handler,
}

impl ImageCropper {
    /// `options` has the size of the image in pixels.
    pub fn new(
        theme: Theme,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        image: impl Into<ImageSource>,
        options: Options,
    ) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            image: image.into(),
            options,
            round: false,
            controls: true,
            rtl: false,
            change: Rc::new(|_, _, _| false),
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

    /// Store the new crop and return `true`, or return `false` to refuse it.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&Change, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.change = Rc::new(on_change);
        self
    }

    pub fn build(
        self,
        model: &Model,
        crop: Crop,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let key = self.key.clone();
        model.cropper.layout(crop, self.options);
        let surface = self.surface(&model.cropper, window);
        let controls = self.controls.then(|| self.zoom_row(model, window, cx));
        div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .flex()
            .flex_col()
            .gap(px(SPACE.stack))
            .size_full()
            .min_w_0()
            .min_h_0()
            .when(self.options.disabled, |el| el.opacity(DISABLED))
            .child(surface)
            .children(controls)
    }

    fn surface(&self, cropper: &Cropper, window: &Window) -> Stateful<Div> {
        let t = self.theme;
        let key = format!("{}-surface", self.key);
        let base = div()
            .id("surface")
            .debug_selector(move || key)
            .flex_1()
            .w_full()
            .min_h_0()
            .rounded(px(t.radii.xl))
            .bg(t.soft);
        let base = cropper.bind(base, self.name.clone(), &self.change, window);
        let (Some(image), Some(frame)) = (cropper.image(), cropper.frame()) else {
            return base;
        };
        let ringed = cropper.is_focus_visible(window);
        base.child(self.picture(image, frame))
            .child(self.frame(frame, cropper.is_dragging(), ringed))
            .when(ringed, |el| {
                let key = format!("{}-focus", self.key);
                el.child(
                    div()
                        .debug_selector(move || key)
                        .absolute()
                        .inset_0()
                        .rounded(px(t.radii.xl))
                        .border(px(FOCUS.width))
                        .border_color(t.focus),
                )
            })
    }

    /// The image, darker outside the frame. GPUI clips children to a rectangle, so
    /// this follows the round corners of the surface itself.
    fn picture(&self, image: [f32; 4], frame: [f32; 4]) -> impl IntoElement + use<> {
        let (source, round) = (self.image.clone(), self.round);
        let (radius, ink) = (self.theme.radii.xl, self.theme.thumb_edge.alpha(SHADE));
        let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
            let Some(picture) = load(&source, window, cx).filter(|it| it.frame_count() > 0) else {
                return;
            };
            let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
            let whole = Bounds::new(at(image[0], image[1]), size(px(image[2]), px(image[3])));
            let view = [bounds.size.width, bounds.size.height].map(Pixels::as_f32);
            let (seen, radii) = visible(image, frame, view, radius);
            let [bottom_right, bottom_left, top_left, top_right] = radii.map(px);
            let corners = Corners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            };
            if (window.paint_image(bounds, whole, corners, picture, 0, false)).is_err() {
                return;
            }
            if let Some(path) = shade(seen, radii, frame, round, at) {
                window.paint_path(path, ink);
            }
        };
        canvas(|_, _, _| (), paint).absolute().inset_0().size_full()
    }

    fn frame(&self, frame: [f32; 4], dragging: bool, ringed: bool) -> Div {
        let t = self.theme;
        let key = format!("{}-frame", self.key);
        let width = if ringed { FOCUS.width } else { 1. };
        let line = t.thumb.alpha(LINES);
        let [_, _, w, h] = frame;
        let key_lines = format!("{}-thirds", self.key);
        let lines = dragging.then(|| {
            div()
                .debug_selector(move || key_lines)
                .absolute()
                .inset_0()
                .children(thirds(w, h).map(|at| place(div(), at).bg(line)))
        });
        // A shadow would also darken what is inside.
        let dark = div()
            .absolute()
            .inset(px(-1.))
            .border(px(1.))
            .border_color(t.thumb_edge_hover);
        let edge = div()
            .absolute()
            .inset_0()
            .border(px(width))
            .border_color(t.thumb);
        let handles = (!self.options.disabled).then(|| marks(w, h, t.metrics.canvas.handle));
        place(div(), frame)
            .debug_selector(move || key)
            .children(lines)
            .child(dark)
            .child(edge)
            .children(handles.into_iter().flatten().map(|[x, y]| {
                let side = t.metrics.canvas.handle;
                place(div(), [x - side / 2., y - side / 2., side, side])
                    .rounded(px(t.radii.xs))
                    .bg(t.thumb)
                    .shadow(vec![ring(t.thumb_edge_hover, 1.)])
            }))
    }

    fn zoom_row(&self, model: &Model, window: &mut Window, cx: &mut App) -> Div {
        let (cropper, zoom) = (&model.cropper, &model.zoom);
        let most = cropper.max_zoom();
        let now = cropper.zoom();
        let fixed = self.options.disabled || most <= 1.;
        zoom.set_steps(steps(most));
        zoom.set_disabled(fixed);
        zoom.set_rtl(self.rtl);
        // While it is dragged, the slider has the value already.
        if zoom.active().is_none() && (zoom.value() - now.log2()).abs() > 0.001 {
            zoom.set_values([now.log2()], cx);
        }
        let slider = Slider::new(self.theme, "Zoom")
            .value_text(|value| format!("{}%", (value.exp2() * 100.).round()))
            .on_change({
                let (cropper, send) = (cropper.clone(), self.change.clone());
                move |values, window, cx| {
                    let to = values.first().copied().unwrap_or_default().exp2();
                    cropper.zoom_to(Zoom::To(to), &send, window, cx);
                }
            })
            .build(zoom, window, cx);
        let status = |disabled| {
            if disabled {
                Status::Disabled
            } else {
                Status::Enabled
            }
        };
        let controls = Controls::new(self.theme).density(self.theme.density);
        let reset = {
            let (cropper, send) = (cropper.clone(), self.change.clone());
            let key = format!("{}-reset", self.key);
            controls
                .status(status(self.options.disabled))
                .button(
                    SharedString::from(key.clone()),
                    "Reset",
                    ButtonKind::Ghost,
                    move |_, window, cx| cropper.reset(&send, window, cx),
                )
                .debug_selector(move || key)
                .flex_none()
        };
        let step = |name, icon, to, label| {
            self.step(
                cropper,
                &controls.status(status(fixed)),
                (name, icon),
                to,
                label,
            )
        };
        div()
            .flex()
            .flex_none()
            .when(self.rtl, Styled::flex_row_reverse)
            .items_center()
            .gap(px(SPACE.inline))
            .child(step("out", &MINUS, Zoom::Out, "Zoom out"))
            .child(div().flex_1().min_w_0().child(slider))
            .child(step("in", &PLUS, Zoom::In, "Zoom in"))
            .child(reset)
    }

    fn step(
        &self,
        cropper: &Cropper,
        controls: &Controls,
        (name, icon): (&str, &'static Icon),
        to: Zoom,
        label: &'static str,
    ) -> Stateful<Div> {
        let t = self.theme;
        let key = format!("{}-{name}", self.key);
        let (cropper, send) = (cropper.clone(), self.change.clone());
        let press = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            cropper.zoom_to(to, &send, window, cx);
        };
        let face = controls
            .button_row(
                SharedString::from(key.clone()),
                label.into(),
                ButtonKind::Ghost,
            )
            .debug_selector(move || key)
            .flex_none()
            .px(px(SPACE.inline))
            .child(icon.draw(t.control().icon, t.ink));
        choices::button(face, controls.status, press)
    }
}

/// The slider moves by doublings, so that each step looks the same.
fn steps(most: f32) -> Steps {
    Steps::new(0., most.max(1.).log2(), 0.05).large_step(0.5)
}

fn place(part: Div, [x, y, w, h]: [f32; 4]) -> Div {
    part.absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

/// The lines at the thirds of the frame.
fn thirds(w: f32, h: f32) -> impl Iterator<Item = [f32; 4]> {
    [1., 2.].into_iter().flat_map(move |n| {
        let [x, y] = [w, h].map(|length| (length * n / 3.).round());
        [[x, 0., 1., h], [0., y, w, 1.]]
    })
}

/// Where the handles are: on the corners, and on the edges if there is room.
fn marks(w: f32, h: f32, side: f32) -> impl Iterator<Item = [f32; 2]> {
    let room = [w, h].map(|length| length >= side * 6.);
    let places = (0_u8..3).flat_map(|x| (0_u8..3).map(move |y| (x, y)));
    places
        .filter(move |place| match place {
            (1, 1) => false,
            (1, _) => room[0],
            (_, 1) => room[1],
            _ => true,
        })
        .map(move |(x, y)| [f32::from(x) * w / 2., f32::from(y) * h / 2.])
}

/// Load what an image shows, as `img` does.
fn load(image: &ImageSource, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
    match image {
        ImageSource::Resource(resource) => {
            (window.use_asset::<ImgResourceLoader>(resource, cx)).and_then(Result::ok)
        }
        ImageSource::Render(image) => Some(image.clone()),
        ImageSource::Image(image) => image.clone().use_render_image(window, cx),
        ImageSource::Custom(load) => load(window, cx).and_then(Result::ok),
    }
}

/// The corners of a rectangle in the order that [`shade`] draws them.
const CORNERS: [[usize; 2]; 4] = [[1, 1], [0, 1], [0, 0], [1, 0]];

/// The edges of the image on the surface, and how round each corner is there. A
/// corner that is clear of the corner of the surface is square, and so is one
/// under the frame, whose hole would stick out of it.
fn visible(
    image: [f32; 4],
    frame: [f32; 4],
    view: [f32; 2],
    radius: f32,
) -> ([[f32; 2]; 2], [f32; 4]) {
    let near = [0, 1].map(|i| image[i].max(0.));
    let far = [0, 1].map(|i| (image[i] + image[i + 2]).min(view[i]));
    let (seen, gaps) = ([near, far], [near, [view[0] - far[0], view[1] - far[1]]]);
    let radii = CORNERS.map(|[x, y]| {
        let corner = [seen[x][0], seen[y][1]];
        let framed = (0..2)
            .all(|i| corner[i] + radius > frame[i] && corner[i] - radius < frame[i] + frame[i + 2]);
        let gap = gaps[x][0].max(gaps[y][1]);
        if framed { 0. } else { (radius - gap).max(0.) }
    });
    (seen, radii)
}

/// What is left of the image outside the frame.
fn shade(
    seen: [[f32; 2]; 2],
    radii: [f32; 4],
    frame: [f32; 4],
    round: bool,
    at: impl Fn(f32, f32) -> Point<Pixels>,
) -> Option<Path> {
    let mut path = PathBuilder::fill();
    for (n, ([right, down], radius)) in CORNERS.into_iter().zip(radii).enumerate() {
        let [x, y] = [seen[right][0], seen[down][1]];
        let inward = |side: usize| if side == 1 { -radius } else { radius };
        let (before, after) = (at(x, y + inward(down)), at(x + inward(right), y));
        // The corners alternate between starting on a side and on an end.
        let (start, end) = if n % 2 == 0 {
            (before, after)
        } else {
            (after, before)
        };
        if n == 0 {
            path.move_to(start);
        } else {
            path.line_to(start);
        }
        if radius > 0. {
            path.arc_to(point(px(radius), px(radius)), px(0.), false, true, end);
        }
    }
    path.close();
    let [x, y, w, h] = frame;
    if round {
        let radii = point(px(w / 2.), px(h / 2.));
        path.move_to(at(x, y + h / 2.));
        for end in [x + w, x] {
            path.arc_to(radii, px(0.), false, true, at(end, y + h / 2.));
        }
    } else {
        path.move_to(at(x, y));
        for [x, y] in [[x, y + h], [x + w, y + h], [x + w, y]] {
            path.line_to(at(x, y));
        }
    }
    path.close();
    path.build().ok()
}
