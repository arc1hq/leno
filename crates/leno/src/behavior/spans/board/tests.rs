use super::{Board, Effect, Key, NEW, Notice, Sheet};
use crate::behavior::{
    roving::Arrow,
    spans::{Action, Axis, Edge, Options, Span},
};

const DAY: f64 = 1440.;

/// A week whose columns are 100 wide, with one pixel for each minute.
fn week() -> Sheet {
    let options = Options {
        max: 7. * DAY,
        step: 15.,
        click_size: Some(60.),
        fold: 7,
        overhang: true,
        ..Options::default()
    };
    Sheet {
        draws: true,
        start: Some(540.),
        ..Sheet::new(options, "week")
    }
}

fn days() -> Sheet {
    let options = Options {
        axis: Axis::Horizontal,
        max: 7.,
        overhang: true,
        ..Options::default()
    };
    Sheet::new(options, "days")
}

fn at(day: u8, from: f64, to: f64) -> (f64, f64) {
    let day = f64::from(day) * DAY;
    (day + from, day + to)
}

fn span(id: &str, (start, end): (f64, f64)) -> Span {
    Span::new(id, "week", start, end)
}

fn board(spans: &[Span]) -> Board {
    let mut board = Board::default();
    board.sync(&[week()], spans);
    board.measure(0, [700., 1440.]);
    board
}

fn arrow(arrow: Arrow) -> Key {
    Key::Arrow {
        arrow,
        shift: false,
    }
}

fn longer(arrow: Arrow) -> Key {
    Key::Arrow { arrow, shift: true }
}

/// Where a span is now, with its ends.
fn ends(board: &Board, id: &str) -> Option<(f64, f64)> {
    let pieces = (0..2).flat_map(|sheet| board.pieces(sheet));
    let found = pieces.into_iter().find(|piece| piece.span.id == id)?;
    Some((found.span.start, found.span.end))
}

fn asked(effects: &[Effect]) -> Option<(Action, f64, f64)> {
    effects.iter().find_map(|effect| match effect {
        Effect::Ask(change) => Some((change.action, change.span.start, change.span.end)),
        Effect::Open(_) | Effect::Say(..) | Effect::Reveal(..) => None,
    })
}

fn said(effects: &[Effect]) -> Vec<Notice> {
    let notice = |effect: &Effect| match effect {
        Effect::Say(notice, _) => Some(notice.clone()),
        Effect::Ask(_) | Effect::Open(_) | Effect::Reveal(..) => None,
    };
    effects.iter().filter_map(notice).collect()
}

fn press(board: &mut Board, key: Key) -> Vec<Effect> {
    board.key(key).unwrap_or_default()
}

#[test]
fn a_span_over_midnight_has_a_piece_in_each_column() {
    let board = board(&[
        span("deploy", at(0, 1380., 1500.)),
        span("early", at(1, 30., 90.)),
        span("before", (-60., 30.)),
    ]);
    let pieces = board.pieces(0);
    let drawn: Vec<_> = pieces
        .iter()
        .map(|p| (p.span.id.as_str(), p.index, p.strip, p.starts, p.ends))
        .collect();
    assert_eq!(
        drawn,
        [
            ("before", 0, 0, false, true),
            ("deploy", 0, 0, true, false),
            ("deploy", 1, 1, false, true),
            ("early", 0, 1, true, true),
        ]
    );
    let width = |at: usize| (pieces[at].rect[2] * 700.).round();
    assert_eq!([0, 1, 2, 3].map(width), [100., 100., 50., 50.]);
    assert!((pieces[2].rect[0] * 700. - 100.).abs() < 0.01);
    assert!((pieces[1].rect[3] * 1440. - 60.).abs() < 0.01);
}

#[test]
fn short_spans_are_drawn_longer_and_make_room_for_each_other() {
    let mut sheet = week();
    sheet.least = 30.;
    let mut board = Board::default();
    let late = span("late", at(0, 1435., 1440.));
    board.sync(
        &[sheet],
        &[
            span("a", at(0, 540., 545.)),
            span("b", at(0, 545., 550.)),
            late,
        ],
    );
    let rects: Vec<_> = board.pieces(0).iter().map(|p| p.rect).collect();
    assert!((rects[0][3] * 1440. - 30.).abs() < 0.01);
    assert!(rects[1][0] > rects[0][0], "they sit side by side");
    let end = (rects[2][1] + rects[2][3]) * 1440.;
    assert!((end - 1440.).abs() < 0.01, "{end}");
}

#[test]
fn a_press_near_an_end_resizes_and_the_middle_moves() {
    let spans = [span("a", at(0, 540., 600.)), span("b", at(1, 540., 550.))];
    let mut board = board(&spans);
    let edge = |board: &Board, at| board.hit(0, at).map(|(_, edge)| edge);
    assert_eq!(edge(&board, [50., 543.]), Some(Some(Edge::Start)));
    assert_eq!(edge(&board, [50., 596.]), Some(Some(Edge::End)));
    assert_eq!(edge(&board, [50., 570.]), Some(None));
    assert_eq!(
        edge(&board, [150., 545.]),
        Some(None),
        "a short one still moves"
    );
    assert_eq!(edge(&board, [50., 700.]), None);

    board.press(0, [50., 596.]);
    board.drag([50., 626.]);
    assert_eq!(board.action("a"), Some(Action::Resize));
    let effects = board.release();
    assert_eq!(asked(&effects), Some((Action::Resize, 540., 630.)));
    assert_eq!(said(&board.settle(Ok(()))), [Notice::Dropped]);
    assert_eq!(ends(&board, "a"), Some((540., 630.)));
}

#[test]
fn a_drag_by_the_second_half_moves_the_whole_span() {
    let mut board = board(&[span("deploy", at(0, 1380., 1500.))]);
    board.press(0, [150., 30.]);
    board.drag([250., 60.]);
    assert_eq!(ends(&board, "deploy"), Some(at(1, 1410., 1530.)));
    // Moving up joins both halves in one column, and the drag goes on.
    board.drag([250., 10.]);
    board.drag([150., 1000.]);
    assert_eq!(board.pieces(0).len(), 1);
    board.drag([150., 1400.]);
    let effects = board.release();
    assert_eq!(
        asked(&effects),
        Some((Action::Move, 1440. + 1305., 1440. + 1425.))
    );
}

#[test]
fn a_click_opens_and_a_refused_drag_puts_the_span_back() {
    let mut board = board(&[span("a", at(0, 540., 600.))]);
    board.press(0, [50., 570.]);
    board.drag([51., 571.]);
    assert_eq!(board.release(), [Effect::Open("a".into())]);
    assert_eq!(board.active(), Some("a"));
    board.press(0, [50., 570.]);
    board.drag([150., 570.]);
    assert!(asked(&board.release()).is_some());
    let effects = board.settle(Err("The room is taken.".into()));
    assert_eq!(
        effects,
        [Effect::Say(
            Notice::Refused("The room is taken.".into()),
            span("a", at(0, 540., 600.))
        )]
    );
    assert_eq!(ends(&board, "a"), Some(at(0, 540., 600.)));
    board.press(0, [50., 570.]);
    board.drag([50., 700.]);
    board.drag([50., 570.]);
    assert_eq!(board.release(), [], "a drag back to the start is no click");
}

#[test]
fn empty_time_draws_and_the_new_span_becomes_active() {
    let other = span("a", at(0, 540., 600.));
    let mut board = board(std::slice::from_ref(&other));
    board.press(0, [250., 600.]);
    board.drag([250., 690.]);
    assert_eq!(board.action(NEW), Some(Action::Draw));
    let (start, end) = at(2, 600., 690.);
    assert_eq!(asked(&board.release()), Some((Action::Draw, start, end)));
    assert_eq!(said(&board.settle(Ok(()))), [Notice::Added]);
    board.sync(&[week()], &[other.clone(), span("made", (start, end))]);
    assert_eq!(board.active(), Some("made"));

    board.press(0, [350., 600.]);
    let (start, end) = at(3, 600., 660.);
    assert_eq!(asked(&board.release()), Some((Action::Draw, start, end)));
    assert_eq!(
        board.settle(Err(String::new())),
        [],
        "a dialog may ask first"
    );
    assert_eq!(ends(&board, NEW), None);

    // From Thursday evening into Friday.
    board.press(0, [350., 1380.]);
    board.drag([450., 60.]);
    let (start, end) = (at(3, 1380., 0.).0, at(4, 0., 60.).1);
    assert_eq!(ends(&board, NEW), Some((start, end)));
    assert_eq!(said(&board.cancel()), [Notice::Discarded]);
    assert_eq!(board.release(), []);
}

#[test]
fn arrows_go_through_a_day_and_then_to_the_nearest_time_of_the_next() {
    let mut board = board(&[
        span("standup", at(0, 540., 570.)),
        span("left", at(0, 600., 690.)),
        span("right", at(0, 630., 720.)),
        span("focus", at(1, 1000., 1100.)),
        span("ship", at(3, 540., 600.)),
    ]);
    assert!(
        board
            .enter(None)
            .iter()
            .any(|e| matches!(e, Effect::Reveal(..)))
    );
    let steps = [
        (Arrow::Down, "left"),
        (Arrow::Right, "right"),
        (Arrow::Left, "left"),
        (Arrow::Up, "standup"),
        (Arrow::Right, "focus"),
        (Arrow::Right, "ship"),
        (Arrow::Right, "ship"),
        (Arrow::Left, "focus"),
        (Arrow::Down, "ship"),
        (Arrow::Up, "focus"),
        (Arrow::Up, "right"),
    ];
    for (at, (to, wanted)) in steps.into_iter().enumerate() {
        press(&mut board, arrow(to));
        assert_eq!(board.active(), Some(wanted), "step {at}, {to:?}");
    }
    press(&mut board, Key::Home);
    assert_eq!(board.active(), Some("standup"));
    press(&mut board, Key::End);
    assert_eq!(board.active(), Some("ship"));
    assert_eq!(press(&mut board, Key::Enter), [Effect::Open("ship".into())]);
    assert_eq!(board.key(longer(Arrow::Down)), None);
}

#[test]
fn every_span_can_be_reached_and_sheets_lead_to_each_other() {
    let sheets = [days(), week()];
    let trip = Span::new("trip", "days", 1., 3.);
    let spans = [
        trip,
        span("mon", at(0, 540., 570.)),
        span("tue", at(1, 540., 570.)),
        span("late", at(1, 900., 930.)),
    ];
    let mut board = Board::default();
    board.sync(&sheets, &spans);
    board.measure(0, [700., 24.]);
    board.measure(1, [700., 1440.]);
    board.set_active(Some("late".into()));
    for (to, wanted) in [
        (Arrow::Up, "tue"),
        (Arrow::Up, "trip"),
        (Arrow::Down, "tue"),
        (Arrow::Left, "mon"),
        (Arrow::Up, "trip"),
    ] {
        press(&mut board, arrow(to));
        assert_eq!(board.active(), Some(wanted), "{to:?}");
    }
}

#[test]
fn a_picked_up_span_moves_grows_and_drops_as_one_change() {
    let mut board = board(&[span("a", at(0, 540., 600.)), span("b", at(0, 660., 700.))]);
    board.set_active(Some("a".into()));
    assert_eq!(said(&press(&mut board, Key::Space)), [Notice::PickedUp]);
    assert!(board.is_carrying());
    for key in [
        arrow(Arrow::Right),
        arrow(Arrow::Down),
        longer(Arrow::Down),
        longer(Arrow::Down),
    ] {
        let effects = press(&mut board, key);
        assert_eq!(said(&effects), [Notice::Carried]);
        assert_eq!(asked(&effects), None);
    }
    assert_eq!(press(&mut board, arrow(Arrow::Left)).len(), 2);
    assert_eq!(
        press(&mut board, arrow(Arrow::Left)),
        [],
        "there is no day before"
    );
    let effects = press(&mut board, Key::Enter);
    assert_eq!(asked(&effects), Some((Action::Resize, 555., 645.)));
    assert_eq!(
        said(&board.settle(Err("No.".into()))),
        [Notice::Refused("No.".into())]
    );
    assert!(board.is_carrying(), "another place may do");
    assert_eq!(ends(&board, "a"), Some((555., 645.)));
    assert_eq!(said(&press(&mut board, Key::Escape)), [Notice::PutBack]);
    assert_eq!(ends(&board, "a"), Some((540., 600.)));
    assert!(!board.is_carrying());
    assert_eq!(board.key(Key::Escape), None);
}

#[test]
fn the_keyboard_adds_a_span_after_the_active_one_or_at_the_start() {
    let mut empty = board(&[]);
    assert_eq!(empty.key(arrow(Arrow::Down)), None);
    assert_eq!(said(&press(&mut empty, Key::New)), [Notice::PickedUp]);
    assert_eq!(ends(&empty, NEW), Some((540., 600.)));
    press(&mut empty, arrow(Arrow::Right));
    let (start, end) = at(1, 540., 600.);
    let effects = press(&mut empty, Key::Space);
    assert_eq!(asked(&effects), Some((Action::Draw, start, end)));
    assert_eq!(said(&empty.settle(Ok(()))), [Notice::Added]);

    let mut board = board(&[span("a", at(2, 600., 660.))]);
    board.set_active(Some("a".into()));
    press(&mut board, Key::New);
    assert_eq!(ends(&board, NEW), Some(at(2, 660., 720.)));
    assert_eq!(said(&press(&mut board, Key::Escape)), [Notice::Discarded]);
    assert_eq!(ends(&board, NEW), None);
    assert_eq!(board.active(), Some("a"));
}

#[test]
fn a_carried_span_jumps_over_taken_time() {
    let mut sheet = week();
    sheet.options.overlap = false;
    let mut board = Board::default();
    let spans = [span("a", at(0, 540., 600.)), span("b", at(0, 600., 690.))];
    board.sync(&[sheet], &spans);
    board.set_active(Some("a".into()));
    press(&mut board, Key::Space);
    press(&mut board, arrow(Arrow::Down));
    assert_eq!(ends(&board, "a"), Some((690., 750.)));
    press(&mut board, arrow(Arrow::Up));
    assert_eq!(ends(&board, "a"), Some((540., 600.)));
    assert_eq!(press(&mut board, longer(Arrow::Down)), []);
    press(&mut board, Key::Escape);
    press(&mut board, Key::New);
    assert_eq!(ends(&board, NEW), Some((690., 750.)));
}

#[test]
fn locked_spans_open_but_do_not_change() {
    let mut locked = span("a", at(0, 540., 600.));
    locked.disabled = true;
    let mut board = board(&[locked]);
    board.set_active(Some("a".into()));
    assert_eq!(said(&press(&mut board, Key::Space)), [Notice::Locked]);
    assert_eq!(said(&press(&mut board, Key::Delete)), [Notice::Locked]);
    board.press(0, [50., 545.]);
    board.drag([50., 700.]);
    assert!(!board.is_dragging());
    assert_eq!(board.release(), []);
    board.press(0, [50., 545.]);
    assert_eq!(board.release(), [Effect::Open("a".into())]);
}

#[test]
fn removal_ends_a_drag_and_hands_the_next_key_to_a_neighbor() {
    let (a, b) = (span("a", at(0, 540., 600.)), span("b", at(1, 540., 600.)));
    let c = span("c", at(5, 540., 600.));
    let mut board = board(&[a.clone(), b.clone(), c.clone()]);
    board.press(0, [150., 570.]);
    board.drag([150., 700.]);
    board.sync(&[week()], &[a.clone(), c.clone()]);
    assert_eq!(board.active(), Some("a"));
    assert!(!board.is_dragging());
    board.drag([150., 800.]);
    assert_eq!(board.release(), []);

    board.press(0, [50., 570.]);
    board.sync(&[week()], std::slice::from_ref(&c));
    assert_eq!(board.release(), [], "a span that went away does not open");

    board.sync(&[week()], &[a.clone(), b, c.clone()]);
    board.set_active(Some("b".into()));
    let effects = press(&mut board, Key::Delete);
    assert!(matches!(asked(&effects), Some((Action::Delete, ..))));
    assert_eq!(said(&board.settle(Ok(()))), [Notice::Deleted]);
    board.sync(&[week()], &[a, c]);
    assert_eq!(board.active(), Some("a"));

    press(&mut board, Key::Space);
    board.sync(&[week()], &[]);
    assert!(!board.is_carrying());
    assert_eq!(board.active(), None);
}

#[test]
fn columns_and_arrows_turn_around_from_right_to_left() {
    let mut sheet = week();
    sheet.options.rtl = true;
    let mut board = Board::default();
    board.sync(
        &[sheet],
        &[
            span("mon", at(0, 540., 600.)),
            span("tue", at(1, 540., 600.)),
        ],
    );
    board.measure(0, [700., 1440.]);
    assert!((board.pieces(0)[0].rect[0] * 700. - 600.).abs() < 0.01);
    board.set_active(Some("mon".into()));
    press(&mut board, arrow(Arrow::Left));
    assert_eq!(board.active(), Some("tue"));
    press(&mut board, Key::Space);
    press(&mut board, arrow(Arrow::Left));
    assert_eq!(ends(&board, "tue"), Some(at(2, 540., 600.)));
    press(&mut board, Key::Escape);
    board.press(0, [650., 570.]);
    board.drag([550., 570.]);
    assert_eq!(ends(&board, "mon"), Some(at(1, 540., 600.)));
}

#[test]
fn rows_of_different_heights_take_spans_from_each_other() {
    let options = Options {
        axis: Axis::Horizontal,
        ..Options::default()
    };
    let mut sheet = Sheet::new(options, "video");
    sheet.tracks = vec![("video".into(), 3.), ("sound".into(), 1.)];
    let clip = Span::new("clip", "video", 10., 30.);
    let mut board = Board::default();
    board.sync(&[sheet], &[clip, Span::new("song", "sound", 60., 90.)]);
    board.measure(0, [1000., 80.]);
    assert!((board.pieces(0)[0].rect[3] * 80. - 60.).abs() < 0.01);
    board.set_active(Some("clip".into()));
    press(&mut board, arrow(Arrow::Down));
    assert_eq!(board.active(), Some("song"));
    board.press(0, [200., 30.]);
    board.drag([250., 70.]);
    let Some(Effect::Ask(change)) = board.release().pop() else {
        panic!("no change");
    };
    assert_eq!(change.span, Span::new("clip", "sound", 15., 35.));
}

#[test]
fn a_view_opens_where_the_first_sheet_with_a_start_wants_it() {
    let mut week = week();
    week.start = Some(DAY + 540.);
    let mut board = Board::default();
    board.sync(&[days(), week], &[]);
    let Some((1, [x, y, ..])) = board.opening() else {
        panic!("no opening");
    };
    assert!((x * 7. - 1.).abs() < 0.001 && (y * 24. - 9.).abs() < 0.001);
    board.sync(&[days()], &[]);
    assert_eq!(board.opening(), None);
}

#[test]
fn a_row_can_keep_all_spans_equally_tall() {
    let mut row = days();
    row.options.lanes = 3;
    let trip = Span::new("trip", "days", 0., 3.);
    let mut board = Board::default();
    board.sync(&[row], &[trip, Span::new("fair", "days", 2., 4.)]);
    let rows: Vec<_> = board.pieces(0).iter().map(|piece| piece.rect).collect();
    assert!((rows[0][3] * 3. - 1.).abs() < 0.001 && rows[0][1] == 0.);
    assert!((rows[1][3] * 3. - 1.).abs() < 0.001 && (rows[1][1] * 3. - 1.).abs() < 0.001);
}
