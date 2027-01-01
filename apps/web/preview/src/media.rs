//! Demos that show pictures and files.
use crate::{
    State,
    chats::{add, items, tick, wide},
    picture::{DAY, SCENES, Scene, Size},
    samples::{self, Options},
    uploads::{Stage, Uploads},
};
use leno_rune_ui::{
    Carousel, FileInput, ImageCropper, ScrollArea,
    carousel::{self, Pages},
    file_input::{self, Rules},
    image_cropper::{self, Crop},
    label, scroll_area,
    theme::{SPACE, TYPE},
};
use rune::{Cx, El, Pixels, SurfaceFit, Tx, col, el, row};
use std::{cell::OnceCell, time::Duration};

#[cfg(test)]
mod tests;

pub struct Media {
    pub(super) input: file_input::Model,
    pub(super) files: Uploads<Pixels>,
    pub(super) refused: String,
    scroll: scroll_area::Model,
    upload_due: f64,
    cropper: image_cropper::Model,
    /// Names the cropper. A new model only hears its size in an element with a new key.
    round: u32,
    /// Drawn when it first shows, like the slides.
    photo: OnceCell<Pixels>,
    pub(super) crop: Crop,
    slides: carousel::Model,
    pictures: OnceCell<[Pixels; 5]>,
    pub(super) page: usize,
}

impl Default for Media {
    fn default() -> Self {
        let photo = |at: usize| Some(paint(SCENES[at].1, [96, 64]));
        Self {
            input: file_input::Model::new("photos"),
            files: Uploads::new([
                ("harbor.jpg", 2_400_000, photo(1), Stage::Done),
                ("lighthouse.png", 4_100_000, photo(3), Stage::Runs(36)),
                ("dunes.jpg", 1_800_000, photo(2), Stage::Failed),
            ]),
            refused: String::new(),
            scroll: scroll_area::Model::new(),
            upload_due: 0.,
            cropper: image_cropper::Model::new("photo-0"),
            round: 0,
            photo: OnceCell::new(),
            crop: crop_options(Options::default()).largest(),
            slides: carousel::Model::new("slides"),
            pictures: OnceCell::new(),
            page: 0,
        }
    }
}

fn paint(scene: Scene, size: Size) -> Pixels {
    let [width, height] = size.map(u32::from);
    Pixels::from_rgba(width, height, scene.draw(size))
}

impl Media {
    pub fn round(&self) -> u32 {
        self.round
    }

    /// Move the uploads and the slides on.
    pub fn poll(&mut self, moves: bool, tx: &mut Tx) -> bool {
        let page = self.slides.poll(tx);
        self.page = page.unwrap_or(self.page);
        let now = tx.clock();
        let uploads = self.files.runs(moves) && tick(&mut self.upload_due, now, tx);
        if uploads {
            self.files.tick();
        }
        uploads || page.is_some()
    }

    /// Start again with these options. `before` is what showed until now.
    pub fn follow(&mut self, options: Options, before: u32) {
        self.round = before + 1;
        self.crop = crop_options(options).largest();
        self.cropper = image_cropper::Model::new(&format!("photo-{}", self.round));
        self.page = 0;
    }
}

pub fn file_input(s: &State) -> El {
    let rules = Rules::new()
        .accept(samples::PHOTO_TYPES)
        .multiple()
        .max_size(samples::PHOTO_SIZE);
    let field = FileInput::new("Photos")
        .description(samples::PHOTO_RULES)
        .rules(rules)
        .files(items(&s.media.files))
        .error(s.media.refused.as_str())
        .disabled(s.disabled)
        .on_remove(|s: &mut State, key, _| s.media.files.remove(key))
        .on_retry(|s, key, _| s.media.files.retry(key))
        .build(s.theme, &s.media.input, |s, chosen, tx| {
            s.media.refused = add(&mut s.media.files, chosen);
            tx.scroll_to_bottom("files");
        });
    let field = col()
        .w_full()
        .min_h(s.stage.get().1)
        .justify_center()
        .padding(SPACE.group)
        .child(field);
    ScrollArea::new(s.theme)
        .build("files", &s.media.scroll, field)
        .w(wide(s, 400.) + 2. * SPACE.group)
        .max_h(s.stage.get().1)
}

fn crop_options(options: Options) -> image_cropper::Options {
    image_cropper::Options {
        aspect: [Some(1.), None, Some(16. / 9.)][usize::from(options.pick(0)) % 3],
        min: [48, 48],
        ..image_cropper::Options::new(samples::PHOTO.map(u32::from))
    }
}

pub fn image_cropper(s: &State) -> El {
    let (media, t) = (&s.media, s.theme);
    let photo = media.photo.get_or_init(|| paint(DAY, samples::PHOTO));
    let round = s.options.pick(0) == 0;
    let options = image_cropper::Options {
        disabled: s.disabled,
        ..crop_options(s.options)
    };
    let key = format!("photo-{}", media.round);
    let cropper = ImageCropper::new(t, &key, "Profile picture", el().pixels(photo), options)
        .round(round)
        .build(
            &media.cropper,
            media.crop,
            |s: &mut State, event, tx: &mut Tx| {
                if let Some(asked) = s.media.cropper.on(event, s.media.crop, tx) {
                    s.media.crop = asked.accept(tx).crop;
                }
            },
        );
    // The crop as it is during a drag.
    let crop = media.cropper.crop(media.crop, options);
    let narrow = s.stage.get().0 < 480.;
    let result = cropped(s, photo, crop, if narrow { 64. } else { 104. });
    let numbers = samples::crop_text([crop.x, crop.y, crop.width, crop.height]);
    let numbers = numbers.map(|line| label(line, TYPE.small, t.muted));
    let side = if narrow { row() } else { col() };
    let side = side
        .center()
        .gap(SPACE.group)
        .child(
            row()
                .center()
                .h(if narrow { 64. } else { 104. })
                .child(result),
        )
        .child(col().gap(SPACE.tight).children(numbers));
    let stage = if narrow { col() } else { row() };
    stage
        .w(wide(s, 560.))
        .h((s.stage.get().1 - 2. * SPACE.group).min(360.))
        .center()
        .gap(SPACE.section)
        .child(
            col()
                .w_full()
                .h_full()
                .shrink()
                .min_w(0.)
                .min_h(0.)
                .child(cropper),
        )
        .child(side)
}

/// What is left of the photo, in a box with sides of at most `side`.
fn cropped(s: &State, photo: &Pixels, crop: Crop, side: f32) -> El {
    let at = [crop.x, crop.y].map(samples::length);
    let shape = [crop.width, crop.height].map(samples::length);
    let scale = side / shape[0].max(shape[1]);
    let whole = samples::PHOTO.map(|length| f32::from(length) * scale);
    let radius = if s.options.pick(0) == 0 {
        side / 2.
    } else {
        s.theme.radii.lg
    };
    let image = el()
        .pixels(photo)
        .absolute(-at[0] * scale, -at[1] * scale)
        .size(whole[0], whole[1]);
    el().key("cropped")
        .size(shape[0] * scale, shape[1] * scale)
        .radius(radius)
        .clip_rounded(radius)
        .role("img")
        .label("The cropped picture")
        .child(image)
}

pub fn carousel(s: &State, cx: &mut Cx<State>) -> El {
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
    let slide = |at: usize| {
        let name = label(SCENES[at].0, TYPE.small, t.ink);
        let name = row()
            .absolute(SPACE.stack, SPACE.stack)
            .px(SPACE.stack)
            .py(SPACE.tight)
            .radius(t.radii.md)
            .fill(t.surface)
            .child(name);
        col()
            .h(184.)
            .radius(t.radii.xl)
            .pixels_fit(&pictures[at], SurfaceFit::Fill)
            .child(name)
    };
    let carousel = carousel.build(&s.media.slides, cx, slide, |s: &mut State, page, _| {
        s.media.page = page;
    });
    carousel.w(wide(s, 520.))
}
