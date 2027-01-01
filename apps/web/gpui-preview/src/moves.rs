//! Demos of lists whose rows people put in order or slide aside.
use gpui::{AnyElement, App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{
    SegmentedControl, Sortable, SwipeActions, Toast,
    sortable::{self, Change, Handler, Orientation},
    swipe_actions,
    theme::{FOCUS, SPACE, TYPE},
    typography,
};

use super::{Gallery, moving, wide};

pub struct Moves {
    order: sortable::Model,
    pub tasks: moving::Tasks,
    swipes: swipe_actions::Model,
    pub mail: moving::Mail,
}

impl Moves {
    pub fn new(cx: &App) -> Self {
        Self {
            order: sortable::Model::new(cx),
            tasks: moving::Tasks::default(),
            swipes: swipe_actions::Model::new(cx),
            mail: moving::Mail::default(),
        }
    }
}

pub fn sortable(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let Moves { order, tasks, .. } = &s.moves;
    let layout = moving::LAYOUTS.into_iter().fold(
        SegmentedControl::new(s.theme, "layout", "Layout").disabled(s.disabled),
        |control, (key, name)| control.option(key, name),
    );
    let layout = layout.build(
        tasks.layout,
        cx.listener(|s, key: &str, _, cx| {
            s.moves.tasks.choose(key);
            cx.notify();
        }),
    );
    let list = Sortable::new(s.theme, "tasks", "Article").disabled(s.disabled);
    let list = if tasks.is_grid() {
        list.orientation(Orientation::Grid { columns: 2 })
            .style_row(|row| row.w(px(132.)))
    } else {
        list
    };
    let on_move = Handler::new(cx.listener(|s, change: &Change, _, cx| {
        s.moves.tasks.sort(&change.value);
        cx.notify();
    }));
    let list = list.build(
        &tasks.items,
        order,
        |row, _, _| div().child(row.item.label.clone()),
        on_move,
        window,
        cx,
    );
    div()
        .w(px(280.))
        .flex()
        .flex_col()
        .gap(px(SPACE.stack))
        // The list leaves room for a focus ring at its edges.
        .child(div().px(px(FOCUS.width + FOCUS.offset)).child(layout))
        .child(list)
        .into_any_element()
}

pub fn swipe_actions(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let mail = &s.moves.mail;
    let drawn = mail.clone();
    let view = cx.entity();
    let list = SwipeActions::new(t, "inbox", "Inbox")
        .content(move |item| {
            div()
                .min_w_0()
                .children(drawn.message(&item.key).map(|message| {
                    let dot = div().flex_none().size(px(6.)).rounded_full();
                    let lines = div()
                        .min_w_0()
                        .child(
                            typography(div(), TYPE.body_strong)
                                .truncate()
                                .child(message.from),
                        )
                        .child(
                            typography(div(), TYPE.body)
                                .truncate()
                                .text_color(t.muted)
                                .child(message.about),
                        );
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE.stack))
                        .child(dot.when(message.unread, |dot| dot.bg(t.accent)))
                        .child(lines)
                }))
        })
        .build(
            &mail.rows(s.disabled),
            &s.moves.swipes,
            move |row, action, _, cx| {
                view.update(cx, |s, cx| {
                    let toasts = s.toasts.clone();
                    s.moves.mail.act(row, action, |done| {
                        toasts.add(Toast::new(done).action("Undo"), cx)
                    });
                    cx.notify();
                });
                true
            },
            window,
            cx,
        );
    let empty = mail.messages.is_empty().then(|| {
        typography(div(), TYPE.body)
            .p(px(SPACE.card))
            .text_color(t.muted)
            .child(moving::NO_MESSAGES)
    });
    div()
        .w(wide(360., window))
        .rounded(px(t.radii.lg))
        .border_1()
        .border_color(t.border)
        .bg(t.surface)
        .overflow_hidden()
        .child(list)
        .children(empty)
        .into_any_element()
}
