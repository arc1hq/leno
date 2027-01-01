use crate::{State, moving};
use leno_rune_ui::{
    Board, ButtonKind, ButtonSize, Controls, Toast, WeekView,
    board::{self, Card},
    label,
    theme::{SPACE, TYPE},
    toast::Kind,
    week_view,
};
use rune::{El, col, row};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Plans {
    pub(super) week: week_view::Model,
    pub(super) plan: moving::Plan,
    pub(super) board: board::Model,
    pub(super) cards: moving::Cards,
}

pub fn week_view(s: &State) -> El {
    let week = WeekView::new(s.theme, "week", "Work week")
        .days(moving::days())
        .events(s.plans.plan.events())
        .working_hours(9 * 60, 17 * 60)
        .now(moving::NOW)
        .disabled(s.disabled)
        .on_change(|s: &mut State, change, tx| {
            if s.plans.plan.change(change) {
                return Ok(());
            }
            let (title, reason) = moving::BUSY;
            let busy = Toast::new(title).description(reason).kind(Kind::Error);
            s.feedback.toasts.add(busy, tx);
            // The toast says why, and a screen reader hears it there.
            Err(String::new())
        })
        .build(&s.plans.week, |s: &mut State| &mut s.plans.week);
    col()
        .w_full()
        .max_w(640.0)
        .h_full()
        .padding(SPACE.stack)
        .child(week)
}

pub fn board(s: &State) -> El {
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
    let votes = Controls::new(theme)
        .button_size(ButtonSize::Xs)
        .disabled(s.disabled);
    let board = board
        .on_move(|s: &mut State, change, _| {
            if !s.plans.cards.arrange(&change.value) {
                s.plans.board.refuse();
            }
        })
        .build(&s.plans.board, |key| {
            let Some(card) = s.plans.cards.card(key) else {
                return row();
            };
            let id = card.key;
            let vote = votes.button(
                &format!("vote-{id}"),
                &card.votes(),
                ButtonKind::Outline,
                move |s: &mut State, _| s.plans.cards.vote(id),
            );
            col()
                .items_start()
                .gap(SPACE.stack)
                .child(label(card.title, TYPE.body, theme.ink))
                .child(vote)
        });
    row()
        .max_w_full()
        .h_full()
        .padding(SPACE.stack)
        .center_y()
        .child(board)
}
