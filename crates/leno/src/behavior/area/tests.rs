use super::*;

fn key(key: Key, shift: bool) -> Input {
    let mut event = KeyEvent::new(key);
    event.modifiers.shift = shift;
    Input::Key(event)
}

const BOUNDS: Rect = [20.0, 30.0, 200.0, 100.0];

#[test]
fn rtl_drag_projects_back_to_the_same_screen_position() {
    let mut area = Area {
        rtl: true,
        ..Area::default()
    };
    let at = [70.0, 105.0];
    let effects = area.on(Input::Down { at, bounds: BOUNDS });
    assert_eq!(
        effects,
        [
            Effect::Changed([0.75, 0.25], Reason::TrackPress),
            Effect::FocusThumb
        ]
    );
    assert_eq!(area.thumb(BOUNDS), at);
    assert_eq!(
        area.value_text("Saturation", "Lightness"),
        "Saturation 75%, Lightness 25%"
    );
    area.on(Input::Move {
        at: [-100.0, 400.0],
        bounds: BOUNDS,
    });
    assert_eq!(
        area.on(Input::Up),
        [Effect::Commit([1.0, 0.0], Reason::Drag)]
    );
    assert_eq!(area.on(Input::Up), []);
}

#[test]
fn vetoed_move_preserves_the_press_commit_and_disabling_ends_the_drag() {
    let mut area = Area::default();
    area.on(Input::Down {
        at: [20.0, 30.0],
        bounds: BOUNDS,
    });
    area.on_checked(
        Input::Move {
            at: [220.0, 130.0],
            bounds: BOUNDS,
        },
        |_, _| false,
    );
    assert_eq!(
        area.on(Input::Disabled(true)),
        [Effect::Commit([0.0, 1.0], Reason::TrackPress)]
    );
    assert_eq!(area.on(key(Key::Arrow(Arrow::Right), false)), []);
    assert_eq!(
        area.on(Input::Move {
            at: [220.0, 130.0],
            bounds: BOUNDS
        }),
        []
    );
}

#[test]
fn keys_step_on_each_grid_with_rtl_and_shift() {
    let mut area = Area::new(
        [0.0, 0.0],
        Steps::new(1.0, 24.0, 2.0),
        Steps::new(-50.0, 50.0, 5.0),
    );
    area.rtl = true;
    let mut event = KeyEvent::new(Key::Arrow(Arrow::Up));
    event.modifiers.command = true;
    assert_eq!(area.on(Input::Key(event)), []);
    let effects = area.on(key(Key::Arrow(Arrow::Left), true));
    assert_eq!(
        effects.last(),
        Some(&Effect::Commit([21.0, 0.0], Reason::StepKey))
    );
    area.on(key(Key::PageUp, true));
    area.on(key(Key::End, false));
    assert_eq!(area.value(), [23.0, 10.0]);
    assert_eq!(area.on(key(Key::End, false)), []);
}

#[test]
fn cancel_goes_back_to_the_start_of_the_drag_without_a_commit() {
    let mut area = Area::default();
    area.on(Input::Set([0.5, 0.5]));
    let press = Input::Down {
        at: [20.0, 30.0],
        bounds: BOUNDS,
    };
    area.on(press);
    area.on(Input::Move {
        at: [220.0, 130.0],
        bounds: BOUNDS,
    });
    assert_eq!(
        area.on(Input::Cancel),
        [Effect::Changed([0.5, 0.5], Reason::Drag)]
    );
    assert!(!area.dragging());
    assert_eq!(area.on(Input::Cancel), []);
    assert_eq!(area.on(Input::Up), []);

    area.on_checked(press, |_, _| false);
    assert_eq!(area.on(Input::Cancel), []);
}
