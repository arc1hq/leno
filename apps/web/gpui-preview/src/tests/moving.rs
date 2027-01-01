//! Plans, boards, lists and the canvas: everything that people move.
use super::{click, configure, focus_first};
use crate::{Gallery, moving};
use gpui::{
    Bounds, Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, Window, point, px, size,
};
use std::time::Duration;

type Cx<'a> = &'a mut VisualTestContext;

fn open<'a>(cx: &'a mut TestAppContext, slug: &str) -> (Entity<Gallery>, Cx<'a>) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new("button", window, cx));
    cx.simulate_resize(size(px(640.), px(288.)));
    cx.update(|window, _| window.activate_window());
    // Only now, as the canvas fits its items to the size that it gets first.
    configure(&view, cx, slug, false);
    (view, cx)
}

fn bounds(cx: Cx, part: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(part).unwrap_or_default()
}

fn drag(cx: Cx, from: Point<Pixels>, to: Point<Pixels>) {
    let plain = Modifiers::default();
    cx.simulate_mouse_move(from, None, plain);
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    cx.run_until_parked();
}

fn keys(cx: Cx, keys: &'static str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        if let Ok(keystroke) = Keystroke::parse(key) {
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        // A Mac takes a fast second press for a repeat of a held key.
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn meetings_move_between_days_and_keep_lunch_free(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "week-view");
    let slot = |cx: Cx, key| view.read_with(cx, |s, _| s.plans.plan.slot(key));
    let before = slot(cx, "review");
    let day =
        bounds(cx, "week-event-interview-0").left() - bounds(cx, "week-event-review-0").left();
    let at = bounds(cx, "week-event-review-0").center();
    drag(cx, at, at + point(px(0.), px(64.)));
    assert_eq!(slot(cx, "review"), before);
    assert!(view.read_with(cx, |s, _| !s.toasts.is_empty()));

    drag(cx, at, at - point(day / 2., px(0.)));
    let moved = slot(cx, "review").map(|slot| slot.start.day);
    assert_eq!(moved, before.map(|slot| slot.start.day - 1));

    let at = bounds(cx, "week-event-interview-0").center();
    let row = bounds(cx, "week-event-report-0").center();
    drag(cx, at, point(at.x, row.y));
    assert!(slot(cx, "interview").is_some_and(|slot| slot.all_day));
}

#[gpui::test]
fn the_keyboard_adds_and_removes_a_meeting(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "week-view");
    let count = |cx: Cx| view.read_with(cx, |s, _| s.plans.plan.events().count());
    let before = count(cx);
    focus_first(cx);
    keys(cx, "n enter");
    assert_eq!(count(cx), before + 1);
    keys(cx, "delete");
    assert_eq!(count(cx), before);
}

#[gpui::test]
fn the_second_column_takes_cards_up_to_its_limit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "board");
    let counts = |cx: Cx| {
        view.read_with(cx, |s, _| {
            let columns = s.plans.cards.columns.iter();
            columns.map(|(.., cards)| cards.len()).collect::<Vec<_>>()
        })
    };
    view.read_with(cx, |s, _| s.plans.board.select(["dark", "export"]));
    let to = bounds(cx, "features-card-sync").center();
    let from = bounds(cx, "features-card-dark").origin + point(px(6.), px(6.));
    drag(cx, from, to);
    assert_eq!(counts(cx), [3, 1, 2], "two at once are too many");
    view.read_with(cx, |s, _| s.plans.board.select([""; 0]));
    drag(cx, from, to);
    assert_eq!(counts(cx), [2, 2, 2]);
    let from = bounds(cx, "features-card-export").origin + point(px(6.), px(6.));
    drag(cx, from, to);
    assert_eq!(counts(cx), [2, 2, 2]);
}

#[gpui::test]
fn a_vote_counts_once_and_leaves_the_card_alone(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "board");
    for count in ["9 votes", "8 votes"] {
        // The button sits in the lower left corner.
        let card = bounds(cx, "features-card-dark");
        let button = point(card.left() + px(30.), card.bottom() - px(24.));
        drag(cx, button, button);
        let votes = view.read_with(cx, |s, _| {
            s.plans.cards.card("dark").map(moving::Card::votes)
        });
        assert_eq!(votes.as_deref(), Some(count));
    }
}

#[gpui::test]
fn tasks_move_in_a_list_and_in_a_grid(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "sortable");
    let order = |cx: Cx| {
        view.read_with(cx, |s, _| {
            let keys = s.moves.tasks.items.iter().map(|task| task.key.clone());
            keys.collect::<Vec<_>>().join(" ")
        })
    };
    focus_first(cx);
    cx.update(Window::focus_next);
    cx.run_until_parked();
    keys(cx, "space down enter");
    assert_eq!(order(cx), "draft outline photos publish");
    view.update(cx, |s, cx| {
        s.moves.tasks.choose("grid");
        cx.notify();
    });
    cx.run_until_parked();
    keys(cx, "home space down enter");
    assert_eq!(order(cx), "outline photos draft publish");
}

#[gpui::test]
fn an_archived_message_comes_back_to_its_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "swipe-actions");
    let count = |cx: Cx| view.read_with(cx, |s, _| s.moves.mail.messages.len());
    focus_first(cx);
    keys(cx, "right enter");
    assert!(view.read_with(cx, |s, _| !s.moves.mail.messages[0].unread));
    assert_eq!(count(cx), 4);
    keys(cx, "escape down left enter");
    assert_eq!(count(cx), 3);
    click(cx, "toast-#1-action");
    let second = view.read_with(cx, |s, _| s.moves.mail.messages.get(1).map(|m| m.key));
    assert_eq!((count(cx), second), (4, Some("invoice")));
}

#[gpui::test]
fn linking_the_caption_completes_the_poster(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "canvas");
    let note = |cx: Cx| view.read_with(cx, |s, _| s.diagram.data.note("poster", "Sale").to_owned());
    let controls = bounds(cx, "poster-zoom-in").top();
    for item in [
        "canvas:photo",
        "canvas:blur",
        "canvas:caption",
        "canvas:poster",
    ] {
        let item = bounds(cx, item);
        assert!(item.left() > px(0.) && item.right() < px(640.) && item.bottom() < controls);
    }
    let from = bounds(cx, "poster-caption-out").center();
    let to = bounds(cx, "poster-poster-text").center();
    drag(cx, from, to);
    assert_eq!(note(cx), "Sale");
    drag(cx, from, to);
    assert_eq!(note(cx), "Needs a caption");
    click(cx, "canvas:blur");
    keys(cx, "delete");
    assert_eq!(view.read_with(cx, |s, _| s.diagram.data.items.len()), 3);
    assert_eq!(note(cx), "Link an image and a caption");
}

#[gpui::test]
fn a_file_moves_into_another_folder(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, "tree");
    focus_first(cx);
    keys(cx, "end space right enter");
    let inside = view.read_with(cx, |s, _| {
        let archive = s.paths.iter().find(|item| item.label == "archive");
        let children = archive.and_then(|item| item.children.as_ref());
        children.map(Vec::len)
    });
    assert_eq!(inside, Some(1));
}
