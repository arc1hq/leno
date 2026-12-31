// SPDX-License-Identifier: MIT-0

//! Nested items, such as files in folders, with branches that open and close.
//! Store a [`Model`] in the view.

use gpui::{
    AnimationExt, AnyElement, App, Div, SharedString, Stateful, StyleRefinement, Window, div,
    prelude::*, px,
};
use leno_gpui::tree::Options;
pub use leno_gpui::tree::{Item, Light, Row, Tree as Model, tree_from_paths};

use super::{
    icons, scroll_area,
    style::{Theme, restyle, spring, typography},
    theme::{DISABLED, FOCUS},
};

type Glyph = Box<dyn Fn(&Row<'_>) -> Option<AnyElement>>;

/// A tree with one Tab stop. The arrow keys and typing move through its rows.
///
/// It fills the width and shows every row. In a parent with a set height it
/// scrolls instead.
#[must_use]
pub struct Tree {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    rtl: bool,
    disabled: bool,
    icon: Option<Glyph>,
    row_style: StyleRefinement,
}

impl Tree {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            rtl: false,
            disabled: false,
            icon: None,
            row_style: StyleRefinement::default(),
        }
    }

    /// Choose a decorative icon for each row. It gets a box of the theme's icon
    /// size and the muted color. See [`files`] for one that draws folders.
    pub fn icon(mut self, icon: impl Fn(&Row<'_>) -> Option<AnyElement> + 'static) -> Self {
        self.icon = Some(Box::new(icon));
        self
    }

    /// Indent from the right, and swap Left and Right.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every row. The style replaces the hover and selected fill.
    pub fn style_row(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.row_style = style(self.row_style);
        self
    }

    /// The model has the new selection when `on_select` runs.
    pub fn build(
        self,
        items: &[Item],
        model: &Model,
        on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let key = self.key.clone();
        let tree = div()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h_full()
            .when(self.disabled, |el| el.opacity(DISABLED));
        let options = Options {
            id: &self.key,
            name: &self.name,
            items,
            rtl: self.rtl,
            disabled: self.disabled,
        };
        let face = |row: Row<'_>, chevron| self.row(&row, chevron);
        let (tree, view) = model.bind(tree, options, face, on_select, window, cx);
        tree.child(view.min_h_0()).child(scroll_area::bars(
            t,
            model.area(),
            self.rtl,
            StyleRefinement::default(),
        ))
    }

    fn row(&self, line: &Row<'_>, chevron: Div) -> Div {
        let t = &self.theme;
        let m = t.metrics.tree;
        let guides = (1..line.level).map(|_| {
            let guide = div()
                .absolute()
                .top_0()
                .w(px(t.metrics.separator))
                .h_full()
                .bg(t.border);
            let edge = px((m.icon - t.metrics.separator) / 2.);
            div()
                .relative()
                .flex_none()
                .w(px((m.indent - m.gap).max(0.)))
                .h_full()
                .child(if self.rtl {
                    guide.right(edge)
                } else {
                    guide.left(edge)
                })
        });
        let chevron = chevron
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(m.icon))
            .h_full()
            .text_color(t.muted)
            .when(line.is_branch(), |el| el.child(self.caret(line.open)));
        let icon = self.icon.as_ref().and_then(|icon| icon(line));
        let icon = icon.map(|icon| {
            div()
                .flex_none()
                .size(px(m.icon))
                .text_color(t.muted)
                .child(icon)
        });
        let label = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .when(self.rtl, Styled::text_right)
            .child(line.item.label.clone());
        let radius = t.radii.md;
        let row = typography(div(), m.font)
            .relative()
            .flex()
            .items_center()
            .when(self.rtl, Styled::flex_row_reverse)
            .w_full()
            .h(px(m.row))
            .px(px(m.padding))
            .gap(px(m.gap))
            .rounded(px(radius))
            .text_color(t.ink)
            .when(line.light == Light::Pointer, |el| el.bg(t.item_highlight))
            .when(line.selected, |el| el.bg(t.pressed))
            .when(line.item.disabled && !self.disabled, |el| {
                el.opacity(DISABLED)
            });
        // The rows touch, so the ring stays inside its row.
        let ring = div()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .border(px(FOCUS.width))
            .border_color(t.focus);
        restyle(row, &self.row_style)
            .children(guides)
            .child(chevron)
            .children(icon)
            .child(label)
            .when(line.light == Light::Keyboard, |el| el.child(ring))
    }

    fn caret(&self, open: bool) -> impl IntoElement + use<> {
        let t = &self.theme;
        let side = t.metrics.tree.icon;
        let closed = if self.rtl { 0.25 } else { -0.25 };
        let turn = spring(t, t.metrics.disclosure.turn, f32::from(open));
        div().with_spring("turn", turn, move |el, open| {
            el.child(icons::CARET_DOWN.turned(side, closed * (1. - open)))
        })
    }
}

/// Folders for branches and files for the rest.
pub fn files(row: &Row<'_>) -> Option<AnyElement> {
    let icon = match (row.is_branch(), row.open) {
        (true, true) => &icons::FOLDER_OPEN,
        (true, false) => &icons::FOLDER,
        (false, _) => &icons::FILE,
    };
    Some(icon.fitted().into_any_element())
}
