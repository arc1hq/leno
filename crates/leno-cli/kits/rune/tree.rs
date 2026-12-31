// SPDX-License-Identifier: MIT-0

//! Nested items, such as files in folders, with branches that open and close.

use super::icons;
use super::scroll_area::bars;
use super::style::{Part, Theme, disable_if, label, restyle, spring};
use super::theme::{DISABLED, FOCUS};
use leno_rune::{scroll_area::Axis, tree};
use rune::{El, Icon, Spring, Transition, Tx, col, el, icon, row};
use std::f32::consts::FRAC_PI_2;

pub use leno_rune::tree::{Event, Item, Model, Row, tree_from_paths};

type Glyph<'a> = &'a dyn Fn(&Row<'_>) -> Option<&'static Icon>;

/// A tree with one Tab stop. The arrow keys and typing move through its rows.
///
/// It fills the width and shows every row. In a parent with a set height it scrolls instead.
#[must_use]
pub struct Tree<'a> {
    theme: Theme,
    key: &'a str,
    name: &'a str,
    disabled: bool,
    icon: Option<Glyph<'a>>,
    row_style: Option<Part<'a>>,
}

impl<'a> Tree<'a> {
    pub fn new(theme: Theme, key: &'a str, name: &'a str) -> Self {
        Self {
            theme,
            key,
            name,
            disabled: false,
            icon: None,
            row_style: None,
        }
    }

    /// Choose a decorative icon for each row. See [`files`] for one that draws folders.
    pub fn icon(mut self, icon: Glyph<'a>) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every row. A row arrives with its hover or selected fill.
    pub fn style_row(mut self, style: Part<'a>) -> Self {
        self.row_style = Some(style);
        self
    }

    /// Pass every event to [`Model::on`] with the same key and items.
    pub fn build<S: 'static>(
        self,
        items: &[Item],
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let view_key = tree::view_key(self.key);
        let rows = model.rows(items);
        let still = |part: El| part.motion(Spring::NONE);
        let content = still(col().w_full()).children(
            rows.iter()
                .map(|row| self.row(row, model, &view_key, send.clone())),
        );
        let view = model.area().viewport(
            still(col().w_full().min_h(0.0).shrink())
                .label(self.name)
                .no_focus_ring(),
            &view_key,
            Axis::Vertical,
            content,
        );
        let view = tree::surface(view, self.key, model, &rows, send);
        let tree = still(col().w_full().min_h(0.0).shrink())
            .key(self.key)
            .child(view)
            .children(bars(&self.theme, model.area(), &view_key, None, 0.0));
        disable_if(model.area().area(tree), self.disabled)
    }

    fn caret(&self, open: bool) -> El {
        let t = &self.theme;
        let turn = spring(t.metrics.disclosure.turn, t.motion_scale());
        icon(&icons::CARET_RIGHT, t.metrics.tree.icon)
            .color(t.muted)
            .mirror_in_rtl()
            .icon_rotation(if open { FRAC_PI_2 } else { 0.0 })
            .motion(turn)
    }

    fn row<S: 'static>(
        &self,
        line: &Row<'_>,
        model: &Model,
        view_key: &str,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = &self.theme;
        let m = t.metrics.tree;
        let key = &line.item.value;
        let depth = line.level.saturating_sub(1);
        let mut face = row()
            .w_full()
            .h(m.row)
            .center_y()
            .px(m.padding)
            .gap(m.gap)
            .radius(t.radii.md)
            .transition(Transition::none())
            .motion(Spring::NONE);
        if model.is_selected(key) {
            face = face.fill(t.pressed);
        } else if model.is_hovered(key) && !line.item.disabled {
            face = face.fill(t.item_highlight);
        }
        if model.highlight() == Some(key) {
            face = face.focus_ring_for(view_key, FOCUS.width, -FOCUS.width, t.focus);
        }
        if line.item.disabled {
            face = face.opacity(DISABLED);
        }
        face = restyle(face, self.row_style);
        for _ in 0..depth {
            let guide = el()
                .absolute((m.icon - t.metrics.separator) / 2.0, 0.0)
                .w(t.metrics.separator)
                .h_full()
                .fill(t.border);
            let space = (m.indent - m.gap).max(0.0);
            face = face.child(el().w(space).h_full().a11y_hidden().child(guide));
        }
        let mut chevron = row().size(m.icon, m.row).center();
        if line.is_branch() {
            chevron = chevron.child(self.caret(line.open));
            chevron = tree::chevron(chevron, line, send.clone());
        }
        face = face.child(chevron);
        if let Some(glyph) = self.icon.and_then(|glyph| glyph(line)) {
            face = face.child(icon(glyph, m.icon).color(t.muted).a11y_hidden());
        }
        let name = label(line.item.label.as_str(), m.font, t.ink)
            .truncate()
            .grow(1.0)
            .min_w(0.0)
            .a11y_hidden();
        tree::row(face.child(name), self.key, line, model, send)
    }
}

/// Folders for branches and files for the rest.
pub fn files(row: &Row<'_>) -> Option<&'static Icon> {
    Some(match (row.is_branch(), row.open) {
        (true, true) => &icons::FOLDER_OPEN,
        (true, false) => &icons::FOLDER,
        (false, _) => &icons::FILE,
    })
}
