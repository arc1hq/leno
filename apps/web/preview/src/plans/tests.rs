use crate::{State, moving, runtime, runtime_at_width};
use leno_rune::spans::piece_key;
use leno_rune_ui::week_view::Moment;
use rune::{Key, Runtime};

/// The view scrolls to the first working hour once it is laid out.
fn week() -> Runtime<State> {
    let mut rt = runtime("week-view");
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.1);
    }
}

fn drag(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    settle(rt);
    rt.pointer_move(to.0, to.1);
    settle(rt);
    rt.pointer_up(to.0, to.1);
    settle(rt);
}

fn keys(rt: &mut Runtime<State>, keys: &[Key]) {
    for key in keys {
        rt.key(key.clone().into());
        settle(rt);
    }
}

fn space() -> Key {
    Key::Text(" ".into())
}

#[test]
fn a_meeting_moves_to_another_day_but_not_into_lunch() {
    let mut rt = week();
    let event = |rt: &Runtime<State>| rt.find(&piece_key("week", "review", 0)).unwrap();
    let day = rt.find("week-day-14").unwrap().0 - rt.find("week-day-13").unwrap().0;
    let (x, y) = event(&rt);
    drag(&mut rt, (x, y), (x - day, y));
    let slot = rt.state.plans.plan.slot("review").unwrap();
    assert_eq!(slot.start, Moment::new(12, 9 * 60 + 30));
    assert!(rt.state.feedback.toasts.is_empty());

    let (x, y) = event(&rt);
    drag(&mut rt, (x, y), (x, y + 64.0));
    assert_eq!(rt.state.plans.plan.slot("review"), Some(slot));
    assert!(!rt.state.feedback.toasts.is_empty());
}

#[test]
fn the_keyboard_adds_and_removes_a_meeting() {
    let mut rt = week();
    let count = |rt: &Runtime<State>| rt.state.plans.plan.events().count();
    let before = count(&rt);
    keys(&mut rt, &[Key::Tab, Key::Text("n".into()), Key::Enter]);
    assert_eq!(count(&rt), before + 1);
    keys(&mut rt, &[Key::Delete]);
    assert_eq!(count(&rt), before);
}

#[test]
fn a_meeting_becomes_a_whole_day() {
    let mut rt = week();
    let (x, y) = rt.find(&piece_key("week", "interview", 0)).unwrap();
    let (_, top) = rt.find(&piece_key("week", "report", 0)).unwrap();
    drag(&mut rt, (x, y), (x, top));
    assert!(rt.state.plans.plan.slot("interview").unwrap().all_day);
}

fn column(rt: &Runtime<State>, key: &str) -> Vec<&'static str> {
    let mut columns = rt.state.plans.cards.columns.iter();
    let found = columns.find(|(column, ..)| *column == key);
    found.map_or_default(|(.., cards)| cards.clone())
}

fn card(key: &str) -> String {
    leno_rune::transfer::card_key("features", key)
}

#[test]
fn a_full_column_takes_no_more_cards() {
    let mut rt = runtime("board");
    let move_right = [space(), Key::Right, space()];
    rt.update(|_, tx| tx.focus("features", true));
    rt.frame(0.1);
    keys(&mut rt, &move_right);
    assert_eq!(column(&rt, "doing").len(), 2);
    let (from, to) = (
        rt.find(&card("export")).unwrap(),
        rt.find(&card("sync")).unwrap(),
    );
    drag(&mut rt, from, to);
    assert_eq!(column(&rt, "doing").len(), 2);
    assert_eq!(column(&rt, "next"), ["export", "search"]);
}

#[test]
fn two_cards_together_do_not_go_past_the_limit() {
    let mut rt = runtime("board");
    rt.update(|s, _| s.plans.board.select(["dark", "export"]));
    rt.frame(0.1);
    let (from, to) = (
        rt.find(&card("dark")).unwrap(),
        rt.find(&card("sync")).unwrap(),
    );
    drag(&mut rt, from, to);
    assert_eq!(column(&rt, "doing"), ["sync"]);
    assert_eq!(column(&rt, "next"), ["dark", "export", "search"]);
}

#[test]
fn a_vote_counts_once_and_leaves_the_card_alone() {
    let mut rt = runtime_at_width("board", 264.0);
    let votes = |rt: &Runtime<State>| {
        let card = rt.state.plans.cards.card("dark");
        card.map_or_default(moving::Card::votes)
    };
    let at = rt.find("vote-dark").unwrap();
    for count in ["9 votes", "8 votes"] {
        rt.pointer_move(at.0, at.1);
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        rt.frame(0.1);
        assert_eq!(votes(&rt), count);
    }
    assert_eq!(rt.state.plans.board.selected(), Vec::<String>::new());
}
