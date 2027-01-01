// SPDX-License-Identifier: MIT-0

//! A field that takes files from a dialog, a drop or the clipboard. Store a [`Model`]
//! in app state. The app keeps the files and uploads them.

use super::button::ButtonKind;
use super::controls::{ButtonSize, Controls};
use super::field::{Field, field_options};
use super::icons;
use super::progress::Progress;
use super::style::{Part, Theme, label, restyle};
use super::theme::{FOCUS, SPACE, TYPE, inner_radius};
use leno_rune::composer;
use leno_rune::file_input::{Options, Shown};
use rune::{Align, Color, El, Icon, LiveRegion, Pixels, SurfaceFit, Tx, col, icon, row};
use std::rc::Rc;

pub use leno_rune::file_input::{
    Chosen, FileInput as Model, Fit, Reason, Refused, Rules, format_size,
};

/// The dash of the drop area's edge and the space after it.
const DASH: [f32; 2] = [4.0, 3.0];

pub(crate) type Send<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

#[derive(Clone, Debug)]
enum Upload {
    Done,
    Runs(Option<f64>),
    Failed(String),
}

/// A file in the list below the drop area.
#[derive(Clone, Debug)]
#[must_use]
pub struct FileItem {
    key: String,
    name: String,
    size: Option<u64>,
    preview: Option<Pixels>,
    upload: Upload,
}

impl FileItem {
    /// `key` is unique in the list. Two files can have the same name.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            size: None,
            preview: None,
            upload: Upload::Done,
        }
    }

    /// Show the size, in bytes.
    pub fn size(mut self, bytes: u64) -> Self {
        self.size = Some(bytes);
        self
    }

    /// Show a picture in place of the symbol.
    pub fn preview(mut self, image: &Pixels) -> Self {
        self.preview = Some(image.clone());
        self
    }

    /// Show how much is uploaded, from 0 to 100, or `None` while that is unknown.
    /// Leave it out once the file is there.
    pub fn progress(mut self, percent: Option<f64>) -> Self {
        self.upload = Upload::Runs(percent);
        self
    }

    /// Show why the upload failed, with a button that tries again.
    pub fn failed(mut self, reason: impl Into<String>) -> Self {
        self.upload = Upload::Failed(reason.into());
        self
    }

    fn is_failed(&self) -> bool {
        matches!(self.upload, Upload::Failed(_))
    }

    fn detail(&self) -> String {
        let size = self.size.map(format_size);
        let words = match &self.upload {
            Upload::Done => None,
            Upload::Runs(_) => Some("Uploading".to_owned()),
            Upload::Failed(reason) => return reason.clone(),
        };
        let parts: Vec<String> = size.into_iter().chain(words).collect();
        parts.join(" · ")
    }
}

/// The files that a field shows, and what their buttons do.
pub(crate) struct Files<'a, S> {
    pub items: Vec<FileItem>,
    pub style: Option<Part<'a>>,
    pub remove: Option<Send<S>>,
    pub retry: Option<Send<S>>,
}

impl<S> Default for Files<'_, S> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            style: None,
            remove: None,
            retry: None,
        }
    }
}

/// Builder options of a field with [`Files`].
macro_rules! file_options {
    () => {
        /// Show a button that removes a file, by its key.
        pub fn on_remove(mut self, send: impl Fn(&mut S, &str, &mut rune::Tx) + 'static) -> Self {
            self.files.remove = Some(std::rc::Rc::new(send));
            self
        }

        /// Show a button on failed files that uploads them again, by their key.
        pub fn on_retry(mut self, send: impl Fn(&mut S, &str, &mut rune::Tx) + 'static) -> Self {
            self.files.retry = Some(std::rc::Rc::new(send));
            self
        }

        /// Restyle every file.
        pub fn style_file(mut self, style: super::style::Part<'a>) -> Self {
            self.files.style = Some(style);
            self
        }
    };
}
pub(crate) use file_options;

/// What to say while files are over a field.
pub(crate) fn verdict(rules: &Rules, over: Fit) -> String {
    match over {
        Fit::All => "Drop to add".into(),
        Fit::Some => "Some of these files can’t be added".into(),
        Fit::None(reason) => rules.explain(reason),
    }
}

/// The edge, the tint and the ink of a field while files are over it.
pub(crate) fn verdict_colors(t: &Theme, over: Fit) -> (Color, Color, Color) {
    match over {
        Fit::All | Fit::Some => (t.focus, t.item_highlight, t.ink),
        Fit::None(_) => (t.field_error, t.error_soft, t.error),
    }
}

/// A labelled drop area with the chosen files below it.
#[must_use]
pub struct FileInput<'a, S> {
    field: Field<'a>,
    box_style: Option<Part<'a>>,
    rules: Rules,
    files: Files<'a, S>,
    prompt: Option<String>,
}

impl<'a, S: 'static> FileInput<'a, S> {
    /// The parts derive their keys from the key of the [`Model`].
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            field: Field::new("", name),
            box_style: None,
            rules: Rules::new(),
            files: Files::default(),
            prompt: None,
        }
    }

    field_options!();
    file_options!();

    /// Which files to take. The default is one file of any type and size.
    pub fn rules(mut self, rules: Rules) -> Self {
        self.rules = rules;
        self
    }

    /// The files the app holds, in order.
    pub fn files(mut self, files: impl IntoIterator<Item = FileItem>) -> Self {
        self.files.items = files.into_iter().collect();
        self
    }

    /// Replace the text in the drop area.
    pub fn prompt(mut self, text: impl Into<String>) -> Self {
        self.prompt = Some(text.into());
        self
    }

    /// Restyle the drop area.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// `on_choose` gets the files that fit the rules, and the ones that do not with the
    /// reason. Pass the reason to [`FileInput::error`].
    pub fn build(
        mut self,
        theme: Theme,
        model: &Model,
        on_choose: impl Fn(&mut S, Chosen, &mut Tx) + 'static,
    ) -> El {
        let t = self.field.resolve(&theme);
        // The label focuses the button, and the button has the description.
        self.field.key = model.choose_key();
        let keys: Vec<String> = self
            .files
            .items
            .iter()
            .map(|file| file.key.clone())
            .collect();
        let options = Options {
            rules: self.rules.clone(),
            files: &keys,
            disabled: self.field.disabled,
            home: None,
        };
        let shown = model.bind(options, on_choose);
        let list = (!self.files.items.is_empty()).then(|| {
            let list = col().label("Files").w_full().gap(SPACE.stack);
            shown.list(list.children(self.files.rows(&t, &shown)))
        });
        let control = col()
            .w_full()
            .min_w(0.0)
            .gap(SPACE.stack)
            .child(self.area(&t, model, &shown))
            .children(list);
        let root = col().label(self.field.name()).w_full().min_w(0.0);
        shown.field(root).child(self.field.stack(&t, control))
    }

    fn prompt_text(&self, over: Option<Fit>) -> String {
        over.map_or_else(|| self.idle_prompt(), |over| verdict(&self.rules, over))
    }

    fn idle_prompt(&self) -> String {
        let several = if self.rules.is_multiple() {
            "Drop files here, or click to browse"
        } else {
            "Drop a file here, or click to browse"
        };
        self.prompt.clone().unwrap_or_else(|| several.into())
    }

    fn area(&self, t: &Theme, model: &Model, shown: &Shown<S>) -> El {
        let (over, m) = (model.dragged(), t.sizes().file_input);
        let (edge, tint, ink) = match over {
            Some(over) => verdict_colors(t, over),
            None if self.field.invalid() => (t.field_error, t.transparent, t.ink),
            None => (t.border, t.transparent, t.ink),
        };
        let refused = matches!(over, Some(Fit::None(_)));
        let symbol = if refused { t.error } else { t.muted };
        let words = label(self.prompt_text(over), t.control().font, ink)
            .wrap()
            .align(Align::Center);
        let choose = row()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .radius(t.radii.xl)
            .label(self.idle_prompt())
            .focus_ring(FOCUS.width, -FOCUS.width, t.focus);
        let area = col()
            .key(format!("{}-area", model.key()))
            .w_full()
            .center()
            .gap(SPACE.inline)
            .padding(m.padding)
            .radius(t.radii.xl)
            .fill(t.field)
            .gradient(tint, tint)
            .border(1.0, edge)
            .child(
                icon(&icons::UPLOAD_SIMPLE, m.icon)
                    .color(symbol)
                    .a11y_hidden(),
            )
            .child(words.a11y_hidden());
        let area = if over.is_none() {
            area.border_dash(DASH[0], DASH[1])
        } else {
            area
        };
        let area = if over.is_none() && !self.field.disabled {
            area.hover_tracks_bounds().hover(t.hover)
        } else {
            area
        };
        let choose = shown.choose(self.field.describe(choose));
        shown.area(restyle(area, self.box_style)).child(choose)
    }
}

impl<S: 'static> Files<'_, S> {
    /// The key and the upload of each file.
    pub fn uploads(&self) -> Vec<(String, composer::Upload)> {
        let upload = |file: &FileItem| match file.upload {
            Upload::Done => composer::Upload::Done,
            Upload::Runs(_) => composer::Upload::Running,
            Upload::Failed(_) => composer::Upload::Failed,
        };
        let files = self.items.iter();
        files.map(|file| (file.key.clone(), upload(file))).collect()
    }

    pub fn rows(&self, t: &Theme, shown: &Shown<S>) -> Vec<El> {
        let files = self.items.iter();
        files.map(|file| self.row(t, file, shown)).collect()
    }

    fn row(&self, t: &Theme, file: &FileItem, shown: &Shown<S>) -> El {
        let m = t.sizes().file_input;
        let failed = file.is_failed();
        let (edge, tint) = if failed {
            (t.error_edge, t.error_soft)
        } else {
            (t.border, t.transparent)
        };
        let detail = file.detail();
        let row = row()
            .label(file.name.as_str())
            .center_y()
            .w_full()
            .min_w(0.0)
            .gap(m.gap)
            .padding(m.inset)
            .radius(t.radii.xl)
            .fill(t.field)
            .gradient(tint, tint)
            .border(1.0, edge);
        let row = if failed || detail.is_empty() {
            row
        } else {
            row.description(detail.as_str())
        };
        let row = row
            .child(media(t, file))
            .child(words(t, file, &detail))
            .children(self.actions(t, file, shown));
        let row = restyle(row, self.style);
        match self.remove.clone() {
            Some(remove) => {
                let key = file.key.clone();
                shown.item(row, &file.key, move |s, tx| remove(s, &key, tx))
            }
            None => row.role("listitem"),
        }
    }

    fn actions(&self, t: &Theme, file: &FileItem, shown: &Shown<S>) -> Vec<El> {
        let controls = Controls::new(*t).button_size(ButtonSize::Xs);
        // The binding gives each button its key.
        let button = |name: String, icon: &'static Icon| {
            controls.symbol_button("", &name, ButtonKind::Ghost, icon)
        };
        let act = |send: &Send<S>| {
            let (key, send) = (file.key.clone(), send.clone());
            move |s: &mut S, tx: &mut Tx| send(s, &key, tx)
        };
        let retry = self.retry.as_ref().filter(|_| file.is_failed());
        let retry = retry.map(|retry| {
            let name = format!("Try {} again", file.name);
            let face = button(name, &icons::ARROW_CLOCKWISE);
            shown.retry(face, &file.key, act(retry))
        });
        let remove = self.remove.as_ref().map(|remove| {
            let face = button(format!("Remove {}", file.name), &icons::X);
            shown.remove(face, &file.key, act(remove))
        });
        retry.into_iter().chain(remove).collect()
    }
}

fn words(t: &Theme, file: &FileItem, detail: &str) -> El {
    let name = label(file.name.as_str(), t.control().font, t.ink);
    let root = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(SPACE.tight)
        .child(name.truncate().a11y_hidden());
    let line = |color| label(detail, TYPE.small, color).truncate();
    match &file.upload {
        Upload::Done if detail.is_empty() => root,
        Upload::Done => root.child(line(t.muted).a11y_hidden()),
        Upload::Failed(_) => root.child(line(t.error).live_region(LiveRegion::Polite)),
        Upload::Runs(percent) => {
            let name = format!("Uploading {}", file.name);
            let bar = Progress::new(*t, &name, *percent).build();
            root.child(line(t.muted).a11y_hidden())
                .child(col().w_full().pt(SPACE.tight).child(bar))
        }
    }
}

fn media(t: &Theme, file: &FileItem) -> El {
    let m = t.sizes().file_input;
    let (back, ink) = if file.is_failed() {
        (t.error_soft, t.error)
    } else {
        (t.hover, t.muted)
    };
    let tile = row()
        .size(m.media, m.media)
        .center()
        .radius(inner_radius(t.radii.xl, m.inset));
    if let Some(image) = &file.preview {
        return tile.pixels_fit(image, SurfaceFit::Fill).a11y_hidden();
    }
    tile.fill(back).child(
        icon(&icons::FILE, t.control().icon)
            .color(ink)
            .a11y_hidden(),
    )
}
