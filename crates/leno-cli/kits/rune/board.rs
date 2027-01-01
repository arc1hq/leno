// SPDX-License-Identifier: MIT-0

//! Columns of cards that people move by pointer or keyboard. Keep a [`Model`]
//! in app state. It holds the current card, the selection and the scrolling.
//! Call [`Model::poll`] from the app's poll hook.

use super::badge::{Badge, BadgeKind};
use super::bar;
use super::popup::raise;
use super::scroll_area::bars;
use super::style::{Theme, disable_if, label, spring};
use super::theme::{DISABLED, FOCUS, MOTION, SHADOW, SPACE, inner_radius};
use leno_rune::transfer::{Accepts, Event, Options, Parts, list_key, view_key};
use rune::{Cursor, El, Spring, Transition, Tx, col, el, row};
use std::rc::Rc;

pub use leno_rune::transfer::{Card, Change, Column, Model};

type Style = Rc<dyn Fn(El) -> El>;

type Open<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

type Move<S> = Rc<dyn Fn(&mut S, &Change, &mut Tx)>;

/// Columns with a heading and a count over cards that scroll.
///
/// It fills the width and is as high as its longest column. In a parent with a
/// set height the columns scroll instead. Columns that do not fit beside each
/// other scroll sideways.
#[must_use]
pub struct Board<S> {
    theme: Theme,
    key: String,
    name: String,
    columns: Vec<Column>,
    accepts: Option<Accepts>,
    open: Open<S>,
    moved: Move<S>,
    empty: String,
    disabled: bool,
    column_style: Option<Style>,
    card_style: Option<Style>,
}

impl<S: 'static> Board<S> {
    pub fn new(theme: Theme, key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            columns: Vec::new(),
            accepts: None,
            open: Rc::new(|_, _, _| {}),
            moved: Rc::new(|_, _, _| {}),
            empty: "No cards".into(),
            disabled: false,
            column_style: None,
            card_style: None,
        }
    }

    /// Add a column. Card keys are unique across the board.
    pub fn column(
        mut self,
        key: impl Into<String>,
        title: impl Into<String>,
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
    pub fn on_open(mut self, on_open: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.open = Rc::new(on_open);
        self
    }

    /// Save a move. Cards that are not in their new column within a second go
    /// back. [`Model::refuse`] puts them back at once.
    pub fn on_move(mut self, on_move: impl Fn(&mut S, &Change, &mut Tx) + 'static) -> Self {
        self.moved = Rc::new(on_move);
        self
    }

    /// Shown in a column without cards.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Restyle every column. Set the width in the theme's metrics.
    pub fn style_column(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.column_style = Some(Rc::new(style));
        self
    }

    /// Restyle every card.
    pub fn style_card(mut self, style: impl Fn(El) -> El + 'static) -> Self {
        self.card_style = Some(Rc::new(style));
        self
    }

    /// `draw` gives the content of a card by its key.
    pub fn build(self, model: &Model, draw: impl Fn(&str) -> El) -> El {
        let t = self.theme;
        let m = t.metrics.board;
        let (open, moved) = (self.open.clone(), self.moved.clone());
        let parts = model.layout(Options {
            id: self.key.clone(),
            name: self.name.clone(),
            columns: self.columns.clone(),
            disabled: self.disabled,
            accepts: self.accepts.clone(),
            on_event: Rc::new(move |s: &mut S, event, tx| match event {
                Event::Open(card) => open(s, &card, tx),
                Event::Move(change) => moved(s, &change, tx),
            }),
        });
        let columns = parts.columns().into_iter().map(|(key, cards)| {
            let cards = cards.iter().map(|card| {
                let face = self.card(&parts, card, draw(card));
                parts.card(face, card)
            });
            let cards = cards.collect();
            self.column_of(&parts, model, &key, cards)
        });
        let columns = still(row())
            .min_h(0.0)
            .shrink()
            .gap(m.gap)
            .children(columns.collect::<Vec<_>>());
        let view = still(row()).w_full().min_h(0.0).shrink();
        let preview = parts.preview(|card, count| self.lifted(draw(card), count));
        let root = still(col())
            .w_full()
            .min_h(0.0)
            .max_h_full()
            .shrink()
            .child(parts.view(view, columns))
            .children(bars(&t, &model.area(), &view_key(&self.key), None, 0.0))
            .children(preview);
        // Without a card to ring, the board has the ring itself.
        let root = parts.root(root);
        let root = if model.current().is_none() {
            root.radius(t.radii.xl).focus_ring_for(
                self.key.clone(),
                FOCUS.width,
                FOCUS.offset,
                t.focus,
            )
        } else {
            root
        };
        disable_if(root, self.disabled)
    }

    fn column_of(&self, parts: &Parts<S>, model: &Model, key: &str, cards: Vec<El>) -> El {
        let t = &self.theme;
        let m = t.metrics.board;
        let title = self.columns.iter().find(|column| column.key == key);
        let title = title.map_or(key, |column| column.title.as_str());
        let count = cards.len();
        let heading = still(row())
            .w_full()
            .h(m.header)
            .center_y()
            .gap(SPACE.inline)
            .px(m.padding)
            // The column and its list say both.
            .a11y_hidden()
            .child(
                label(title, m.heading, t.ink)
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            )
            .child(label(count.to_string(), m.heading, t.muted));
        let empty = (count == 0).then(|| {
            still(row())
                .w_full()
                .h(m.header + m.padding)
                .center()
                .child(label(self.empty.as_str(), m.heading, t.muted).truncate())
        });
        // The view clips the edges of the cards, so the inset is inside it.
        let list = still(col())
            .w_full()
            .gap(m.inset)
            .px(m.inset)
            .pb(m.inset)
            .children(cards)
            .children(empty);
        let view = still(col()).w_full().min_h(0.0).shrink();
        let body = still(col())
            .w_full()
            .min_h(0.0)
            .shrink()
            .child(parts.list(view, key, list));
        let body = match model.column_area(key) {
            Some(area) => {
                let view = list_key(&self.key, key);
                area.area(body.children(bars(t, &area, &view, None, 0.0)))
            }
            None => body,
        };
        let column = still(col()).min_h(0.0).radius(t.radii.xl).fill(t.soft);
        let column = restyle(column, self.column_style.as_ref()).w(m.width);
        let column = if parts.takes(key) {
            column
        } else {
            column.opacity(DISABLED)
        };
        parts.column(column.child(heading).child(body), key)
    }

    fn radius(&self) -> f32 {
        inner_radius(self.theme.radii.xl, self.theme.metrics.board.inset)
    }

    fn face(&self, content: El, selected: bool, lights: bool) -> El {
        let t = &self.theme;
        let card = still(col())
            .w_full()
            .radius(self.radius())
            .padding(t.metrics.board.padding);
        let card = bar::key(card, t);
        let card = if selected {
            card.fill(t.pressed)
        } else if lights {
            card.group_fill(t.item_highlight)
        } else {
            card
        };
        restyle(card, self.card_style.as_ref()).child(content)
    }

    fn card(&self, parts: &Parts<S>, key: &str, content: El) -> El {
        let t = &self.theme;
        let held = parts.is_held(key);
        let gap = held && parts.is_dragging();
        let selected = parts.is_selected(key);
        let mut cards = self.columns.iter().flat_map(|column| &column.cards);
        let disabled = cards.any(|card| card.key == key && card.disabled);
        let over = || {
            still(el())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(self.radius())
                .a11y_hidden()
        };
        let lights = !disabled && !self.disabled;
        let mut face = self.face(content, selected, lights);
        if gap {
            face = face.opacity(0.0);
        } else if held {
            face = raise(face, t, SHADOW.popup_near, SHADOW.popup_far);
        }
        if disabled && !self.disabled {
            face = face.opacity(DISABLED);
        }
        let card = col()
            .w_full()
            .radius(self.radius())
            .hover_group_pointer()
            .transition(Transition::none())
            .motion(spring(MOTION.control, t.motion_scale()));
        let card = if gap { card.fill(t.pressed) } else { card };
        let card = card.child(face);
        if gap {
            return card;
        }
        let card = if selected {
            card.child(over().border(t.metrics.separator, t.focus))
        } else {
            card
        };
        if parts.is_current(key) {
            card.child(over().focus_ring_for(self.key.clone(), FOCUS.width, -FOCUS.width, t.focus))
        } else {
            card
        }
    }

    /// The card under the pointer, with a count when it stands for several.
    fn lifted(&self, content: El, count: usize) -> El {
        let t = &self.theme;
        let face = self.face(content, false, false).h_full();
        let card = still(col())
            .w_full()
            .h_full()
            .cursor(Cursor::Grabbing)
            .child(raise(face, t, SHADOW.popup_near, SHADOW.popup_far));
        if count < 2 {
            return card;
        }
        let count = count.to_string();
        let badge = Badge::new(*t, &count).kind(BadgeKind::Primary).build();
        let out = Some(-t.metrics.badge.height / 2.0);
        card.child(still(badge).pin(None, out, out, None))
    }
}

/// The cards slide on their own, and what holds them stays.
fn still(part: El) -> El {
    part.motion(Spring::NONE).transition(Transition::none())
}

fn restyle(part: El, style: Option<&Style>) -> El {
    match style {
        Some(style) => style(part),
        None => part,
    }
}
