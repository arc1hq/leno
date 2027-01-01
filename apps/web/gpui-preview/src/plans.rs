//! Demos of a calendar and a board, where people move things between days and columns.
use gpui::{AnyElement, App, Context, SharedString, Window, div, prelude::*, px};
use leno_gpui_ui::{
    Board, ButtonKind, ButtonSize, Toast, WeekView,
    board::{self, Card},
    theme::{SPACE, TYPE},
    toast::Kind,
    typography, week_view,
};

use super::{Gallery, moving, wide};

pub struct Plans {
    week: week_view::Model,
    pub plan: moving::Plan,
    pub board: board::Model,
    pub cards: moving::Cards,
}

impl Plans {
    pub fn new(cx: &App) -> Self {
        Self {
            week: week_view::Model::new(cx),
            plan: moving::Plan::default(),
            board: board::Model::new(cx),
            cards: moving::Cards::default(),
        }
    }
}

pub fn week_view(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let view = cx.entity();
    let week = WeekView::new(s.theme, "week", "Work week")
        .days(moving::days())
        .events(s.plans.plan.events())
        .working_hours(9 * 60, 17 * 60)
        .now(moving::NOW)
        .disabled(s.disabled)
        .on_change(move |change, _, cx| {
            view.update(cx, |s, cx| {
                cx.notify();
                if s.plans.plan.change(change) {
                    return Ok(());
                }
                let (title, reason) = moving::BUSY;
                let busy = Toast::new(title).description(reason).kind(Kind::Error);
                s.toasts.add(busy, cx);
                // The toast says why, and a screen reader hears it there.
                Err(SharedString::default())
            })
        })
        .build(&s.plans.week, window, cx);
    div()
        .w(wide(624., window))
        .h(px(272.))
        .child(week)
        .into_any_element()
}

pub fn board(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let mut theme = s.theme;
    theme.metrics.board.width = moving::COLUMN;
    let cards = &s.plans.cards;
    let full = cards.is_full();
    let mut board = Board::new(theme, "features", "Features")
        .disabled(s.disabled)
        .accepts(move |_, column| column != "doing" || !full);
    for (key, title, keys) in &cards.columns {
        let cards = cards.cards(keys).into_iter();
        board = board.column(
            *key,
            *title,
            cards.map(|card| Card::new(card.key, card.title)),
        );
    }
    let view = cx.entity();
    let save = view.clone();
    let votes = s.controls().button_size(ButtonSize::Xs);
    let board = board
        .on_move(move |change, window, cx| {
            save.update(cx, |s, cx| {
                if !s.plans.cards.arrange(&change.value) {
                    s.plans.board.refuse(window, cx);
                }
                cx.notify();
            });
        })
        .build(
            &s.plans.board,
            |key, _, _| {
                div().children(cards.card(key).map(|card| {
                    let (view, key) = (view.clone(), card.key);
                    let vote = votes.button(
                        SharedString::from(format!("vote-{key}")),
                        SharedString::from(card.votes()),
                        ButtonKind::Outline,
                        move |_, _, cx| {
                            view.update(cx, |s, cx| {
                                s.plans.cards.vote(key);
                                cx.notify();
                            });
                        },
                    );
                    typography(div(), TYPE.body)
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(SPACE.stack))
                        .child(card.title)
                        .child(vote)
                }))
            },
            window,
            cx,
        );
    let columns = moving::COLUMN.mul_add(3., theme.metrics.board.gap * 2.);
    div()
        .w(wide(columns, window))
        .max_h(px(272.))
        .flex()
        .flex_col()
        .child(board)
        .into_any_element()
}
