// SPDX-License-Identifier: MIT-0

//! A field that takes files from a dialog, a drop or the clipboard. Store a [`Model`]
//! in the view. The app keeps the files and uploads them.

use std::rc::Rc;

use gpui::{
    App, Div, Hsla, ImageSource, ObjectFit, Role, SharedString, Stateful, StyleRefinement, Window,
    div, img, prelude::*, px,
};
pub use leno_gpui::file_input::{
    Chosen, FileInput as Model, Fit, Picked, Reason, Refused, Rules, Source, format_size,
};
use leno_gpui::{
    composer,
    file_input::{Options, Shown},
    input::describe,
};

use super::{
    button::{ButtonKind, overlay},
    controls::{ButtonSize, Controls},
    field::{Field, field_options},
    icons::{self, Icon},
    progress::Progress,
    style::{Theme, restyle, ring, typography},
    theme::{DISABLED, FOCUS, SPACE, TYPE, inner_radius},
};

type Send = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(Clone, Debug)]
enum Upload {
    Done,
    Runs(Option<f64>),
    Failed(SharedString),
}

/// A file in the list below the drop area.
#[derive(Clone)]
#[must_use]
pub struct FileItem {
    key: SharedString,
    name: SharedString,
    size: Option<u64>,
    preview: Option<ImageSource>,
    upload: Upload,
}

impl FileItem {
    /// `key` is unique in the list. Two files can have the same name.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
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

    /// Show a picture in place of the symbol, such as the path of an image.
    pub fn preview(mut self, image: impl Into<ImageSource>) -> Self {
        self.preview = Some(image.into());
        self
    }

    /// Show how much is uploaded, from 0 to 100, or `None` while that is unknown.
    /// Leave it out once the file is there.
    pub fn progress(mut self, percent: Option<f64>) -> Self {
        self.upload = Upload::Runs(percent);
        self
    }

    /// Show why the upload failed, with a button that tries again.
    pub fn failed(mut self, reason: impl Into<SharedString>) -> Self {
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
            Upload::Failed(reason) => return reason.to_string(),
        };
        let parts: Vec<String> = size.into_iter().chain(words).collect();
        parts.join(" · ")
    }
}

/// The files that a field shows, and what their buttons do.
#[derive(Default)]
pub(crate) struct Files {
    pub items: Vec<FileItem>,
    pub style: StyleRefinement,
    pub remove: Option<Send>,
    pub retry: Option<Send>,
    pub disabled: bool,
}

/// Builder options of a field with [`Files`].
macro_rules! file_options {
    () => {
        /// Show a button that removes a file, by its key.
        pub fn on_remove(
            mut self,
            send: impl Fn(&str, &mut gpui::Window, &mut gpui::App) + 'static,
        ) -> Self {
            self.files.remove = Some(std::rc::Rc::new(send));
            self
        }

        /// Show a button on failed files that uploads them again, by their key.
        pub fn on_retry(
            mut self,
            send: impl Fn(&str, &mut gpui::Window, &mut gpui::App) + 'static,
        ) -> Self {
            self.files.retry = Some(std::rc::Rc::new(send));
            self
        }

        /// Restyle every file.
        pub fn style_file(
            mut self,
            style: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
        ) -> Self {
            self.files.style = style(self.files.style);
            self
        }
    };
}
pub(crate) use file_options;

/// A labelled drop area with the chosen files below it.
#[must_use]
pub struct FileInput {
    field: Field,
    box_style: StyleRefinement,
    rules: Rules,
    files: Files,
    prompt: Option<SharedString>,
}

impl FileInput {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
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
    pub fn prompt(mut self, text: impl Into<SharedString>) -> Self {
        self.prompt = Some(text.into());
        self
    }

    /// `on_choose` gets the files that fit the rules, and the ones that do not with the
    /// reason. Pass the reason to [`FileInput::error`].
    pub fn build(
        mut self,
        theme: Theme,
        model: &Model,
        on_choose: impl Fn(&Chosen, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        self.files.disabled = self.field.disabled;
        let keys: Vec<_> = self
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
        let shown = model.bind(options, on_choose, window, cx);
        let area = self.area(&t, model.dragged(), &shown);
        let list = (!self.files.items.is_empty()).then(|| {
            let key = &self.field.key;
            let rows = self.files.rows(&t, key, &shown, window, cx);
            let list = list(key).flex().flex_col().gap(px(SPACE.stack));
            shown.list(list).children(rows)
        });
        let root = div()
            .debug_selector(|| self.field.key.to_string())
            .id(self.field.key.clone())
            .aria_label(self.field.name.clone())
            .w_full()
            .min_w_0();
        let control = div()
            .flex()
            .flex_col()
            .gap(px(SPACE.stack))
            .child(area)
            .children(list);
        let field = self.field.focus(model.focus_handle());
        div()
            .w_full()
            .min_w_0()
            .child(shown.field(root).child(field.frame(&t, control)))
    }

    fn prompt_text(&self, over: Option<Fit>) -> SharedString {
        over.map_or_else(|| self.idle_prompt(), |over| verdict(&self.rules, over))
    }

    fn idle_prompt(&self) -> SharedString {
        let several = if self.rules.is_multiple() {
            "Drop files here, or click to browse"
        } else {
            "Drop a file here, or click to browse"
        };
        self.prompt.clone().unwrap_or_else(|| several.into())
    }

    fn area(&self, t: &Theme, over: Option<Fit>, shown: &Shown) -> Stateful<Div> {
        let (field, m) = (&self.field, t.sizes().file_input);
        let refused = matches!(over, Some(Fit::None(_)));
        let (edge, fill, ink) = match over {
            Some(over) => verdict_colors(t, over),
            None if field.error.is_empty() => (t.border, t.transparent, t.ink),
            None => (t.field_error, t.transparent, t.ink),
        };
        let radius = px(t.radii.xl);
        let name = field.key.clone();
        let choose = div()
            .debug_selector(|| format!("{name}-choose"))
            .id("choose")
            .aria_label(self.idle_prompt())
            .map(|el| {
                let words = describe("", field.required, &field.error, &field.description);
                if words.is_empty() {
                    el
                } else {
                    el.aria_description(words)
                }
            })
            .absolute()
            .inset_0()
            .rounded(radius)
            .focus_visible(|s| s.shadow(vec![ring(t.focus, FOCUS.width).inset()]));
        let area = div()
            .debug_selector(|| format!("{name}-area"))
            .id("area")
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(SPACE.inline))
            .p(px(m.padding))
            .rounded(radius)
            .border_1()
            .border_color(edge)
            .when(over.is_none(), Styled::border_dashed)
            .bg(overlay(t.field, fill))
            .when(field.disabled, |el| el.opacity(DISABLED))
            .when(over.is_none() && !field.disabled, |el| {
                el.hover(|s| s.bg(overlay(t.field, t.hover)))
            })
            .child(icons::UPLOAD.draw(m.icon, if refused { t.error } else { t.muted }))
            .child(
                typography(div(), t.control().font)
                    .text_center()
                    .text_color(ink)
                    .child(self.prompt_text(over)),
            );
        shown
            .area(restyle(area, &self.box_style))
            .child(shown.choose(choose))
    }
}

/// Whether the files being dragged would be taken, in words.
pub(crate) fn verdict(rules: &Rules, over: Fit) -> SharedString {
    match over {
        Fit::All => "Drop to add".into(),
        Fit::Some => "Some of these files can’t be added".into(),
        Fit::None(reason) => rules.explain(reason).into(),
    }
}

/// The edge, the tint and the text over which files are dragged.
pub(crate) fn verdict_colors(t: &Theme, over: Fit) -> (Hsla, Hsla, Hsla) {
    match over {
        Fit::All | Fit::Some => (t.focus, t.item_highlight, t.ink),
        Fit::None(_) => (t.field_error, t.error_soft, t.error),
    }
}

/// The element around the files of the field with this key.
pub(crate) fn list(key: &SharedString) -> Stateful<Div> {
    div().id(format!("{key}-files")).aria_label("Files")
}

impl Files {
    /// The key and the upload of each file.
    pub fn uploads(&self) -> Vec<(SharedString, composer::Upload)> {
        let upload = |file: &FileItem| match file.upload {
            Upload::Done => composer::Upload::Done,
            Upload::Runs(_) => composer::Upload::Running,
            Upload::Failed(_) => composer::Upload::Failed,
        };
        let files = self.items.iter();
        files.map(|file| (file.key.clone(), upload(file))).collect()
    }

    /// The files of the field with this key.
    pub fn rows(
        &self,
        t: &Theme,
        key: &SharedString,
        shown: &Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Stateful<Div>> {
        let files = self.items.iter();
        files
            .map(|file| {
                let id = SharedString::from(format!("{key}-file-{}", file.key));
                self.row(t, file, &id, shown, window, cx)
            })
            .collect()
    }

    fn row(
        &self,
        t: &Theme,
        file: &FileItem,
        id: &SharedString,
        shown: &Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let m = t.sizes().file_input;
        let failed = file.is_failed();
        let detail = SharedString::from(file.detail());
        let (edge, tint) = if failed {
            (t.error_edge, t.error_soft)
        } else {
            (t.border, t.transparent)
        };
        let back = overlay(t.field, tint);
        let [edge, back] = if self.disabled {
            [edge, back].map(|color| color.opacity(DISABLED))
        } else {
            [edge, back]
        };
        let dim = |part: Div| part.when(self.disabled, |el| el.opacity(DISABLED));
        let row = div()
            .debug_selector(|| id.to_string())
            .id(id.clone())
            .aria_label(file.name.clone())
            .when(!failed && !detail.is_empty(), |el| {
                el.aria_description(detail.clone())
            })
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(m.gap))
            .p(px(m.inset))
            .rounded(px(t.radii.xl))
            .border_1()
            .border_color(edge)
            .bg(back)
            .child(dim(media(t, file)))
            .child(dim(Self::words(t, file, detail, id, window, cx)))
            .children(self.actions(t, file, id, shown));
        let row = restyle(row, &self.style);
        match self.remove.clone() {
            Some(remove) => {
                let key = file.key.clone();
                shown.item(row, &file.key, move |window, cx| remove(&key, window, cx))
            }
            None => row.role(Role::ListItem),
        }
    }

    fn words(
        t: &Theme,
        file: &FileItem,
        detail: SharedString,
        id: &SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let line = |color: Hsla| typography(div(), TYPE.small).truncate().text_color(color);
        let detail = (!detail.is_empty()).then(|| match &file.upload {
            Upload::Failed(reason) => line(t.error)
                .id("reason")
                .role(Role::Alert)
                .aria_label(reason.clone())
                .child(detail)
                .into_any_element(),
            Upload::Done | Upload::Runs(_) => line(t.muted).child(detail).into_any_element(),
        });
        let bar = match file.upload {
            Upload::Runs(percent) => {
                let name = format!("Uploading {}", file.name);
                let bar = Progress::new(*t, name, percent).build(id.clone(), window, cx);
                Some(div().pt(px(SPACE.tight)).child(bar))
            }
            Upload::Done | Upload::Failed(_) => None,
        };
        let name = typography(div(), t.control().font)
            .truncate()
            .text_color(t.ink)
            .child(file.name.clone());
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(SPACE.tight))
            .child(name)
            .children(detail)
            .children(bar)
    }

    fn actions(
        &self,
        t: &Theme,
        file: &FileItem,
        id: &SharedString,
        shown: &Shown,
    ) -> Vec<Stateful<Div>> {
        let button = |part: &str, label: String, icon: &'static Icon| {
            Controls::new(*t)
                .button_size(ButtonSize::Xs)
                .disabled(self.disabled)
                .symbol_button(format!("{id}-{part}"), label, ButtonKind::Ghost, |side| {
                    icon.draw(side, t.ink).into_any_element()
                })
        };
        let act = |send: &Send| {
            let (key, send) = (file.key.clone(), send.clone());
            move |window: &mut Window, cx: &mut App| send(&key, window, cx)
        };
        let retry = self
            .retry
            .as_ref()
            .filter(|_| file.is_failed())
            .map(|retry| {
                let label = format!("Try {} again", file.name);
                let face = button("retry", label, &icons::ARROW_CLOCKWISE);
                shown.retry(face, &file.key, act(retry))
            });
        let remove = self.remove.as_ref().map(|remove| {
            let face = button("remove", format!("Remove {}", file.name), &icons::X);
            shown.remove(face, &file.key, act(remove))
        });
        retry.into_iter().chain(remove).collect()
    }
}

fn media(t: &Theme, file: &FileItem) -> Div {
    let m = t.sizes().file_input;
    let (back, ink) = if file.is_failed() {
        (t.error_soft, t.error)
    } else {
        (t.hover, t.muted)
    };
    let radius = px(inner_radius(t.radii.xl, m.inset));
    let side = t.control().icon;
    let symbol = move || icons::FILE.draw(side, ink).into_any_element();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(m.media))
        .rounded(radius)
        .bg(back)
        .map(|el| match file.preview.clone() {
            Some(image) => el.child(
                img(image)
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(symbol),
            ),
            None => el.child(symbol()),
        })
}
