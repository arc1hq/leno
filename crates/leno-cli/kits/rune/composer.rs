// SPDX-License-Identifier: MIT-0

//! The box people write a message in, for chats, comments and prompts. Store a
//! [`Model`] in app state. The app keeps the files and the messages.

use super::button::ButtonKind;
use super::controls::{ButtonSize, Controls};
use super::field::Field;
use super::field_box::{Look, field_box};
use super::file_input::{
    Chosen, FileItem, Files, Fit, Rules, file_options, verdict, verdict_colors,
};
use super::icons;
use super::style::{Part, Theme, disable_if, label, restyle};
use super::textarea::text;
use super::theme::{DISABLED, Density, SPACE};
use super::token_input::{IconOf, TokenText, chips};
use leno_rune::composer::{Options, Shown};
use rune::{Align, El, ScrollSpec, Tx, col, row};

pub use leno_rune::composer::Composer as Model;

type Choose<S> = Box<dyn Fn(&mut S, Chosen, &mut Tx)>;
type Stop<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// A text field that grows with its text, with files above it and buttons below.
#[must_use]
pub struct Composer<'a, S> {
    field: Field<'a>,
    box_style: Option<Part<'a>>,
    hint: String,
    rows: Option<u16>,
    enter_adds_line: bool,
    icon: Option<IconOf<'a>>,
    bind: Option<Part<'a>>,
    start: Vec<El>,
    rules: Option<Rules>,
    files: Files<'a, S>,
    choose: Option<Choose<S>>,
    stop: Option<Stop<S>>,
}

impl<'a, S: 'static> Composer<'a, S> {
    /// The name is for assistive technology. Put a [`Field`] around the composer to show
    /// a label. The parts derive their keys from the key of the [`Model`].
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            field: Field::new("", name),
            box_style: None,
            hint: String::new(),
            rows: None,
            enter_adds_line: false,
            icon: None,
            bind: None,
            start: Vec::new(),
            rules: None,
            files: Files::default(),
            choose: None,
            stop: None,
        }
    }

    file_options!();

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.hint = text.into();
        self
    }

    /// Help shown under the box.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.field = self.field.description(text);
        self
    }

    /// Mark the box invalid and show this in place of the description, such as why a
    /// file was refused.
    pub fn error(mut self, text: impl Into<String>) -> Self {
        self.field = self.field.error(text);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.field = self.field.density(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field = self.field.disabled(disabled);
        self
    }

    /// The most lines that show. Longer text scrolls.
    pub fn max_rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    /// Let Enter add a line, and Cmd+Enter or Ctrl+Enter send. Without it Enter sends,
    /// and Shift+Enter adds a line.
    pub fn enter_adds_line(mut self, adds: bool) -> Self {
        self.enter_adds_line = adds;
        self
    }

    /// Draw a glyph before the label of a token, such as one for each kind.
    pub fn icon(mut self, icon: IconOf<'a>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Bind more to the text, such as a trigger menu.
    pub fn bind(mut self, bind: Part<'a>) -> Self {
        self.bind = Some(bind);
        self
    }

    /// Add a control of your own to the start of the row below the text. Disable it
    /// yourself when you disable the composer.
    pub fn start(mut self, control: El) -> Self {
        self.start.push(control);
        self
    }

    /// Take files by button, drop and paste, and show the ones that the app holds.
    /// `on_choose` gets the files that fit the rules, and the ones that do not with the
    /// reason. Pass the reason to [`Composer::error`].
    pub fn files(
        mut self,
        rules: Rules,
        files: impl IntoIterator<Item = FileItem>,
        on_choose: impl Fn(&mut S, Chosen, &mut Tx) + 'static,
    ) -> Self {
        self.rules = Some(rules);
        self.files.items = files.into_iter().collect();
        self.choose = Some(Box::new(on_choose));
        self
    }

    /// While `answering`, the send button is a stop button that calls `on_stop`, and no
    /// message is sent.
    pub fn answering(
        mut self,
        answering: bool,
        on_stop: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.stop = answering.then(|| Box::new(on_stop) as Stop<S>);
        self
    }

    /// Restyle the box.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Restyle the description or error below the box.
    pub fn style_message(mut self, style: Part<'a>) -> Self {
        self.field = self.field.style_message(style);
        self
    }

    /// `get` returns the same composer as `model`. `on_send` returns whether the app
    /// accepts the message. The text clears only then, and the app clears its files.
    pub fn build(
        mut self,
        theme: Theme,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + 'static,
        on_send: impl Fn(&mut S, TokenText, &mut Tx) -> bool + 'static,
    ) -> El {
        let t = self.field.resolve(&theme);
        model.key().clone_into(&mut self.field.key);
        let choose = self.choose.take();
        let options = Options {
            rules: self.rules.clone(),
            files: &self.files.uploads(),
            answering: self.stop.is_some(),
            disabled: self.field.disabled,
            enter_adds_line: self.enter_adds_line,
        };
        let on_choose = move |s: &mut S, chosen, tx: &mut Tx| {
            if let Some(choose) = &choose {
                choose(s, chosen, tx);
            }
        };
        let shown = model.bind(options, get, on_send, on_choose);
        let m = t.metrics.composer;
        let look = Look {
            focused: model.edit().focused,
            invalid: self.field.invalid(),
            disabled: self.field.disabled,
        };
        let line = col().min_w(0.0).gap(m.gap).padding(m.inset);
        let surface = field_box(&t, line, model.key(), look)
            .label(self.field.name())
            .radius(t.radii.xl);
        // Each part dims itself, and your own controls in the box stay as they are.
        let surface = if self.field.disabled {
            let edge = t.field_edge;
            surface.border(1.0, edge.alpha(edge.a * DISABLED))
        } else {
            surface
        };
        let surface = restyle(surface, self.box_style)
            .children(self.attached(&t, &shown))
            .child(self.text(&t, model, &shown))
            .child(self.bar(&t, &shown))
            .children(model.dragged().map(|over| self.veil(&t, over)));
        let message = self.field.message_line(&t);
        col()
            .w_full()
            .min_w(0.0)
            .gap(SPACE.inline)
            .child(shown.field(surface))
            .children(message.map(|line| disable_if(line, self.field.disabled)))
    }

    fn attached(&self, t: &Theme, shown: &Shown<S>) -> Option<El> {
        if self.files.items.is_empty() {
            return None;
        }
        // Small items leave the room to the text.
        let t = t.with_density(Density::Compact);
        let m = t.metrics.composer;
        let rows = self.files.rows(&t, shown.files());
        let rows = rows.into_iter().map(|row| row.w(m.file).shrink());
        let list = row().label("Files").w_full().flex_wrap().gap(m.gap);
        let list = shown.files().list(list).children(rows);
        Some(disable_if(list, self.field.disabled))
    }

    fn text(&mut self, t: &Theme, model: &Model, shown: &Shown<S>) -> El {
        let (font, m) = (t.sizes().field, t.metrics.composer);
        let rows = f32::from(self.rows.unwrap_or(m.rows));
        let editor = text(t, model.edit(), std::mem::take(&mut self.hint));
        let editor = chips(t, editor, model.edit(), self.icon);
        let editor = self.field.describe(editor.label(self.field.name()));
        let viewport = col()
            .key(format!("{}-scroll", model.key()))
            .w_full()
            .min_h(font.line_height)
            .max_h(font.line_height * rows)
            .scroll(ScrollSpec::default())
            .child(restyle(shown.text(editor), self.bind));
        let around = col()
            // Files that come and go above it leave its scroll position.
            .key(format!("{}-text", model.key()))
            .w_full()
            .px(SPACE.tight)
            .pt(SPACE.tight)
            .child(viewport);
        disable_if(around, self.field.disabled)
    }

    fn bar(&mut self, t: &Theme, shown: &Shown<S>) -> El {
        let size = match t.density {
            Density::Regular => ButtonSize::Sm,
            Density::Compact => ButtonSize::Xs,
        };
        let controls = Controls::new(*t).button_size(size);
        // The binding gives each button its key.
        let attach = self.rules.is_some().then(|| {
            let (kind, symbol) = (ButtonKind::Ghost, &icons::PAPERCLIP);
            let controls = controls.disabled(self.field.disabled);
            let face = controls.symbol_button("", "Attach files", kind, symbol);
            shown.files().choose(face)
        });
        let stop = self.stop.take();
        let (name, symbol) = match stop {
            Some(_) => ("Stop", &icons::STOP_FILL),
            None => ("Send", &icons::ARROW_UP),
        };
        let controls = controls.status(shown.status());
        let face = controls.symbol_button("", name, ButtonKind::Primary, symbol);
        let on_stop = move |s: &mut S, tx: &mut Tx| {
            if let Some(stop) = &stop {
                stop(s, tx);
            }
        };
        let start = row()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .gap(SPACE.tight)
            .children(attach)
            .children(std::mem::take(&mut self.start));
        row()
            .key(format!("{}-bar", self.field.key))
            .w_full()
            .align_y(Align::End)
            .gap(t.metrics.composer.gap)
            .child(start)
            .child(shown.action(face, on_stop))
    }

    /// Covers the box while files are over it.
    fn veil(&self, t: &Theme, over: Fit) -> El {
        let (edge, tint, ink) = verdict_colors(t, over);
        let words = self.rules.as_ref().map(|rules| {
            label(verdict(rules, over), t.control().font, ink)
                .wrap()
                .align(Align::Center)
        });
        let tinted = row()
            .w_full()
            .h_full()
            .center()
            .px(t.metrics.composer.inset)
            .radius(t.radii.xl)
            .fill(t.field)
            .gradient(tint, tint)
            .border(1.0, edge)
            .children(words);
        col()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .radius(t.radii.xl)
            .fill(t.bg)
            .child(tinted)
            .a11y_hidden()
    }
}
