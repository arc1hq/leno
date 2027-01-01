// SPDX-License-Identifier: MIT-0

//! A searchable list of commands, in the page or in a dialog.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Div, Entity, SharedString, Stateful, StyleRefinement, Window, div,
    prelude::*, px,
};
pub use leno_gpui::combobox::Matching;
pub use leno_gpui::command::{Command as Model, Event};
use leno_gpui::{
    async_options::{Notice, RETRY},
    command::{Choice, Options as Bind, Row},
    input,
    panels::Surface,
};

use super::{
    icons,
    kbd::Kbd,
    list_row::{option, option_row},
    options::{Below, Options, list_options, loading_options},
    popup::elevation,
    spinner::Spinner,
    style::{Theme, restyle, ring, typography},
    theme::{Density, SHADOW, SPACE, inner_radius},
};

type Icon = Rc<dyn Fn() -> AnyElement>;

/// A command and what its row shows. Keywords match a search without being drawn.
#[must_use]
#[derive(Clone)]
pub struct Item {
    key: String,
    label: SharedString,
    keywords: Option<SharedString>,
    keys: Vec<SharedString>,
    icon: Option<Icon>,
    group: Option<usize>,
    enabled: bool,
}

impl Item {
    /// Every key is unique within a palette.
    pub fn new(key: impl Into<String>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            keywords: None,
            keys: Vec::new(),
            icon: None,
            group: None,
            enabled: true,
        }
    }

    pub fn keywords(mut self, words: impl Into<SharedString>) -> Self {
        self.keywords = Some(words.into());
        self
    }

    /// Show a shortcut. The app binds the keys.
    pub fn keys(mut self, keys: &[&str]) -> Self {
        self.keys = keys.iter().map(|&key| key.to_owned().into()).collect();
        self
    }

    /// Draw a glyph before the label. It inherits the muted text color.
    pub fn icon<E: IntoElement>(mut self, draw: impl Fn() -> E + 'static) -> Self {
        self.icon = Some(Rc::new(move || draw().into_any_element()));
        self
    }

    /// Items of one group follow each other under its heading.
    pub fn group(mut self, group: usize) -> Self {
        self.group = Some(group);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn row(&self) -> Row<'_, String> {
        Row::Item(leno_gpui::command::Item {
            key: self.key.clone(),
            label: &self.label,
            search: self.keywords.as_deref(),
            enabled: self.enabled,
            group: self.group,
        })
    }
}

fn rows<'a>(items: &'a [Item], notice: Notice, retry: &'a str) -> Vec<Row<'a, String>> {
    let mut rows = Vec::with_capacity(items.len());
    let mut group = None;
    for item in items {
        if item.group != group {
            rows.extend(item.group.map(Row::Label));
            group = item.group;
        }
        rows.push(item.row());
    }
    let retry = leno_gpui::command::Item::new(RETRY.to_owned(), retry);
    notice.rows(rows, retry)
}

/// A palette that stays in the page. Keep the model entity in the view, and
/// subscribe to its [`Event`]. Use [`CommandDialog`] to open one over the window.
#[must_use]
pub struct Command {
    key: SharedString,
    name: SharedString,
    hint: SharedString,
    options: Options,
    density: Option<Density>,
    box_style: StyleRefinement,
}

impl Command {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        let name = name.into();
        Self {
            key: key.into(),
            hint: name.clone(),
            name,
            options: Options::named("No commands found"),
            density: None,
            box_style: StyleRefinement::default(),
        }
    }

    list_options!();
    loading_options!();

    /// The default is the name.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Restyle the panel around the search field.
    pub fn style_box(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.box_style = style(self.box_style);
        self
    }

    /// Fill the width of the parent.
    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        items: &[Item],
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = theme.with_density(self.density.unwrap_or(theme.density));
        let height = t.metrics.command.height;
        self.tray(&t, model, items, height, window, cx).w_full()
    }

    fn tray(
        mut self,
        t: &Theme,
        model: &Entity<Model>,
        items: &[Item],
        height: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let m = t.metrics.command;
        self.options.gap = m.empty;
        self.sync(model, items, window, cx);
        let field = restyle(self.field(t, model, window, cx), &self.box_style);
        let radius = inner_radius(inner_radius(t.radii.xl, m.inset), t.metrics.list.padding);
        let key = format!("{}-list", self.key);
        let base = panel(div(), t).id(key.clone()).debug_selector(move || key);
        let (base, view) = Model::list(
            model,
            base,
            Bind {
                id: &self.key,
                name: &self.name,
                groups: &self.options.groups,
            },
            |row| {
                self.options.face(t, row, |choice| {
                    let item = items.iter().find(|item| item.key == choice.key);
                    entry(t, choice, item).rounded(px(radius))
                })
            },
            window,
            cx,
        );
        let state = model.read(cx);
        let below = Below::of(state.is_empty(), state.notice(cx), state.has_source());
        let list = self
            .options
            .list(t, base, view, state.area(), height, below);
        let key = format!("{}-tray", self.key);
        div()
            .id(key.clone())
            .debug_selector(move || key)
            .flex()
            .flex_col()
            .p(px(m.inset))
            .gap(px(m.inset))
            .rounded(px(t.radii.xl))
            .bg(t.soft)
            .text_color(t.ink)
            .child(field)
            .child(list)
            .children(self.options.voice(state.news(cx)))
    }

    fn sync(&self, model: &Entity<Model>, items: &[Item], window: &mut Window, cx: &mut App) {
        let notice = model.read(cx).notice(cx);
        let retry = self.options.retry();
        Model::sync(model, &rows(items, notice, &retry), window, cx);
    }

    fn field(&self, t: &Theme, model: &Entity<Model>, window: &mut Window, cx: &mut App) -> Div {
        let font = t.sizes().field;
        let input = input::Input::new(self.key.clone(), self.name.clone())
            .placeholder(self.hint.clone())
            .colors(t.muted, t.accent.alpha(0.18));
        let input = Model::input(model, input, window, cx)
            .flex_1()
            .h(px(font.line_height));
        let side = t.control().icon;
        // Commands of the last search stay in the list until the next ones come.
        let state = model.read(cx);
        let icon = if state.notice(cx) == Notice::Loading && !state.is_empty() {
            let spinner = Spinner::new(*t).size(side);
            spinner
                .build(format!("{}-loading", self.key))
                .into_any_element()
        } else {
            icons::MAGNIFIER.draw(side, t.muted).into_any_element()
        };
        panel(div(), t)
            .flex()
            .flex_none()
            .items_center()
            .h(px(t.metrics.command.field))
            .px(px(SPACE.group))
            .gap(px(SPACE.stack))
            .child(icon)
            .child(typography(input, font))
    }
}

fn entry(t: &Theme, choice: Choice<'_>, item: Option<&Item>) -> Div {
    let line = option_row(t, t.metrics.command.row, SPACE.stack).gap(px(SPACE.stack));
    let icon = item.and_then(|item| item.icon.as_ref());
    let line = line.when_some(icon, |line, draw| {
        line.child(div().flex_none().text_color(t.muted).child(draw()))
    });
    let label = choice.label.to_owned().into();
    let line = option(line, t, label, choice.lit, choice.enabled);
    let keys = item.map_or(&[][..], |item| item.keys.as_slice());
    if keys.is_empty() {
        return line;
    }
    let keys: Vec<&str> = keys.iter().map(SharedString::as_ref).collect();
    line.child(Kbd::new(*t, &keys).build())
}

/// The field and the list sit on the tray as raised panels.
fn panel(base: Div, t: &Theme) -> Div {
    let drop = BoxShadow::new(px(0.), px(1.), t.tab_drop).blur_radius(px(2.));
    base.w_full()
        .rounded(px(inner_radius(t.radii.xl, t.metrics.command.inset)))
        .bg(t.surface)
        .shadow(vec![drop, ring(t.tab_edge, 0.5)])
}

/// A palette over the window. Open it with [`Model::open`], from a shortcut or a
/// button. It starts empty each time, and running a command closes it.
#[must_use]
pub struct CommandDialog(Command);

impl CommandDialog {
    pub fn new(command: Command) -> Self {
        Self(command)
    }

    /// Render this anywhere in the view. It takes no space there.
    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        items: &[Item],
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        if !model.read(cx).is_open() {
            // Keep the rows ready, so that the first frame has a highlight.
            self.0.sync(model, items, window, cx);
            return div();
        }
        let t = theme.with_density(self.0.density.unwrap_or(theme.density));
        let m = t.metrics.command;
        let view = window.viewport_size();
        let around = 3. * m.inset + m.field + SPACE.stack;
        let below = view.height.as_f32() * (1. - m.top) - around;
        let height = m.height.min(below).max(m.row);
        let share = view.width.as_f32() * t.metrics.panel.dialog_fraction;
        let name = self.0.name.clone();
        let tray = self
            .0
            .tray(&t, model, items, height, window, cx)
            .aria_label(name)
            .w(px(m.width.min(share)))
            .shadow(elevation(&t, SHADOW.modal_near, SHADOW.modal_far));
        let surface = Surface::new(tray).backdrop(div().bg(t.scrim)).top(m.top);
        Model::dialog(model, |_| surface, window, cx)
    }
}
