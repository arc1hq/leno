use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::{
    area, auto_scroll, drag, hold, movement, reorder, resize, swipe, swipe_actions as tray,
    transfer, tree_reorder as tree,
};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "area" => area(),
        "auto_scroll" => auto_scroll(),
        "drag" => drag(),
        "hold" => hold(),
        "movement" => movement(),
        "resize" => resize(),
        "swipe" => swipe(),
        "swipe_actions" => swipe_actions(),
        "reorder" => reorder(),
        "tree_reorder" => tree_reorder(),
        "transfer" => transfer(),
        _ => return None,
    })
}

fn area() -> Exercise {
    let mut field = area::Area::default();
    demo(
        "Pick a point on a 100 × 100 field. The vertical value increases upward.",
        &["Top left", "Center", "Bottom right"],
        move |i| {
            field.on(area::Input::Down {
                at: [[0., 0.], [50., 50.], [100., 100.]][i],
                bounds: [0., 0., 100., 100.],
            });
            field.on(area::Input::Up);
            let [x, y] = field.value();
            format!("x {x:.2} · y {y:.2}")
        },
    )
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

fn movement() -> Exercise {
    demo(
        "Drag 22 screen pixels at different zoom levels. The drop snaps to a 4-unit grid.",
        &["1×", "2×", "4×"],
        |i| {
            let mut motion = movement::Movement::default();
            motion.grid.scale = [1., 2., 4.][i];
            motion.grid.step = 4.;
            let items = [movement::Item::new(1, [0.; 2])];
            motion.begin([0.; 2], &items);
            motion.update([22., 0.]);
            let x = motion.offset(&1).unwrap_or_default()[0];
            let snapped = motion.finish(&items).map_or(0., |m| m.positions[0].1[0]);
            format!("Draft {x} · Dropped {snapped}")
        },
    )
}

fn resize() -> Exercise {
    demo(
        "Shrink the box to its minimum size from different edges. Watch which origin moves.",
        &["West", "East", "North", "South"],
        |i| {
            use resize::{Handle, Key, KeyEvent, Resize};
            let mut editor = Resize::default();
            editor.limits.min = [60., 30.];
            let edge = [Handle::West, Handle::East, Handle::North, Handle::South][i];
            let rect = [20., 10., 140., 70.];
            let [x, y, w, h] = editor
                .key("cover", rect, edge, KeyEvent::new(Key::Home))
                .map_or(rect, |c| c.rect);
            format!("Origin ({x}, {y}) · {w} × {h}")
        },
    )
}

fn swipe() -> Exercise {
    use swipe::{Direction, Input, Release, Swipe};
    demo(
        "Pull a 240 px drawer down slowly. Compare travel with the dismissal threshold.",
        &["60 px", "100 px", "180 px"],
        |i| {
            let mut drawer = Swipe::new(&[Direction::Down]).extent(240.);
            drawer.on(Input::Down { now: Ms(0) });
            drawer.on(Input::Move {
                dx: 0.,
                dy: [60., 100., 180.][i],
                now: Ms(600),
            });
            let progress = drawer.progress();
            let result = match drawer.on(Input::Up { now: Ms(900) }) {
                Some(Release::Dismissed(..)) => "Dismiss",
                _ => "Return",
            };
            format!("{:.0}% · {result}", progress * 100.)
        },
    )
}

fn swipe_actions() -> Exercise {
    use tray::{Row, SwipeActions, Tray};
    demo(
        "Reveal an 80 px tray with a slow swipe. Press outside to close it.",
        &["Swipe 15 px", "Swipe 60 px", "Outside"],
        move |i| {
            let row = Row {
                width: 240.,
                start: Tray {
                    width: 80.,
                    actions: 1,
                },
                ..Row::default()
            };
            let mut actions = SwipeActions::default();
            actions.begin(1, row, [0.; 2], Ms(0));
            actions.update([if i == 0 { 15. } else { 60. }, 0.], Ms(200));
            actions.finish(Ms(500), false, |_, _| false);
            if i == 2 {
                actions.outside(None);
            }
            format!("Tray offset · {} px", actions.offset(&1, row))
        },
    )
}

fn reorder() -> Exercise {
    let mut queue = reorder::Reorder::new(vec!["Draft", "Review", "Publish"]);
    demo(
        "Move Review within the queue. Each action picks up, moves and drops the row.",
        &["Up", "Down"],
        move |i| {
            use reorder::Key;
            queue.keydown(&"Review", Key::Space, Ms(0));
            queue.keydown(&"Review", if i == 0 { Key::Up } else { Key::Down }, Ms(0));
            if let Some(change) = queue.keydown(&"Review", Key::Enter, Ms(0)).proposal {
                queue.sync(change.value, Ms(0));
            }
            queue.order().join(" → ")
        },
    )
}

fn tree_reorder() -> Exercise {
    demo(
        "Move the Icons folder and its child. A parent cannot move inside its own child.",
        &["Original", "Promote", "Into child"],
        |i| {
            use tree::Row;
            let mut rows = vec![
                Row::new("Assets", 0),
                Row::new("Icons", 1),
                Row::new("Save", 2),
            ];
            if i > 0 {
                rows = tree::moved_rows(
                    &rows,
                    &"Icons",
                    if i == 1 { None } else { Some(&"Save") },
                    0,
                );
            }
            rows.iter()
                .map(|r| format!("{} ({})", r.key, r.depth))
                .collect::<Vec<_>>()
                .join(" · ")
        },
    )
}

fn transfer() -> Exercise {
    demo(
        "Move a task to the next column. Cancel to restore its original column.",
        &["Move", "Move and cancel"],
        |i| {
            use reorder::Key;
            let mut board = transfer::Transfer::new(vec![("Inbox", vec![1]), ("Active", vec![])]);
            board.keydown(&1, Key::Space, Ms(0));
            board.keydown(&1, Key::Right, Ms(20));
            board.keydown(&1, if i == 0 { Key::Space } else { Key::Escape }, Ms(40));
            format!(
                "Inbox {} · Active {}",
                board.lists()[0].1.len(),
                board.lists()[1].1.len()
            )
        },
    )
}
