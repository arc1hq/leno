// SPDX-License-Identifier: MIT-0

//! Columns of cards that people move by pointer or keyboard. Store a [`Model`]
//! in the view. It holds the current card, the selection and the scrolling.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px,
};
use leno_gpui::transfer::{Accepts, Event, Options, Parts};
pub use leno_gpui::transfer::{Board as Model, Card, Change, Column};

use super::{
    badge::{Badge, BadgeKind},
    bar,
    popup::elevation,
    scroll_area,
    style::{Theme, halo, restyle, typography},
    theme::{DISABLED, FOCUS, MOTION, SHADOW, SPACE, inner_radius},
};

type Open = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type Move = Rc<dyn Fn(&Change, &mut Window, &mut App)>;

/// Columns with a heading and a count over cards that scroll.
///
/// It fills the width and is as high as its longest column. In a parent with a
/// set height the columns scroll instead. Columns that do not fit beside each
/// other scroll sideways.
#[must_use]
pub struct Board {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    columns: Vec<Column>,
    accepts: Option<Accepts>,
    open: Open,
    moved: Move,
    empty: SharedString,
    rtl: bool,
    disabled: bool,
    column_style: StyleRefinement,
    card_style: StyleRefinement,
}

impl Board {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            columns: Vec::new(),
            accepts: None,
            open: Rc::new(|_, _, _| {}),
            moved: Rc::new(|_, _, _| {}),
            empty: "No cards".into(),
            rtl: false,
            disabled: false,
            column_style: StyleRefinement::default(),
            card_style: StyleRefinement::default(),
        }
    }

    /// Add a column. Card keys are unique across the board.
    pub fn column(
        mut self,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        cards: impl IntoIterator<Item = Card>,
    ) -> Self {
        self.columns.push(Column::new(key, title, cards));
        self
    }

    /// Decide which cards a column takes. It gets the keys of a card and of a
    /// column. A card may always return to the column it came from.
    pub fn accepts(mut self, accepts: impl Fn(&str, &str) -> bool + 'static) -> Self {
        self.accepts = Some(Rc::new(accepts));
        self
    }

    /// A card was clicked, or Enter was pressed on it.
    pub fn on_open(mut self, on_open: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.open = Rc::new(on_open);
        self
    }

    /// Save a move. Cards that are not in their new column within a second go
    /// back. [`Model::refuse`] puts them back at once.
    pub fn on_move(mut self, on_move: impl Fn(&Change, &mut Window, &mut App) + 'static) -> Self {
        self.moved = Rc::new(on_move);
        self
    }

    /// Shown in a column without cards.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }

    /// Order the columns from right to left.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every column. Set the width in the theme's metrics.
    pub fn style_column(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.column_style = style(self.column_style);
        self
    }

    /// Restyle every card.
    pub fn style_card(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.card_style = style(self.card_style);
        self
    }

    /// `draw` gives the content of a card by its key. A control in
    /// there that takes focus keeps its own presses.
    pub fn build<E: IntoElement>(
        self,
        model: &Model,
        draw: impl Fn(&str, &mut Window, &mut App) -> E,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let t = self.theme;
        let m = t.metrics.board;
        let (open, moved) = (self.open.clone(), self.moved.clone());
        let parts = model.layout(
            Options {
                name: self.name.clone(),
                columns: self.columns.clone(),
                rtl: self.rtl,
                disabled: self.disabled,
                accepts: self.accepts.clone(),
                on_event: Rc::new(move |event, window, cx| match event {
                    Event::Open(card) => open(&card, window, cx),
                    Event::Move(change) => moved(&change, window, cx),
                }),
            },
            window,
            cx,
        );
        let ringed = model.is_focus_visible(window);
        let mut columns = Vec::new();
        let lists = parts.columns();
        let count = lists.len();
        for (at, (key, cards)) in lists.into_iter().enumerate() {
            let mut list = Vec::new();
            for card in &cards {
                let content = draw(card, window, cx).into_any_element();
                let face = self.card(&parts, card, content, ringed);
                let slide = MOTION.control.seconds * t.motion_scale();
                list.push(parts.card(face, card, slide));
            }
            let column = self.column_of(&parts, model, &key, list);
            // Columns that fit stay at the right.
            let pushes = self.rtl && at + 1 == count;
            columns.push(column.when(pushes, Styled::ml_auto));
        }
        let preview = parts.preview(|card, count| {
            let content = draw(card, window, cx).into_any_element();
            self.lifted(content, count)
        });
        let view = div()
            .id("columns")
            .flex()
            // Columns that do not fit go past the right edge, as past the left
            // one they could not be scrolled to.
            .when(self.rtl, |el| el.flex_row_reverse().justify_start())
            .gap(px(m.gap))
            .w_full()
            .min_h_0()
            .children(columns);
        let view = model.area().view(view, scroll_area::Axis::Horizontal);
        let key = self.key.clone();
        let root = typography(div(), m.card)
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h_full()
            .text_color(t.ink)
            .when(self.disabled, |el| el.opacity(DISABLED))
            .child(view)
            .child(scroll_area::bars(
                &t,
                model.area(),
                self.rtl,
                StyleRefinement::default(),
            ))
            .children(preview);
        // Without a card to ring, the board has the ring itself.
        let bare = ringed && model.current().is_none();
        parts
            .root(root)
            .when(bare, |el| el.child(halo(&t, t.radii.xl)))
    }

    fn column_of(
        &self,
        parts: &Parts,
        model: &Model,
        key: &SharedString,
        cards: Vec<impl IntoElement>,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let m = t.metrics.board;
        let title = self.columns.iter().find(|column| column.key == *key);
        let title = title.map_or_else(|| key.clone(), |column| column.title.clone());
        let heading = typography(div(), m.heading)
            .flex()
            .flex_none()
            .when(self.rtl, Styled::flex_row_reverse)
            .items_center()
            .gap(px(SPACE.inline))
            .h(px(m.header))
            .px(px(m.padding))
            .text_color(t.muted)
            .child(div().min_w_0().truncate().text_color(t.ink).child(title))
            .child(cards.len().to_string());
        let empty = cards.is_empty().then(|| {
            typography(div(), m.heading)
                .flex()
                .items_center()
                .justify_center()
                .h(px(m.header + m.padding))
                .text_color(t.muted)
                .child(self.empty.clone())
        });
        // The view clips the edges of the cards, so the inset is inside it.
        let list = div()
            .id("cards")
            .flex()
            .flex_col()
            .gap(px(m.inset))
            .min_h_0()
            .px(px(m.inset))
            .pb(px(m.inset))
            .children(cards)
            .children(empty);
        let area = model.column_area(key);
        let list = match &area {
            Some(area) => area.view(list, scroll_area::Axis::Vertical),
            None => list,
        };
        let bars = area.map(|area| {
            let bars = scroll_area::bars(t, &area, self.rtl, StyleRefinement::default());
            div().absolute().inset_0().child(bars)
        });
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .child(list)
            .children(bars);
        let name = format!("{}-column-{key}", self.key);
        let column = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .rounded(px(t.radii.xl))
            .bg(t.soft);
        let column = restyle(column, &self.column_style)
            .w(px(m.width))
            .id(key.clone())
            .debug_selector(move || name)
            .when(!parts.takes(key), |el| el.opacity(DISABLED))
            .child(heading)
            .child(body);
        parts.column(column, key)
    }

    fn radius(&self) -> f32 {
        inner_radius(self.theme.radii.xl, self.theme.metrics.board.inset)
    }

    fn face(&self, content: AnyElement, selected: bool, lights: Option<SharedString>) -> Div {
        let t = &self.theme;
        let card = div()
            .relative()
            .w_full()
            .rounded(px(self.radius()))
            .p(px(t.metrics.board.padding))
            .when(self.rtl, Styled::text_right);
        let card = bar::key(card, t);
        let card = if selected {
            card.bg(t.pressed)
        } else if let Some(group) = lights {
            // The shadow of the card would show through a clear fill.
            let light = t.soft.blend(t.item_highlight);
            card.group_hover(group, move |s| s.bg(light))
        } else {
            card
        };
        restyle(card, &self.card_style).child(content)
    }

    fn card(
        &self,
        parts: &Parts,
        key: &SharedString,
        content: AnyElement,
        ringed: bool,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let held = parts.is_held(key);
        let gap = held && parts.is_dragging();
        let selected = parts.is_selected(key);
        let column = self
            .columns
            .iter()
            .find(|column| column.cards.iter().any(|card| card.key == *key));
        let disabled = column.is_some_and(|column| {
            let mut cards = column.cards.iter();
            cards.any(|card| card.key == *key && card.disabled)
        });
        let faded = disabled || self.disabled || column.is_some_and(|c| !parts.takes(&c.key));
        let over = || div().absolute().inset_0().rounded(px(self.radius()));
        let name = format!("{}-card-{key}", self.key);
        let group = SharedString::from(name.clone());
        // The whole card lights, and a card that ignores the pointer does not.
        let lights = (!disabled && !self.disabled).then(|| group.clone());
        let face = self
            .face(content, selected, lights)
            .when(gap, Styled::invisible)
            .when(held, |el| {
                el.shadow(elevation(t, SHADOW.popup_near, SHADOW.popup_far))
            })
            // A faded card would show its shadow through its fill.
            .when(faded && !held, |el| el.shadow(Vec::new()))
            .when(disabled && !self.disabled, |el| el.opacity(DISABLED));
        let ring = if ringed && parts.is_current(key) {
            Some(FOCUS.width)
        } else {
            selected.then_some(t.metrics.separator)
        };
        let ring = ring.filter(|_| !gap);
        div()
            .id(key.clone())
            .debug_selector(move || name)
            .group(group)
            .relative()
            .flex_none()
            .w_full()
            .rounded(px(self.radius()))
            .when(gap, |el| el.bg(t.pressed))
            .child(face)
            .children(ring.map(|width| over().border(px(width)).border_color(t.focus)))
    }

    /// The card under the pointer, with a count when it stands for several.
    fn lifted(&self, content: AnyElement, count: usize) -> Div {
        let t = &self.theme;
        let badge = (count > 1).then(|| {
            let badge = Badge::new(*t, count.to_string()).kind(BadgeKind::Primary);
            let reach = px(-t.metrics.badge.height / 2.);
            div()
                .absolute()
                .top(reach)
                .when_else(self.rtl, |el| el.left(reach), |el| el.right(reach))
                .child(badge.build())
        });
        typography(div(), t.metrics.board.card)
            .debug_selector(|| "preview".into())
            .relative()
            .size_full()
            .text_color(t.ink)
            .cursor_grabbing()
            .child(
                self.face(content, false, None)
                    .size_full()
                    .shadow(elevation(t, SHADOW.popup_near, SHADOW.popup_far)),
            )
            .children(badge)
    }
}
