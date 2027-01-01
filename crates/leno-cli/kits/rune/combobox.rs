// SPDX-License-Identifier: MIT-0

//! A text field that filters a list of options.

use super::field::{Field, field_options};
use super::field_box::{Look, affix, field_box, field_line};
use super::icons;
use super::list_row::LIST_GAP;
use super::options::{Below, Loads, Options, frame, loading_options, option};
use super::popup::{self, surface};
use super::spinner::Spinner;
use super::style::{Part, Theme, feedback, label, restyle, text_style};
use super::theme::{FOCUS, SPACE};
use leno_rune::{
    async_options::{Notice, RETRY},
    button::Status,
    combobox,
    label::Label,
};
use rune::{Align, Color, El, Shadow, Side, Tx, col, icon, row, text_input};

pub use leno_rune::{
    combobox::{Input, Item, Matching, Model, Row},
    listbox::Mode,
};

/// A field with a list of options. Several choices show as chips.
#[must_use]
pub struct Combobox<'a> {
    field: Field<'a>,
    options: Options<'a>,
    placeholder: String,
    clear: Option<String>,
    chevron: bool,
    box_style: Option<Part<'a>>,
    list_style: Option<Part<'a>>,
    chip_style: Option<Part<'a>>,
}

impl<'a> Combobox<'a> {
    /// The label and message derive their keys as in [`Field::new`]. The other
    /// parts use `{key}-box`, `{key}-list`, `{key}-clear` and `{key}-toggle`.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            field: Field::new(key, name),
            options: Options {
                empty: "No matches",
                ..Options::default()
            },
            placeholder: String::new(),
            clear: None,
            chevron: true,
            box_style: None,
            list_style: None,
            chip_style: None,
        }
    }

    pub(crate) fn suggestions(mut self) -> Self {
        self.chevron = false;
        self.options.empty = "";
        self
    }

    /// Name the groups that [`Row::Label`] and [`Item::group`] refer to by index.
    pub fn groups(mut self, names: &'a [&'a str]) -> Self {
        self.options.groups = names;
        self
    }

    /// Show a hint while nothing is typed or chosen.
    pub fn placeholder(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = hint.into();
        self
    }

    /// Show this text when no option matches. The list hides if it is empty.
    pub fn empty(mut self, text: &'a str) -> Self {
        self.options.empty = text;
        self
    }

    /// Add a button with this accessible name that removes the choice and the text.
    pub fn clear(mut self, name: impl Into<String>) -> Self {
        self.clear = Some(name.into());
        self
    }

    /// Restyle the box around the text.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Restyle the popup list.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.options.style = Some(style);
        self
    }

    /// Restyle every chip.
    pub fn style_chip(mut self, style: Part<'a>) -> Self {
        self.chip_style = Some(style);
        self
    }

    field_options!();
    loading_options!();

    /// Mount inside an overlay root. `get` must return the same model as
    /// `model`. Pass every input to [`Model::on`] with the same key and rows.
    /// Close the model when disabling the field.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = self.field.resolve(&theme);
        let disabled = self.field.disabled;
        let (label_key, target) = self.field.label();
        let look = Look {
            focused: model.edit().focused,
            invalid: self.field.invalid(),
            disabled,
        };
        let multiple = model.mode() == Mode::Multiple;
        let line = if multiple {
            row().center_y().min_h(theme.control().height)
        } else {
            field_line(&theme)
        };
        let mut line = field_box(&theme, line, target, look)
            .key(format!("{target}-box"))
            .pr(SPACE.tight);
        if !disabled {
            line = combobox::around(line, target, model, send.clone());
        }
        let editor = self.editor(&theme, model, multiple);
        let editor = Label {
            key: &label_key,
            target,
        }
        .control(self.field.describe(editor));
        let list = if model.is_open() && !disabled {
            self.list(&theme, model, rows, get.clone(), &send)
        } else {
            None
        };
        let editor = combobox::control(editor, target, model, list.is_some(), get, send.clone());
        line = line.child(if multiple {
            self.chips(&theme, model, rows, editor, &send)
        } else {
            editor
        });
        if model.notice() == Notice::Loading && !model.shown(rows).empty() {
            // Options of the last search stay in the list until the next ones come.
            line = line.child(Spinner::new(theme).build(&format!("{target}-busy")));
        }
        if let Some(name) = &self.clear
            && !disabled
            && model.shows_clear()
        {
            let key = format!("{target}-clear");
            let face = affix(&theme, &key, name, &icons::X);
            let press = combobox::action(face, target, Input::ClearPress, send.clone());
            // Leaving the text drops a search and this button with it, so Tab goes past.
            let press = if model.is_searching() {
                press.tab_index(-1)
            } else {
                press
            };
            line = line.focus_within_ring_except(&key).child(press);
        }
        if self.chevron {
            let face = affix(&theme, &format!("{target}-toggle"), "", &icons::CARET_DOWN);
            let press = combobox::action(face, target, Input::TriggerPress, send.clone());
            line = line.child(press.focusable(false).a11y_hidden());
        }
        let root = col().w_full().child(restyle(line, self.box_style));
        let root = root.children(self.options.voice(target, model.news()));
        self.field.stack(&theme, root.children(list))
    }

    fn editor(&self, theme: &Theme, model: &Model, multiple: bool) -> El {
        let font = theme.sizes().field;
        let hint = if model.chosen().is_empty() || !multiple {
            self.placeholder.as_str()
        } else {
            ""
        };
        let height = if multiple {
            theme.metrics.chip.height.max(font.line_height)
        } else {
            theme.control().height
        };
        let editor = text_input(model.edit(), text_style(font));
        let editor = if model.chip().is_some() {
            editor.caret_color(Color::TRANSPARENT)
        } else {
            editor
        };
        editor
            .color(theme.ink)
            .placeholder(hint, theme.muted)
            .grow(1.0)
            .shrink()
            .min_w(if multiple {
                theme.metrics.chip.text
            } else {
                0.0
            })
            .h(height)
            .py((height - font.line_height) / 2.0)
            .px(if multiple {
                theme.metrics.chip.padding
            } else {
                0.0
            })
            .disabled(self.field.disabled)
    }

    fn chips<S: 'static>(
        &self,
        theme: &Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        editor: El,
        send: &(impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static),
    ) -> El {
        let m = theme.metrics.chip;
        let control = theme.control();
        let inset = (control.height - m.height) / 2.0;
        let start = if model.chosen().is_empty() {
            control.padding - m.padding
        } else {
            inset
        };
        let mut wrap = row()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .gap(m.gap)
            .py(inset)
            .pl(start);
        for (at, key) in model.chosen().iter().enumerate() {
            let name = model.label(key, rows).unwrap_or(key);
            wrap = wrap.child(self.chip(theme, model, at, key, name, send));
        }
        wrap.child(editor)
    }

    fn chip<S: 'static>(
        &self,
        theme: &Theme,
        model: &Model,
        at: usize,
        key: &str,
        name: &str,
        send: &(impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static),
    ) -> El {
        let m = theme.metrics.chip;
        let id = &self.field.key;
        let remove = row()
            .key(combobox::chip_key(id, key))
            .label(format!("Remove {name}"))
            .size(m.remove, m.height)
            .center()
            .radius(theme.radii.sm)
            .child(
                icon(&icons::X, m.font.size)
                    .color(theme.muted)
                    .a11y_hidden(),
            );
        let remove = feedback(remove, *theme, Status::Enabled, true);
        let press = combobox::action(remove, id, combobox::remove(at), send.clone());
        let mut chip = row()
            .key(format!("{}-face", combobox::chip_key(id, key)))
            .h(m.height)
            .max_w_frac(1.0)
            .center_y()
            .pl(m.padding)
            .radius(theme.radii.sm)
            .fill(theme.chip)
            .child(label(name, m.font, theme.ink).min_w(0.0).truncate())
            .child(press.focusable(false));
        if model.chip() == Some(at) {
            chip = chip.box_shadow(Shadow {
                spread: FOCUS.width,
                color: theme.focus,
                ..Shadow::default()
            });
        }
        restyle(chip, self.chip_style)
    }

    fn list<S: 'static>(
        &self,
        theme: &Theme,
        model: &Model,
        rows: &[Row<'_, String>],
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: &(impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static),
    ) -> Option<El> {
        let id = &self.field.key;
        let shown = model.shown(rows);
        // An answer that is on its way opens the list with its options.
        match Below::of(shown.empty(), model.notice(), model.loads()) {
            Below::Pending => return None,
            Below::Empty if self.options.empty.is_empty() => return None,
            Below::Empty | Below::Nothing | Below::Loading => {}
        }
        let loads = Loads {
            on: model.loads(),
            notice: model.notice(),
            tail: model.tail(id, shown.rows().len()),
            retry_lit: model.highlight().is_some_and(|key| key == RETRY),
        };
        let list = theme.metrics.list;
        let width = rune::memo::layout_size(&format!("{id}-box"))
            .map_or_else(|| theme.sizes().select_width, |[width, _]| width);
        let panel = popup::anchored_on(
            surface(*theme).w(width),
            &format!("{id}-popup"),
            Side::Bottom,
            Align::Start,
            theme.motion_scale(),
        );
        let view = self.options.view(
            (id, theme),
            model.area(),
            shown.rows(),
            loads,
            |item| {
                let active = model.highlight() == Some(&item.key);
                option(theme, item, active, model.is_chosen(&item.key))
            },
            |line, item| combobox::item(line, id, item, model, get.clone(), send.clone()),
        );
        let view = combobox::list(view.label(self.field.name()), id, model, send.clone());
        let panel = frame(panel, (id, theme), model.area(), view, list.height);
        let panel = restyle(panel, self.list_style);
        Some(combobox::popup(panel, id, LIST_GAP))
    }
}
