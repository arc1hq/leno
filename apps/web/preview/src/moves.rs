use crate::{State, moving};
use leno_rune_ui::{
    SegmentedControl, Sortable, SwipeActions, Toast, label,
    sortable::{self, Orientation},
    swipe_actions,
    theme::{FOCUS, SPACE, TYPE},
};
use rune::{El, col, el, row};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Moves {
    pub(super) order: sortable::Model,
    pub(super) tasks: moving::Tasks,
    pub(super) swipes: swipe_actions::Model,
    pub(super) mail: moving::Mail,
}

pub fn sortable(s: &State) -> El {
    let Moves { order, tasks, .. } = &s.moves;
    let grid = tasks.is_grid();
    let layout = moving::LAYOUTS.into_iter().fold(
        SegmentedControl::new(s.theme, "layout", "Layout").disabled(s.disabled),
        |control, (key, name)| control.option(key, name),
    );
    let layout = layout.build(tasks.layout, |s: &mut State, key, _| {
        s.moves.tasks.choose(key);
    });
    let half = |item: El| item.w(132.0);
    let list = Sortable::new(s.theme, "tasks", "Article").disabled(s.disabled);
    let list = if grid {
        list.orientation(Orientation::Grid { columns: 2 })
            .style_row(&half)
    } else {
        list
    };
    let list = list.build(
        &tasks.items,
        order,
        |row| label(row.item.label.as_str(), TYPE.body, s.theme.ink),
        |s: &mut State, event, tx| {
            if let Some(change) = s.moves.order.on(event, tx) {
                s.moves.tasks.sort(&change.value);
            }
        },
    );
    // The list leaves room for a focus ring at its edges.
    let layout = col().w_full().px(FOCUS.width + FOCUS.offset).child(layout);
    col().w(280.0).gap(SPACE.stack).child(layout).child(list)
}

pub fn swipe_actions(s: &State) -> El {
    let t = s.theme;
    let mail = &s.moves.mail;
    let content = |item: &swipe_actions::Item| {
        let Some(message) = mail.message(&item.key) else {
            return row();
        };
        let dot = if message.unread {
            t.accent
        } else {
            t.transparent
        };
        let dot = el().size(6.0, 6.0).radius(3.0).fill(dot);
        let lines = col()
            .min_w(0.0)
            .child(label(message.from, TYPE.body_strong, t.ink).truncate())
            .child(label(message.about, TYPE.body, t.muted).truncate());
        row()
            .center_y()
            .gap(SPACE.stack)
            .a11y_hidden()
            .child(dot)
            .child(lines)
    };
    let list = SwipeActions::new(t, "inbox", "Inbox")
        .content(&content)
        .build(
            &mail.rows(s.disabled),
            &s.moves.swipes,
            |s: &mut State| &mut s.moves.swipes,
            |s, row, action, tx| {
                let toasts = &mut s.feedback.toasts;
                s.moves.mail.act(row, action, |done| {
                    toasts.add(Toast::new(done).action("Undo"), tx)
                });
                true
            },
        );
    let empty = mail
        .messages
        .is_empty()
        .then(|| label(moving::NO_MESSAGES, TYPE.body, t.muted).padding(SPACE.card));
    let panel = col()
        .w_full()
        .radius(t.radii.lg)
        .clip_corners([t.radii.lg; 4])
        .border(t.metrics.separator, t.border)
        .fill(t.surface)
        .child(list)
        .children(empty);
    col().w_full().max_w(376.0).px(SPACE.stack).child(panel)
}
