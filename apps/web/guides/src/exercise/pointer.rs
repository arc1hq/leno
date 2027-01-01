use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::{auto_scroll, drag, hold};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "auto_scroll" => auto_scroll(),
        "drag" => drag(),
        "hold" => hold(),
        _ => return None,
    })
}

fn auto_scroll() -> Exercise {
    use auto_scroll::{AutoScroll, Inset, Scroller};
    let mut list = Scroller {
        key: 1,
        parent: None,
        bounds: [0., 0., 180., 240.],
        inset: Inset::default(),
        offset: [0., 90.],
        limit: [0., 100.],
    };
    let mut scroll = AutoScroll::default();
    scroll.edge = 24.;
    scroll.speed = 12.;
    demo(
        "Advance one frame near the top, center or bottom. The scroll offset stops at 100.",
        &["Top", "Center", "Bottom"],
        move |i| {
            scroll.update([90., [12., 120., 228.][i]]);
            let steps = scroll.tick(Some(&1), std::slice::from_ref(&list));
            let by = steps.first().map_or(0., |step| step.by[1]);
            list.offset[1] += by;
            format!("Scroll {by:+.0} · Offset {:.0}", list.offset[1])
        },
    )
}

fn drag() -> Exercise {
    demo(
        "Try a drag with a 5 px threshold. Compare a short move with one that starts capture.",
        &["Move 2 px", "Move 5 px", "Move 8 px"],
        |i| {
            let (mut model, _) = drag::Drag::begin(
                1,
                [0.; 2],
                drag::Options {
                    threshold: 5.,
                    ..Default::default()
                },
            );
            let effects = model.update(1, [[2., 5., 8.][i], 0.], None);
            if effects.is_empty() {
                "Waiting for movement".into()
            } else {
                format!("{effects:?}")
            }
        },
    )
}

fn hold() -> Exercise {
    use hold::{Effect, Hold, Input, Source};
    demo(
        "Hold Space for a set duration. A full hold replaces the click.",
        &["150 ms", "450 ms", "600 ms"],
        |i| {
            let mut press = Hold::default();
            let source = Source::Key(' ');
            press.on(
                Input::Down {
                    source,
                    at: [0.; 2],
                },
                Ms(0),
            );
            let now = Ms([150, 450, 600][i]);
            let events = press.on(Input::Wake, now);
            press.on(Input::Up(source), now);
            if events.iter().any(|e| matches!(e, Effect::Hold { .. })) {
                "Hold".into()
            } else {
                "Click".into()
            }
        },
    )
}
