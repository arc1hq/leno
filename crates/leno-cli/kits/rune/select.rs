// SPDX-License-Identifier: MIT-0

//! A single-choice field. Keep the model and chosen value in the application.
//! Use the same id and items when rendering and handling an input.

use super::field_box::{field_line, field_surface};
use super::list_row::{self, LIST_GAP};
use super::popup::{self, surface};
use super::style::{Part, Theme, disable_if, label, restyle};
use super::theme::{Density, SPACE};
use leno_rune::{Ms, listbox, select};
use rune::{Align, El, ScrollSpec, Tx, col};

pub use leno_rune::select::{Input, Item, Select as Model};

fn single<'a>(items: &'a [Item<'a>]) -> select::List<'a> {
    select::List {
        items,
        mode: select::Mode::Single,
        read_only: false,
    }
}

/// Preserve keyboard navigation when a filter or reorder changes the options.
/// Pass unique application keys in their previous and current order. A missing,
/// ambiguous or disabled highlight clears without selecting another option.
/// If all choices disappear, the field closes and stays closed on repopulation.
/// Returns the new highlight, which is independent of the selected value.
pub fn reconcile<K: PartialEq>(
    model: &mut Model,
    id: &str,
    old_keys: &[K],
    new_keys: &[K],
    items: &[Item<'_>],
    tx: &mut Tx,
) -> Option<usize> {
    select::reconcile(model, id, old_keys, new_keys, single(items), tx)
}

/// Apply one interaction, reveal keyboard navigation, and return any committed index.
pub fn update(
    model: &mut Model,
    id: &str,
    items: &[Item<'_>],
    input: Input,
    tx: &mut Tx,
) -> Option<usize> {
    match model.on(input, single(items), Ms::secs(tx.clock())) {
        select::Act::Choose { at, .. } => return Some(at),
        select::Act::Show(target) => listbox::reveal(id, &target, tx),
        select::Act::Open => {
            if let Some(at) = model.highlight() {
                listbox::reveal(id, &listbox::Reveal::Row(at), tx);
            }
        }
        select::Act::Stay | select::Act::Pass | select::Act::Close(_) => {}
    }
    None
}

/// A labeled trigger with a single-select list of options.
#[must_use]
pub struct Select<'a> {
    id: &'a str,
    name: &'a str,
    placeholder: &'a str,
    error: &'a str,
    density: Option<Density>,
    disabled: bool,
    width: Option<f32>,
    trigger_style: Option<Part<'a>>,
    list_style: Option<Part<'a>>,
    option_style: Option<Part<'a>>,
}

impl<'a> Select<'a> {
    /// Give the trigger a stable id and an accessible name.
    pub fn new(id: &'a str, name: &'a str) -> Self {
        Self {
            id,
            name,
            placeholder: name,
            error: "",
            density: None,
            disabled: false,
            width: None,
            trigger_style: None,
            list_style: None,
            option_style: None,
        }
    }

    /// Show this hint when no option is chosen.
    pub fn placeholder(mut self, value: &'a str) -> Self {
        self.placeholder = value;
        self
    }

    /// Mark the trigger invalid and describe the reason to assistive technology.
    /// Wrap the select in a [`Field`](super::field::Field) with the same error to display it.
    pub fn error(mut self, text: &'a str) -> Self {
        self.error = text;
        self
    }

    /// Use compact trigger and option dimensions.
    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Use the shared density for this control.
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Block trigger activation and hide the popup. Close the model when disabling.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the logical width of both the trigger and the popup.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(64.0));
        self
    }

    /// Restyle the trigger.
    pub fn style_trigger(mut self, style: Part<'a>) -> Self {
        self.trigger_style = Some(style);
        self
    }

    /// Restyle the popup list.
    pub fn style_list(mut self, style: Part<'a>) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Restyle every option.
    pub fn style_option(mut self, style: Part<'a>) -> Self {
        self.option_style = Some(style);
        self
    }

    /// Mount inside a Rune overlay root. Dismiss an open model when disabling the field.
    pub fn build<S: 'static>(
        self,
        theme: Theme,
        model: &Model,
        items: &[Item<'_>],
        send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
    ) -> El {
        let theme = theme.with_density(self.density.unwrap_or(theme.density));
        let id = self.id;
        let width = self.width.unwrap_or_else(|| theme.sizes().select_width);
        let control = theme.control();
        let disabled = self.disabled || !items.iter().any(|item| item.enabled);
        let (value, ink) = items
            .iter()
            .find(|item| item.chosen)
            .map_or((self.placeholder, theme.muted), |item| {
                (item.label, theme.ink)
            });
        let font = theme.sizes().field;
        let invalid = !self.error.is_empty();
        let line = field_line(&theme);
        let mut face = field_surface(&theme, line, model.is_open(), invalid, disabled)
            .focus_border(if invalid {
                theme.field_error
            } else {
                theme.field_focus
            })
            .gap(SPACE.inline)
            .pr(SPACE.stack)
            .w(width)
            .label(self.name)
            .child(label(value, font, ink).grow(1.0).min_w(0.0).truncate())
            .child(list_row::caret(&theme, control.icon));
        if invalid {
            face = face.invalid(true).description(self.error);
        }
        face = restyle(face, self.trigger_style);
        if disabled {
            return disable_if(face.key(id).role("combobox").expanded(false), true);
        }
        let root = col().child(select::trigger(face, id, model, send.clone()));
        if !model.is_open() {
            return root;
        }
        let height = theme.sizes().select_row;
        let mut list = popup::anchored_on(
            surface(theme).w(width).padding(4.0),
            &format!("{id}-list"),
            rune::Side::Bottom,
            Align::Start,
            theme.motion_scale(),
        )
        .label(self.name);
        list = restyle(list, self.list_style);
        if items.len() > 8 {
            list = list.h(8.0 * height + 8.0).scroll(ScrollSpec::default());
        }
        for (i, item) in items.iter().copied().enumerate() {
            let mut line = list_row::option(
                list_row::option_row(&theme, height, SPACE.stack),
                &theme,
                item.label,
                item.enabled,
                model.highlight() == Some(i),
            );
            if item.chosen {
                line = list_row::check(line, &theme);
            }
            let line = restyle(line, self.option_style);
            list = list.child(select::item(line, id, i, item, send.clone()));
        }
        root.child(select::popup(list, id, select::Mode::Single, LIST_GAP))
    }
}
