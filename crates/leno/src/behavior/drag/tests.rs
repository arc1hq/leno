use super::*;

#[test]
fn defers_capture_coalesces_and_flushes_before_cancelling() {
    let (mut drag, begin) = Drag::begin(
        7,
        [0.0; 2],
        Options {
            threshold: THRESHOLD,
            lock_mouse: true,
            cancel_on_escape: true,
        },
    );
    assert_eq!(begin, []);
    assert_eq!(drag.update(2, [20.0, 2.0], None), []);
    assert_eq!(drag.update(7, [2.0, 2.0], None), []);
    assert_eq!(drag.escape(), []);
    assert_eq!(
        drag.update(7, [3.0, 2.0], None),
        [
            Effect::Start,
            Effect::Capture,
            Effect::RequestLock,
            Effect::Frame
        ]
    );
    assert_eq!(drag.update(7, [3.0, 2.0], Some([4.0, 3.0])), []);
    assert_eq!(
        drag.escape(),
        [
            Effect::SuppressClick,
            Effect::Move(Sample {
                at: [3.0, 2.0],
                movement: [7.0, 5.0],
                locked: true
            }),
            Effect::Release,
            Effect::Unlock,
            Effect::End {
                at: [3.0, 2.0],
                cancelled: true
            }
        ]
    );
    assert!(drag.frame().is_none());
    assert_eq!(drag.end(7, [0.0; 2], false), []);
}

#[test]
fn rejecting_a_drag_drops_pending_motion() {
    let (mut drag, _) = Drag::begin(1, [0.0; 2], Options::default());
    drag.update(1, [10.0, 0.0], None);
    assert_eq!(drag.stop(), [Effect::Release]);
    assert!(drag.frame().is_none());
    assert_eq!(
        Preview::new([10.0, 20.0, 50.0, 10.0], [25.0, 25.0]).at([50.0, 30.0]),
        [35.0, 25.0, 50.0, 10.0]
    );
}
