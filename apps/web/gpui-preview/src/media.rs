//! Demos that show pictures and files.
use std::{cell::OnceCell, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Context, Corners, Image, ImageFormat, Pixels, Role, SharedString,
    Window, canvas, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Carousel, FileInput, ImageCropper, ScrollArea,
    carousel::{self, Pages},
    file_input::{self, Chosen, Rules},
    image_cropper::{self, Crop},
    scroll_area,
    theme::{SPACE, TYPE},
    typography,
};

use super::{
    Gallery,
    chats::{add, items},
    picture::{DAY, SCENES, Scene, Size},
    samples::{self, Options},
    uploads::{Stage, Uploads},
};

pub type Photo = Arc<Image>;

pub struct Media {
    pub input: file_input::Model,
    pub files: Uploads<Photo>,
    pub refused: SharedString,
    /// The page has files from elsewhere over it.
    pub dragging: bool,
    scroll: scroll_area::Model,
    cropper: image_cropper::Model,
    /// Drawn when it first shows, like the slides.
    photo: OnceCell<Photo>,
    pub crop: Crop,
    slides: carousel::Model,
    pictures: OnceCell<[Photo; 5]>,
    pub page: usize,
}

impl Media {
    pub fn new(cx: &App) -> Self {
        let photo = |at: usize| Some(paint(SCENES[at].1, [96, 64]));
        Self {
            input: file_input::Model::new(cx),
            dragging: false,
            files: Uploads::new([
                ("harbor.jpg", 2_400_000, photo(1), Stage::Done),
                ("lighthouse.png", 4_100_000, photo(3), Stage::Runs(36)),
                ("dunes.jpg", 1_800_000, photo(2), Stage::Failed),
            ]),
            refused: SharedString::default(),
            scroll: scroll_area::Model::new("files", cx),
            cropper: image_cropper::Model::new("photo", cx),
            photo: OnceCell::new(),
            crop: crop_options(Options::default()).largest(),
            slides: carousel::Model::new(cx),
            pictures: OnceCell::new(),
            page: 0,
        }
    }

    /// Start again with other options.
    pub fn follow(&mut self, options: Options, cx: &App) {
        self.crop = crop_options(options).largest();
        self.cropper = image_cropper::Model::new("photo", cx);
        self.page = 0;
    }
}

/// The picture as a bitmap file, which GPUI reads without another crate.
fn paint(scene: Scene, size: Size) -> Photo {
    let [width, height] = size.map(u32::from);
    let pixels = scene.draw(size);
    let length = u32::try_from(pixels.len()).unwrap_or_default();
    let mut file = b"BM".to_vec();
    for number in [
        54 + length,
        0,
        54,
        40,
        width,
        height,
        1 | 32 << 16,
        0,
        length,
    ] {
        file.extend(number.to_le_bytes());
    }
    file.extend([0; 16]);
    // The rows go from the bottom to the top, with blue first.
    for row in pixels.chunks_exact(usize::from(size[0]) * 4).rev() {
        for pixel in row.as_chunks::<4>().0 {
            file.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    Arc::new(Image::from_bytes(ImageFormat::Bmp, file))
}

/// A width that leaves room at the sides of the stage.
pub fn wide(window: &Window, most: f32) -> Pixels {
    (window.viewport_size().width - px(2. * SPACE.group)).clamp(px(0.), px(most))
}

/// What the file input takes.
pub fn photo_rules() -> Rules {
    Rules::new()
        .accept(samples::PHOTO_TYPES)
        .multiple()
        .max_size(samples::PHOTO_SIZE)
}

impl Gallery {
    pub fn add_photos(&mut self, chosen: &Chosen) {
        self.media.refused = add(&mut self.media.files, chosen);
        self.media.scroll.handle().scroll_to_bottom();
    }
}

pub fn file_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let choose = cx.listener(|s, chosen: &Chosen, _, cx| {
        s.add_photos(chosen);
        s.run_uploads(cx);
    });
    let field = FileInput::new("photos", "Photos")
        .description(samples::PHOTO_RULES)
        .rules(photo_rules())
        .files(items(&s.media.files))
        .error(s.media.refused.clone())
        .disabled(s.disabled)
        .on_remove(cx.listener(|s, key: &str, _, cx| {
            s.media.files.remove(key);
            cx.notify();
        }))
        .on_retry(cx.listener(|s, key: &str, _, cx| {
            s.media.files.retry(key);
            s.run_uploads(cx);
        }));
    let edge = s.theme.focus;
    let field = if s.media.dragging {
        field
            .prompt("Drop to add")
            .style_box(|el| el.border_color(edge))
    } else {
        field
    };
    let field = field.build(s.theme, &s.media.input, choose, window, cx);
    let field = div().w_full().p(px(SPACE.group)).child(field);
    ScrollArea::new(s.theme)
        .build(&s.media.scroll, field, window, cx)
        .w(wide(window, 400.) + px(2. * SPACE.group))
        .max_h(window.viewport_size().height)
        .into_any_element()
}

fn crop_options(options: Options) -> image_cropper::Options {
    image_cropper::Options {
        aspect: [Some(1.), None, Some(16. / 9.)][usize::from(options.pick(0)) % 3],
        min: [48, 48],
        ..image_cropper::Options::new(samples::PHOTO.map(u32::from))
    }
}

pub fn image_cropper(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let (media, t) = (&s.media, s.theme);
    let photo = media.photo.get_or_init(|| paint(DAY, samples::PHOTO));
    let options = image_cropper::Options {
        disabled: s.disabled,
        ..crop_options(s.options)
    };
    let gallery = cx.entity();
    let cropper = ImageCropper::new(t, "photo", "Profile picture", photo.clone(), options)
        .round(s.options.pick(0) == 0)
        .on_change(move |change, _, cx| {
            gallery.update(cx, |s, cx| {
                s.media.crop = change.crop;
                cx.notify();
                true
            })
        })
        .build(&media.cropper, media.crop, window, cx);
    // The crop as it is during a drag.
    let crop = media.cropper.crop();
    let view = window.viewport_size();
    let narrow = view.width < px(480.);
    let most = if narrow { 64. } else { 104. };
    let numbers = samples::crop_text([crop.x, crop.y, crop.width, crop.height]);
    let numbers = numbers.map(|line| {
        typography(div(), TYPE.small)
            .text_color(t.muted)
            .child(line)
    });
    let result = div().flex().items_center().justify_center().h(px(most));
    let side = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(SPACE.group))
        .when(!narrow, Styled::flex_col)
        .child(result.child(cropped(s, photo, crop, most, window, cx)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE.tight))
                .children(numbers),
        );
    div()
        .flex()
        .when(narrow, Styled::flex_col)
        .items_center()
        .gap(px(SPACE.section))
        .w(wide(window, 560.))
        .h((view.height - px(2. * SPACE.group)).min(px(360.)))
        .child(
            div()
                .flex_1()
                .w_full()
                .h_full()
                .min_w_0()
                .min_h_0()
                .child(cropper),
        )
        .child(side)
        .into_any_element()
}

/// What is left of the photo, in a box with sides of at most `most`.
fn cropped(
    s: &Gallery,
    photo: &Photo,
    crop: Crop,
    most: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let at = [crop.x, crop.y].map(samples::length);
    let shape = [crop.width, crop.height].map(samples::length);
    let scale = most / shape[0].max(shape[1]);
    let whole = samples::PHOTO.map(|length| px(f32::from(length) * scale));
    let radius = if s.options.pick(0) == 0 {
        most / 2.
    } else {
        s.theme.radii.lg
    };
    let picture = picture(photo, radius, window, cx, move |bounds| {
        Bounds::new(
            bounds.origin - point(px(at[0] * scale), px(at[1] * scale)),
            size(whole[0], whole[1]),
        )
    });
    div()
        .id("cropped")
        .role(Role::Image)
        .aria_label("The cropped picture")
        .w(px(shape[0] * scale))
        .h(px(shape[1] * scale))
        .child(picture)
}

/// Part of a photo. `place` says where all of it would be. GPUI clips what is inside an
/// element to a rectangle, so the picture gets round corners of its own.
fn picture(
    photo: &Photo,
    radius: f32,
    window: &mut Window,
    cx: &mut App,
    place: impl FnOnce(Bounds<Pixels>) -> Bounds<Pixels> + 'static,
) -> AnyElement {
    let data = photo.clone().use_render_image(window, cx);
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        if let Some(data) = data {
            let corners = Corners::all(px(radius));
            // A picture that cannot be painted leaves its place empty.
            let _ = window.paint_image(bounds, place(bounds), corners, data, 0, false);
        }
    };
    canvas(|_, _, _| (), paint).size_full().into_any_element()
}

pub fn carousel(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let (t, per_view) = (s.theme, usize::from(s.options.pick(0)) + 1);
    let pictures = s
        .media
        .pictures
        .get_or_init(|| SCENES.map(|(_, scene)| paint(scene, [400, 200])));
    let pages = Pages::new(SCENES.len())
        .view(per_view)
        .looping(s.options.pick(1) == 1);
    let carousel = Carousel::new(t, "Times of day", pages, s.media.page);
    let carousel = if s.options.pick(2) == 1 && !s.disabled {
        carousel.autoplay(Duration::from_secs(3))
    } else {
        carousel
    };
    let slide = |at: usize, window: &mut Window, cx: &mut App| {
        let name = typography(div(), TYPE.small)
            .absolute()
            .top(px(SPACE.stack))
            .left(px(SPACE.stack))
            .px(px(SPACE.stack))
            .py(px(SPACE.tight))
            .rounded(px(t.radii.md))
            .bg(t.surface)
            .text_color(t.ink)
            .child(SCENES[at].0);
        // Twice as wide as it is high, in the middle.
        let picture = picture(&pictures[at], t.radii.xl, window, cx, |bounds| {
            let height = bounds.size.height.max(bounds.size.width / 2.);
            Bounds::centered_at(bounds.center(), size(height * 2., height))
        });
        div()
            .relative()
            .h(px(184.))
            .child(picture)
            .child(name)
            .into_any_element()
    };
    let turn = cx.listener(|s, page: &usize, _, cx| {
        s.media.page = *page;
        cx.notify();
    });
    carousel
        .build("slides", &s.media.slides, slide, turn, window, cx)
        .w(wide(window, 520.))
        .into_any_element()
}
