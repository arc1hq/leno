use super::{Active, Focus, FocusRecovery, KeepFocus, keep_focus};

#[test]
fn the_innermost_part_supplies_its_latest_props_after_detachment() {
    let mut recovery = FocusRecovery::new();
    recovery.bind(1, "parent", 0, &[3, 2, 1]);
    recovery.bind(2, "child", 0, &[3, 2, 1]);
    recovery.bind(2, "child", 1, &[3, 2, 1]);
    assert_eq!(recovery.holder(), Some(&2));
    recovery.focus_out(&[3, 2, 1]);
    recovery.flush(&[], |id| *id == 1, |_| None);
    recovery.unbind(&2, &[]);
    assert!(recovery.needs_flush());
    let effect = recovery.flush(
        &[],
        |id| *id == 1,
        |lost| {
            assert_eq!((lost.key, lost.element), ("child", 2));
            Some(lost.props)
        },
    );
    assert_eq!(
        effect,
        Some(Focus {
            element: 1,
            prevent_scroll: true
        })
    );
    assert!(!recovery.needs_flush());
}

#[test]
fn blur_on_a_connected_item_or_focus_taken_in_the_meantime_cancels_recovery() {
    let mut recovery = FocusRecovery::new();
    recovery.bind(1, "a", (), &[]);
    recovery.focus_in(&[2, 1]);
    recovery.focus_out(&[2, 1]);
    recovery.flush(&[], |_| true, |_| None);
    recovery.unbind(&1, &[]);
    assert!(!recovery.needs_flush());
    recovery.bind(1, "a", (), &[1]);
    recovery.unbind(&1, &[1]);
    assert_eq!(recovery.flush(&[3], |_| true, |_| Some(4)), None);
}

#[test]
fn rebinding_keeps_focus_and_a_later_removal_checks_the_fallback_is_connected() {
    let mut recovery = FocusRecovery::new();
    recovery.bind(1, "a", (), &[1]);
    recovery.unbind(&1, &[1]);
    recovery.bind(1, "b", (), &[1]);
    assert_eq!(recovery.flush(&[1], |_| true, |_| Some(4)), None);
    recovery.unbind(&1, &[]);
    assert_eq!(
        recovery.flush(
            &[],
            |_| false,
            |lost| {
                assert_eq!(lost.key, "b");
                Some(4)
            }
        ),
        None
    );
}

#[test]
fn both_restore_attempts_resolve_the_current_target_and_respect_other_focus() {
    let mut wait = KeepFocus::default();
    assert_eq!(wait.restore(Some(1), Active::Page).unwrap().element, 1);
    assert_eq!(wait.restore(Some(2), Active::Detached).unwrap().element, 2);
    assert_eq!(wait.restore(Some(3), Active::Page), None);
    for active in [
        Active::Hidden,
        Active::Inert,
        Active::Disabled,
        Active::Ancestor,
    ] {
        assert_eq!(
            keep_focus(Some(1), active),
            Some(Focus {
                element: 1,
                prevent_scroll: false
            })
        );
    }
    assert_eq!(keep_focus(Some(1), Active::Target), None);
    assert_eq!(keep_focus(Some(1), Active::Elsewhere), None);
}
