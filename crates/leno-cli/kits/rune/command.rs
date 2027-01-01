// SPDX-License-Identifier: MIT-0

//! A searchable list of commands, in the page or in a dialog.

use super::bar;
use super::icons;
use super::kbd::Kbd;
use super::list_row::{option, option_row};
use super::options::{Loads, Options, frame, loading_options};
use super::popup::elevated;
use super::spinner::Spinner;
use super::style::{Part, Theme, restyle, text_style};
use super::theme::{Density, SHADOW, SPACE, inner_radius};
use leno_rune::{
    async_options::{Notice, RETRY},
    command, listbox,
};
use rune::{El, Transition, Tx, col, el, icon, row, text_input};

pub use leno_rune::command::{Input, Item, Matching, Model, Palette};

/// A search field over a list of commands. The best match is always lit.
#[must_use]
pub struct Command<'a> {
    key: &'a str,
    name: &'a str,
    placeholder: &'a str,
    options: Options<'a>,
    density: Option<Density>,
    box_style: Option<Part<'a>>,
    list_style: Option<Part<'a>>,
}

impl<'a> Command<'a> {
    /// The field uses `key` and `name`. The list uses `{key}-list`.
    pub fn new(key: &'a str, name: &'a str) -> Self {
        Self {
            key,
            name,
            placeholder: name,
            options: Options {
                empty: "No commands found",
                ..Options::default()
            },
            density: None,
            box_style: None,
            list_style: None,
        }
    }

    /// Show a hint while the field is empty. The default is the name.
    pub fn placeholder(mut self, hint: &'a str) -> Self {
        self.placeholder = hint;
        self
    }

    /// Name the groups that [`Item::group`] refers to by index.
    pub fn groups(mut self, names: &'a [&'a str]) -> Self {
        self.options.groups = names;
        self
    }

    /// Show this text when no command matches.
    pub fn empty(mut self, text: &'a str) -> Self {
        self.options.empty = text;
        self
    }

    /// Use the shared density for the text in this control.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Restyle the panel around the field.
    pub fn style_box(mut self, style: Part<'a>) -> Self {
        self.box_style = Some(style);
        self
    }

    /// Restyle the panel around the commands.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Restyle every command.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.options.style = Some(style);
        self
    }

    loading_options!();

    /// Fill the available width. `get` must return the same model as `model`.
    /// Pass every input to [`Model::on`] with the same key and items, and run
    /// the command it returns.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        items: &[Item<'_>],
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let tray = col().w_full().radius(theme.radii.xl);
        self.fill(tray, &theme, model, items, get, send)
    }

    fn fill<S: 'static>(
        self,
        tray: El,
        theme: &Theme,
        model: &Model,
        items: &[Item<'_>],
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let m = theme.metrics.command;
        let shown = model.shown(items);
        let active = model.highlight_in(&shown);
        let stale = model.notice() == Notice::Loading && !shown.empty();
        let field = Self::field(theme, self.key, stale);
        let field = field.child(command::field(
            self.editor(theme, model),
            self.key,
            active.as_ref(),
            get.clone(),
            send.clone(),
        ));
        let radius = inner_radius(
            inner_radius(theme.radii.xl, m.inset),
            theme.metrics.list.padding,
        );
        let options = Options {
            gap: m.empty,
            ..self.options
        };
        let loads = Loads {
            on: model.loads(),
            notice: model.notice(),
            tail: model.tail(self.key, shown.rows().len()),
            retry_lit: active.as_ref().is_some_and(|key| key == RETRY),
        };
        let view = options.view(
            (self.key, theme),
            model.area(),
            shown.rows(),
            loads,
            |row| {
                let item = items.iter().find(|item| item.key == row.key);
                let line = option_row(theme, m.row, SPACE.stack)
                    .gap(SPACE.stack)
                    .radius(radius);
                entry(line, theme, row, item, active.as_ref() == Some(&row.key))
            },
            |line, row| {
                let lit = active.as_ref() == Some(&row.key);
                command::item(line, self.key, row, lit, get.clone(), send.clone())
            },
        );
        let view = listbox::list(view.label(self.name), self.key, listbox::Mode::Single);
        let panel = bar::panel(col(), theme, theme.metrics.command.inset)
            .min_h(0.0)
            .shrink();
        let list = frame(panel, (self.key, theme), model.area(), view, m.height);
        tray.fill(theme.soft)
            .padding(m.inset)
            .gap(m.inset)
            .child(restyle(field, self.box_style))
            .child(listbox::frame(restyle(list, self.list_style)))
            .children(options.voice(self.key, model.news()))
    }

    fn field(theme: &Theme, key: &str, stale: bool) -> El {
        let size = theme.control().icon;
        let glyph = if stale {
            // Commands of the last search stay in the list until the next ones come.
            let spinner = Spinner::new(*theme).size(size);
            spinner.build(&format!("{key}-busy"))
        } else {
            icon(&icons::MAGNIFYING_GLASS, size)
                .color(theme.muted)
                .a11y_hidden()
        };
        bar::panel(row(), theme, theme.metrics.command.inset)
            .center_y()
            .h(theme.metrics.command.field)
            .px(SPACE.group)
            .gap(SPACE.stack)
            .child(glyph)
    }

    fn editor(&self, theme: &Theme, model: &Model) -> El {
        let font = theme.sizes().field;
        text_input(model.edit(), text_style(font))
            .label(self.name)
            .color(theme.ink)
            .placeholder(self.placeholder, theme.muted)
            .grow(1.0)
            .shrink()
            .h_full()
            .py((theme.metrics.command.field - font.line_height) / 2.0)
    }
}

fn entry(
    line: El,
    theme: &Theme,
    row: &listbox::Item<'_, String>,
    item: Option<&Item<'_>>,
    lit: bool,
) -> El {
    let size = theme.control().icon;
    let line = match item.and_then(|item| item.icon) {
        Some(glyph) => line.child(icon(glyph, size).color(theme.muted).a11y_hidden()),
        None => line,
    };
    let line = option(line, theme, row.label, row.enabled, lit);
    match item {
        Some(item) if !item.keys.is_empty() => line
            .child(Kbd::new(*theme, item.keys).build().a11y_hidden())
            .description(item.keys.join(" ")),
        Some(_) | None => line,
    }
}

/// A [`Command`] over the page. Bind a shortcut to [`Palette::toggle`].
#[must_use]
pub struct CommandDialog<'a> {
    command: Command<'a>,
}

impl<'a> CommandDialog<'a> {
    /// Create the [`Palette`] with the key of the command.
    pub fn new(command: Command<'a>) -> Self {
        Self { command }
    }

    /// Mount inside an overlay root, even while closed. Pass every input to
    /// [`Palette::on`] with the same items, and run the command it returns.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        palette: &Palette,
        items: &[Item<'_>],
        get: impl Fn(&mut S) -> &mut Palette + Clone + 'static,
        send: impl Fn(&mut S, Input<String>, &mut Tx) + Clone + 'static,
    ) -> El {
        let root = col();
        if !palette.is_open() {
            return root;
        }
        let theme = theme.with_density(self.command.density.unwrap_or(theme.density));
        let m = theme.metrics.command;
        let popup = palette.popup();
        let name = self.command.name;
        let tray = elevated(&theme, SHADOW.modal_near, SHADOW.modal_far)
            .label(name)
            .w_frac(theme.metrics.panel.dialog_fraction)
            .max_w(m.width)
            .min_h(0.0)
            .mb(SPACE.stack)
            .shrink();
        let edit = get.clone();
        let body = self.command.fill(
            tray,
            &theme,
            palette.model(),
            items,
            move |s: &mut S| edit(s).model_mut(),
            send,
        );
        let still = Transition::none();
        root.child(popup.backdrop_with_transition(el().fill(theme.scrim), still))
            .child(palette.surface_with_transition(body, m.top, still, get))
    }
}
