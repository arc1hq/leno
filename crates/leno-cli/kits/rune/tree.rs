// SPDX-License-Identifier: MIT-0

//! Nested items, such as files in folders, with branches that open and close.

use super::icons;
use super::popup::elevated;
use super::scroll_area::bars;
use super::style::{Part, Theme, disable_if, label, restyle, spring};
use super::theme::{DISABLED, FOCUS, SHADOW, SPACE};
use leno_rune::{overlay, scroll_area::Axis, tree};
use rune::{El, Icon, Spring, Transition, Tx, col, el, icon, row};
use std::f32::consts::FRAC_PI_2;

pub use leno_rune::tree::{Event, Item, Model, MoveEvent, Moved, Row, Target, tree_from_paths};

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
    deepest: Option<usize>,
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
            deepest: None,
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

    /// The deepest level that a row may move to, counted from 1.
    pub fn deepest(mut self, level: usize) -> Self {
        self.deepest = Some(level);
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
        self.connect(items, model, send, |row, _| row, |view| view)
    }

    /// Like [`build`](Self::build), and let people move the rows between and into branches.
    /// They drag a row, or pick it up with Space. Pass every [`MoveEvent`] to
    /// [`Model::on_move`], and apply the [`Moved`] that it returns to your own data.
    pub fn build_reorder<S: 'static>(
        self,
        items: &[Item],
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
        on_move: impl Fn(&mut S, MoveEvent, &mut Tx) + Clone + 'static,
    ) -> El {
        let limits = tree::Limits {
            indent: self.theme.metrics.tree.indent,
            deepest: self.deepest,
        };
        let moves = tree::Reorder::new(self.key, items, model, limits);
        let ghost = self.ghost(items, &moves);
        let face = |face: El, row: &Row<'_>| {
            let face = if moves.is_moving(&row.item.value) {
                face.opacity(DISABLED)
            } else {
                face
            };
            let mark = moves.target().and_then(|target| self.mark(target, row));
            moves.row(face.children(mark), row, on_move.clone())
        };
        let tree = self.connect(items, model, send, face, |view| {
            moves.surface(view, on_move.clone())
        });
        match ghost {
            Some(ghost) => overlay::mount(tree, ghost),
            None => tree,
        }
    }

    fn connect<S: 'static>(
        &self,
        items: &[Item],
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
        face: impl Fn(El, &Row<'_>) -> El,
        surface: impl FnOnce(El) -> El,
    ) -> El {
        let view_key = tree::view_key(self.key);
        let rows = model.rows(items);
        let still = |part: El| part.motion(Spring::NONE);
        let content = still(col().w_full()).children(rows.iter().map(|row| {
            let line = self.row(row, model, &view_key, send.clone());
            face(line, row)
        }));
        let view = model.area().viewport(
            still(col().w_full().min_h(0.0).shrink())
                .label(self.name)
                .no_focus_ring(),
            &view_key,
            Axis::Vertical,
            content,
        );
        let view = tree::surface(surface(view), self.key, model, &rows, send);
        let tree = still(col().w_full().min_h(0.0).shrink())
            .key(self.key)
            .child(view)
            .children(bars(&self.theme, model.area(), &view_key, None, 0.0));
        disable_if(model.area().area(tree), self.disabled)
    }

    /// The place of a moving row, if this row shows it.
    fn mark(&self, target: &Target<String>, line: &Row<'_>) -> Option<El> {
        let t = &self.theme;
        let m = t.metrics.tree;
        let key = &line.item.value;
        let place = |level: usize| {
            let depth = level.saturating_sub(1);
            let space = m.padding + (0..depth).map(|_| m.indent).sum::<f32>();
            let bar = el()
                .h(FOCUS.width)
                .grow(1.0)
                .radius(FOCUS.width / 2.0)
                .fill(t.focus);
            // A row turns with the direction of the page, and a fixed side does not.
            row()
                .h(FOCUS.width)
                .child(el().w(space))
                .child(bar)
                .child(el().w(m.padding))
        };
        let mark = match target {
            Target::Before(at, level) if at == key => {
                place(*level).pin(Some(0.0), Some(0.0), Some(0.0), None)
            }
            Target::After(at, level) if at == key => {
                place(*level).pin(Some(0.0), None, Some(0.0), Some(0.0))
            }
            Target::Into(at) if at == key => el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(t.radii.md)
                .border(FOCUS.width, t.focus),
            Target::Before(..) | Target::After(..) | Target::Into(_) => return None,
        };
        Some(
            mark.key(format!("{}-target", self.key))
                .a11y_hidden()
                .transition(Transition::none())
                .motion(Spring::NONE),
        )
    }

    /// The name of a dragged row, beside the pointer.
    fn ghost(&self, items: &[Item], moves: &tree::Reorder) -> Option<El> {
        let (key, [x, y]) = moves.dragged()?;
        let t = &self.theme;
        let m = t.metrics.tree;
        let chip = elevated(t, SHADOW.popup_near, SHADOW.popup_far)
            .radius(t.radii.md)
            .h(m.row)
            .px(m.padding)
            .justify_center()
            .child(label(name(items, key)?, m.font, t.ink));
        Some(
            chip.key(format!("{}-dragged", self.key))
                .absolute(x + SPACE.group, y + SPACE.group)
                .a11y_hidden()
                .transition(Transition::none())
                .motion(Spring::NONE),
        )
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

fn name<'a>(items: &'a [Item], key: &str) -> Option<&'a str> {
    items.iter().find_map(|item| {
        if item.value == key {
            return Some(item.label.as_str());
        }
        name(item.children.as_deref()?, key)
    })
}

/// Folders for branches and files for the rest.
pub fn files(row: &Row<'_>) -> Option<&'static Icon> {
    Some(match (row.is_branch(), row.open) {
        (true, true) => &icons::FOLDER_OPEN,
        (true, false) => &icons::FOLDER,
        (false, _) => &icons::FILE,
    })
}
