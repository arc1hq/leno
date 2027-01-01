// SPDX-License-Identifier: MIT-0

//! A text field that filters a list of options.

use gpui::{
    AnyElement, App, Div, Entity, Focusable, MouseButton, SharedString, Stateful, StyleRefinement,
    Window, div, prelude::*, px,
};
pub use leno_gpui::combobox::{Combobox as Model, Event, Item, Matching, Row};
use leno_gpui::{
    async_options::{Notice, RETRY},
    combobox::Popup,
    input,
};

use super::{
    field::{Field, field_options},
    field_box::{Surface, field_button},
    icons::{CARET_DOWN, X},
    menu_row::panel,
    options::{Below, Options, choice, list_options, loading_options},
    spinner::Spinner,
    style::{Theme, restyle, ring, typography},
    theme::{FOCUS, SPACE},
};

const GAP: f32 = 4.;

/// Keep the model entity in the view, and subscribe to its [`Event`]. A model of
/// several options shows a chip for each.
#[must_use]
pub struct Combobox {
    field: Field,
    box_style: StyleRefinement,
    chip_style: StyleRefinement,
    options: Options,
    hint: SharedString,
    clear: Option<SharedString>,
    chevron: bool,
}

impl Combobox {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            chip_style: StyleRefinement::default(),
            options: Options::named("No matches"),
            hint: SharedString::default(),
            clear: None,
            chevron: true,
        }
    }

    /// The same field for free text.
    pub(crate) fn suggestions(mut self) -> Self {
        self.chevron = false;
        self.options.empty = SharedString::default();
        self
    }

    field_options!();
    list_options!();
    loading_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Show a button with this accessible name that empties the field.
    pub fn clear(mut self, name: impl Into<SharedString>) -> Self {
        self.clear = Some(name.into());
        self
    }

    /// Restyle every chip.
    pub fn style_chip(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.chip_style = style(self.chip_style);
        self
    }

    /// Every key in `rows` is unique. Typing moves the best match to the top.
    pub fn build(
        self,
        theme: Theme,
        model: &Entity<Model>,
        rows: &[Row<'_, String>],
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        let disabled = self.field.disabled;
        let bare = self.options.empty.is_empty();
        model.update(cx, |model, _| model.hide_when_empty(bare));
        let notice = model.read(cx).notice(cx);
        let retry = self.options.retry();
        let rows = notice.rows(rows.to_vec(), Item::new(RETRY.to_owned(), &retry));
        Model::sync(model, &rows, disabled, window, cx);
        let multiple = model.read(cx).is_multiple();
        let control = t.control();
        let key = &self.field.key;
        let editor = self.editor(&t, model, window, cx);
        let surface = Surface {
            focused: model.read(cx).is_focused(window, cx),
            invalid: !self.field.error.is_empty(),
            disabled,
        };
        let line = surface
            .build(&t, &self.box_style)
            .id(format!("{key}-field"))
            .debug_selector(|| format!("{key}-field"))
            .w_full()
            .pr(px(SPACE.tight));
        let line = if multiple {
            line.min_h(px(control.height))
                .child(self.chips(&t, model, editor, cx))
        } else {
            line.h(px(control.height))
                .pl(px(control.padding))
                .child(editor)
        };
        // Options of the last search stay in the list until the next ones come.
        let stale = notice == Notice::Loading && !model.read(cx).is_empty();
        let busy = stale.then(|| Spinner::new(t).build(format!("{key}-loading")));
        let line = line.children(busy);
        let clear = self.clear.clone().filter(|_| model.read(cx).is_clearable());
        let clear = clear.map(|name| {
            let face = field_button(&t, format!("{key}-clear"), name);
            Model::clear(model, face.child(X.draw(control.icon, t.ink)))
        });
        let toggle = self.chevron.then(|| {
            let face = field_button(&t, format!("{key}-toggle"), "");
            Model::trigger(model, face.child(CARET_DOWN.draw(control.icon, t.muted)))
        });
        let line = if disabled {
            line.when(self.chevron, |el| {
                let side = px(control.height - 2. * SPACE.tight);
                let mark = CARET_DOWN.draw(control.icon, t.muted);
                el.child(
                    div()
                        .flex()
                        .flex_none()
                        .size(side)
                        .items_center()
                        .justify_center()
                        .child(mark),
                )
            })
        } else {
            let focus = model.focus_handle(cx);
            let line = line.children(clear).children(toggle).cursor_text();
            // Presses on the padding reach this first and the list opens after.
            let line = line.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                focus.focus(window, cx);
            });
            Model::pressable(model, line, cx)
        };
        let line = Model::field(model, restyle(line, &self.box_style), cx);
        let list = self.list(&t, model, &rows, window, cx);
        let root = div()
            .w_full()
            .child(line)
            .children(self.options.voice(model.read(cx).news(cx)))
            .children(list.filter(|_| !disabled));
        let focus = model.focus_handle(cx);
        self.field.focus(focus).frame(&t, root)
    }

    fn editor(
        &self,
        t: &Theme,
        model: &Entity<Model>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let field = &self.field;
        let font = t.sizes().field;
        let state = model.read(cx);
        let multiple = state.is_multiple();
        let chosen = multiple && !state.chosen().is_empty();
        let hint = if chosen {
            SharedString::default()
        } else {
            self.hint.clone()
        };
        let input = input::Input::new(field.key.clone(), field.name.clone())
            .placeholder(hint)
            .description(field.description.clone())
            .error(field.error.clone())
            .required(field.required)
            .colors(t.muted, t.accent.alpha(0.18))
            .disabled(field.disabled);
        let input = Model::input(model, input, window, cx)
            .flex_1()
            .h(px(font.line_height))
            .text_color(t.ink)
            .when(multiple, |el| {
                let m = t.metrics.chip;
                el.min_w(px(m.text)).when(chosen, |el| el.px(px(m.padding)))
            });
        typography(input, font)
    }

    fn chips(&self, t: &Theme, model: &Entity<Model>, editor: Stateful<Div>, cx: &App) -> Div {
        let m = t.metrics.chip;
        let control = t.control();
        // The border is part of the height.
        let inset = (control.height - m.height) / 2. - 1.;
        let labels = model.read(cx).labels();
        let start = if labels.is_empty() {
            control.padding
        } else {
            inset
        };
        let chips = labels.into_iter().enumerate();
        div()
            .flex()
            .flex_1()
            .flex_wrap()
            .items_center()
            .min_w_0()
            .gap(px(m.gap))
            .py(px(inset))
            .pl(px(start))
            .children(chips.map(|(at, name)| self.chip(t, model, at, &name, cx)))
            .child(editor)
    }

    fn chip(
        &self,
        t: &Theme,
        model: &Entity<Model>,
        at: usize,
        name: &SharedString,
        cx: &App,
    ) -> Stateful<Div> {
        let m = t.metrics.chip;
        let key = format!("{}-chip-{at}", self.field.key);
        let chip = div()
            .id(key.clone())
            .debug_selector(move || key)
            .flex()
            .flex_none()
            .items_center()
            .max_w_full()
            .h(px(m.height))
            .pl(px(m.padding))
            .rounded(px(t.radii.sm))
            .bg(t.chip)
            .text_color(t.ink)
            .cursor_default()
            .focus(|style| style.shadow(vec![ring(t.focus, FOCUS.width)]));
        let chip = typography(chip, m.font).child(div().min_w_0().truncate().child(name.clone()));
        let chip = restyle(chip, &self.chip_style);
        if self.field.disabled {
            return chip.pr(px(m.padding));
        }
        let key = format!("{}-remove-{at}", self.field.key);
        let remove = div()
            .id(key.clone())
            .debug_selector(move || key)
            .aria_label(format!("Remove {name}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(m.remove))
            .h(px(m.height))
            .rounded(px(t.radii.sm))
            .hover(|style| style.bg(t.hover))
            .child(X.draw(m.font.size, t.muted));
        Model::chip(model, at, chip.child(Model::remove(model, at, remove)), cx)
    }

    fn list(
        &self,
        t: &Theme,
        model: &Entity<Model>,
        rows: &[Row<'_, String>],
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let state = model.read(cx);
        let below = Below::of(state.is_empty(), state.notice(cx), state.has_source());
        if !state.is_shown() {
            return None;
        }
        let (list, height) = (t.metrics.list, t.sizes().select_row);
        let every = rows.iter().fold(2. * list.padding, |sum, _| sum + height);
        // More options can come, so their number says nothing about the height.
        let every = if state.has_source() {
            list.height
        } else {
            every.min(list.height)
        };
        let room = state.room(px(GAP), px(every), window);
        let most = list.height.min(room.height.as_f32());
        let popup = Popup {
            id: &self.field.key,
            name: &self.field.name,
            groups: &self.options.groups,
            room,
        };
        Model::popup(
            model,
            popup,
            |row| self.options.face(t, row, |row| choice(t, row)),
            |base, view| {
                let surface = panel(t, room.width.as_f32());
                let base = restyle(base, &surface_style(surface));
                self.options
                    .list(t, base, view, state.area(), most, below)
                    .into_any_element()
            },
            window,
            cx,
        )
    }
}

fn surface_style(mut surface: Div) -> StyleRefinement {
    surface.style().clone()
}
