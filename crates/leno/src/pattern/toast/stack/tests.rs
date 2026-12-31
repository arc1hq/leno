use super::*;

const STACK: Stack = Stack {
    width: 360.0,
    gap: 12.0,
    peek: 12.0,
    shrink: 0.1,
    travel: 1.5,
};

fn toast(id: &str, index: usize) -> Shown<'_, ()> {
    Shown {
        id,
        data: &(),
        index,
        limited: false,
        closing: false,
        left_by: None,
    }
}

fn height(id: &str) -> f32 {
    match id {
        "tall" => 100.0,
        _ => 60.0,
    }
}

fn top(pose: Pose) -> f32 {
    pose.y - pose.scale * pose.height
}

#[test]
fn a_collapsed_stack_peeks_evenly_above_the_front_toast() {
    let shown = [toast("front", 0), toast("tall", 1), toast("back", 2)];
    let Layout { poses, extent } = STACK.layout(&shown, false, height);
    assert_eq!(
        poses.iter().map(|p| p.height).collect::<Vec<_>>(),
        [60.0; 3]
    );
    for (pose, expected) in poses.iter().zip([-60.0, -72.0, -84.0]) {
        assert!((top(*pose) - expected).abs() < 1e-3, "{pose:?}");
    }
    assert_eq!(
        poses.iter().map(|p| p.behind).collect::<Vec<_>>(),
        [false, true, true]
    );
    assert_eq!(extent, 84.0);
}

#[test]
fn an_expanded_stack_separates_toasts_by_their_own_heights() {
    let shown = [toast("front", 0), toast("tall", 1), toast("back", 2)];
    let Layout { poses, extent } = STACK.layout(&shown, true, height);
    assert_eq!(
        poses.iter().map(|p| p.y).collect::<Vec<_>>(),
        [0.0, -72.0, -184.0]
    );
    assert_eq!(poses.iter().map(|p| p.scale).collect::<Vec<_>>(), [1.0; 3]);
    assert!(poses.iter().all(|p| !p.behind));
    assert_eq!(extent, 244.0);
}

#[test]
fn closing_toasts_leave_the_way_they_were_swiped_and_free_their_slot() {
    let leaving = |left_by| Shown {
        closing: true,
        left_by,
        ..toast("tall", 0)
    };
    for (left_by, x, y) in [
        (None, 0.0, 150.0),
        (Some(Direction::Down), 0.0, 150.0),
        (Some(Direction::Up), 0.0, -150.0),
        (Some(Direction::Right), 540.0, 0.0),
        (Some(Direction::Left), -540.0, 0.0),
    ] {
        let shown = [leaving(left_by), toast("next", 0)];
        let Layout { poses, extent } = STACK.layout(&shown, false, height);
        assert_eq!((poses[0].x, poses[0].y, poses[0].opacity), (x, y, 0.0));
        assert_eq!((poses[1].y, poses[1].opacity), (0.0, 1.0));
        assert_eq!(extent, 60.0);
    }
}

#[test]
fn toasts_past_the_limit_fade_without_widening_the_hover_area() {
    let last = Shown {
        limited: true,
        ..toast("over", 1)
    };
    let shown = [toast("front", 0), last];
    for (expanded, extent) in [(false, 60.0), (true, 60.0)] {
        let layout = STACK.layout(&shown, expanded, height);
        assert_eq!(layout.poses[1].opacity, 0.0);
        assert_eq!(layout.extent, extent);
    }
}

#[test]
fn a_deep_stack_never_scales_below_zero_and_an_empty_one_has_no_extent() {
    let shown = [toast("front", 0), toast("deep", 40)];
    assert_eq!(STACK.layout(&shown, false, height).poses[1].scale, 0.0);
    let none: [Shown<'_, ()>; 0] = [];
    assert_eq!(STACK.layout(&none, true, height).extent, 0.0);
}
