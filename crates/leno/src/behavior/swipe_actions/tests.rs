use super::*;

fn row() -> Row {
    Row {
        width: 200.0,
        start: Tray {
            width: 80.0,
            actions: 2,
        },
        end: Tray {
            width: 40.0,
            actions: 1,
        },
        ..Row::default()
    }
}

#[test]
fn scrolling_and_tap_do_not_start_drags() {
    let mut s = SwipeActions::default();
    assert!(s.show(1, row(), Side::Start));
    s.begin(1, row(), [0.0; 2], Ms(1));
    assert_eq!(s.update([4.0, 5.0], Ms(2)), Motion::Waiting);
    assert!(!s.begin(2, row(), [0.0; 2], Ms(3)));
    assert_eq!(s.update([8.0, 8.0], Ms(4)), Motion::Scroll);
    assert_eq!(s.side(&1), Some(Side::Start));
    s.begin(1, row(), [0.0; 2], Ms(6));
    s.finish(Ms(9), false, |_, _| false);
    assert_eq!(s.open(), None);
}

#[test]
fn flick_overrides_distance_but_a_stale_release_settles_by_width() {
    let mut s = SwipeActions::default();
    for (now, expected) in [(Ms(21), Some(Side::Start)), (Ms(100), None)] {
        s.close();
        s.begin(1, row(), [0.0; 2], Ms(1));
        s.update([12.0, 1.0], Ms(20));
        s.finish(now, false, |_, _| false);
        assert_eq!(s.side(&1), expected);
    }
    s.begin(1, row(), [0.0; 2], Ms(150));
    s.update([40.0, 0.0], Ms(200));
    s.finish(Ms(300), false, |_, _| false);
    assert_eq!(s.side(&1), Some(Side::Start));
    s.begin(1, row(), [0.0; 2], Ms(310));
    s.update([-12.0, 0.0], Ms(320));
    s.finish(Ms(321), false, |_, _| false);
    assert_eq!(s.open(), None);
}

#[test]
fn full_swipe_is_optional_and_a_veto_reveals_the_actions() {
    let mut s = SwipeActions::default();
    let row = Row {
        full_swipe: Some(FULL_SWIPE),
        rtl: true,
        ..row()
    };
    for (accept, canceled) in [(false, false), (true, true), (true, false)] {
        s.close();
        s.begin(2, row, [0.0; 2], Ms(0));
        s.update([-120.0, 0.0], Ms(20));
        assert!(s.draft(&2).unwrap().full);
        let fired = s.finish(Ms(30), canceled, |k, side| {
            assert!(!canceled);
            assert_eq!((*k, side), (2, Side::Start));
            accept
        });
        assert_eq!(fired, accept && !canceled);
        assert_eq!(s.open().is_none(), fired);
    }
}

#[test]
fn absent_actions_resist_overscroll_and_cannot_open() {
    let mut s = SwipeActions::default();
    let row = Row {
        end: Tray::default(),
        ..row()
    };
    s.begin(3, row, [0.0; 2], Ms(1));
    s.update([-60.0, 0.0], Ms(10));
    assert!((-60.0..0.0).contains(&s.offset(&3, row)));
    s.finish(Ms(11), false, |_, _| true);
    assert_eq!(s.open(), None);
    assert_eq!(s.key(3, row, Key::Left, None), None);
}

#[test]
fn keyboard_obeys_direction_tab_stops_and_one_open_row() {
    let mut s = SwipeActions::default();
    let rtl = Row { rtl: true, ..row() };
    assert_eq!(
        s.key(1, rtl, Key::Left, None),
        Some(Focus::Action(Side::Start, 0))
    );
    assert_eq!(
        s.key(1, rtl, Key::Left, Some(0)),
        Some(Focus::Action(Side::Start, 1))
    );
    assert_eq!(s.key(1, rtl, Key::Left, Some(1)), Some(Focus::Row));
    assert_eq!(s.open(), None);
    s.show(1, row(), Side::Start);
    s.show(2, row(), Side::End);
    assert_eq!(s.side(&1), None);
    assert_eq!(s.key(2, row(), Key::Escape, None), Some(Focus::Row));
    s.show(1, row(), Side::Start);
    assert!(!s.outside(Some(&1)));
    assert!(s.outside(None));
}

#[test]
fn a_second_contact_cannot_interrupt_and_disabling_drops_a_live_swipe() {
    let mut s = SwipeActions::default();
    s.show(1, row(), Side::Start);
    s.begin(1, row(), [0.0; 2], Ms(0));
    s.update([60.0, 0.0], Ms(20));
    assert!(!s.begin(2, row(), [0.0; 2], Ms(22)));
    assert!(!s.outside(None));
    s.disable(&1);
    assert!(s.draft(&1).is_none());
    assert!(!s.finish(Ms(30), false, |_, _| true));
    assert!(s.open().is_none());
}

#[test]
fn a_wide_tray_opens_without_running_its_action() {
    let mut s = SwipeActions::default();
    let row = Row {
        start: Tray {
            width: 160.0,
            actions: 2,
        },
        full_swipe: Some(FULL_SWIPE),
        ..row()
    };
    s.show(1, row, Side::Start);
    s.begin(1, row, [0.0; 2], Ms(0));
    s.update([10.0, 0.0], Ms(20));
    assert!(!s.draft(&1).unwrap().full);
    assert!(s.velocity(Ms(20)) > 0.0);
    assert!(!s.finish(Ms(30), false, |_, _| unreachable!()));
    assert_eq!((s.side(&1), s.velocity(Ms(30))), (Some(Side::Start), 0.0));
    s.begin(1, row, [0.0; 2], Ms(40));
    s.update([40.0, 0.0], Ms(60));
    assert!(s.finish(Ms(70), false, |_, _| true));
}

#[test]
fn a_button_shows_each_tray_in_turn() {
    let mut s = SwipeActions::default();
    assert_eq!(s.cycle(1, row()), Some(Side::End));
    assert_eq!(s.cycle(1, row()), Some(Side::Start));
    assert_eq!(s.cycle(1, row()), None);
    assert_eq!(s.open(), None);
    let end_only = Row {
        start: Tray::default(),
        ..row()
    };
    s.cycle(1, end_only);
    assert_eq!(s.cycle(2, end_only), Some(Side::End));
    assert_eq!(s.cycle(2, end_only), None);
    let disabled = Row {
        disabled: true,
        ..row()
    };
    assert_eq!(s.cycle(1, disabled), None);
}

#[test]
fn canceling_puts_the_row_back_where_it_was() {
    let mut s = SwipeActions::default();
    assert!(!s.cancel());
    for open in [None, Some(Side::Start)] {
        s.close();
        if let Some(side) = open {
            s.show(1, row(), side);
        }
        s.begin(1, row(), [0.0; 2], Ms(0));
        assert!(!s.cancel(), "nothing moved yet");
        s.begin(1, row(), [0.0; 2], Ms(0));
        s.update([-60.0, 0.0], Ms(20));
        assert!(s.cancel());
        assert_eq!((s.side(&1), s.draft(&1)), (open, None));
    }
}
