use super::{Exercise, demo};
use leno::behavior::{
    cell_range, choice, connect, grid, lasso, popup_controller as popup, roving::Arrow, spans,
    viewport,
};
use leno::{Ms, Reason};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "choice" => choice(),
        "popup_controller" => popup_controller(),
        "cell_range" => cell_range(),
        "viewport" => viewport(),
        "connect" => connect(),
        "lasso" => lasso(),
        "spans" => spans(),
        _ => return None,
    })
}

fn choice() -> Exercise {
    let mut cart = choice::Choice::multiple(vec!["Work"]).limited_to(2);
    demo(
        "Work starts selected. Try selecting all three with a limit of two.",
        &["Work", "Links", "Settings"],
        move |i| {
            let changed = cart.on(choice::Input::Press(["Work", "Links", "Settings"][i]));
            if !changed {
                "Limit reached · ".to_owned() + &cart.value().join(", ")
            } else if cart.is_empty() {
                "Empty".into()
            } else {
                cart.value().join(", ")
            }
        },
    )
}

fn popup_controller() -> Exercise {
    let mut panel = popup::PopupController::<u8>::new(popup::Options {
        open: Some(false),
        ..popup::Options::default()
    });
    demo(
        "Request a toggle, then sync it or let the tick end without approval.",
        &["Toggle", "Sync", "End tick"],
        move |i| {
            let input = match i {
                0 => popup::Input::Toggle(Reason::TriggerPress),
                1 => popup::Input::Sync(panel.latest()),
                _ => popup::Input::EndTick,
            };
            panel.on(input, Ms(0));
            format!("Latest {} · Open {}", panel.latest(), panel.is_open())
        },
    )
}

fn cell_range() -> Exercise {
    let mut sheet = cell_range::Selection::new(5, 5);
    sheet.on(cell_range::Input::Focus(cell_range::Cell::new(1, 1)));
    demo(
        "Extend the range from B2. Escape collapses it.",
        &["Shift + →", "Shift + ↓", "Shift + ←", "Escape"],
        move |i| {
            let input = if i == 3 {
                cell_range::Input::Escape
            } else {
                cell_range::Input::Extend {
                    nav: [grid::Nav::Right, grid::Nav::Down, grid::Nav::Left][i],
                    edge: false,
                }
            };
            sheet.on(input);
            sheet
                .bounds()
                .map_or_else(|| "B2".into(), cell_range::Bounds::message)
        },
    )
}

fn viewport() -> Exercise {
    let mut view = viewport::Viewport::new([0., 0., 400., 240.]);
    view.set_limits(0.5, 4.);
    demo(
        "Zoom around the center of a 400 × 240 surface and watch the visible world shrink.",
        &["Zoom in", "Zoom out", "Fit drawing"],
        move |i| {
            let input = match i {
                2 => viewport::Input::Fit(
                    [0., 0., 800., 480.],
                    viewport::Fit {
                        padding: viewport::Padding::default(),
                        ..Default::default()
                    },
                ),
                _ => viewport::Input::ZoomBy {
                    factor: if i == 0 { 2. } else { 0.5 },
                    at: None,
                },
            };
            view.on(input);
            let [_, _, w, h] = view.visible();
            format!(
                "{:.0}% · {w:.0} × {h:.0} visible",
                view.transform().zoom * 100.
            )
        },
    )
}

fn connect() -> Exercise {
    let ports = [
        ("A", [0., 0., 8., 8.]),
        ("B", [40., 0., 8., 8.]),
        ("C", [0., 40., 8., 8.]),
    ];
    let mut wire = connect::Connect::default();
    demo(
        "Start at A. Choose a direction, then commit or cancel the link.",
        &["Start", "Right", "Down", "Enter", "Escape"],
        move |i| {
            use connect::{Effect, Input};
            let effect = if i == 0 {
                wire.start("A", connect::Start::Keyboard, &ports, |_, _| true)
            } else {
                wire.on(match i {
                    1 => Input::Arrow(Arrow::Right),
                    2 => Input::Arrow(Arrow::Down),
                    3 => Input::Enter,
                    _ => Input::Escape,
                })
            };
            match effect {
                Effect::Commit { from, to, .. } => format!("Linked {from} → {to}"),
                Effect::Target(to) => format!("Target {to}"),
                Effect::Start(from) => format!("From {from}"),
                Effect::Cancel { .. } => "Canceled".into(),
                _ if wire.active() => "Choose a target".into(),
                Effect::Pass | Effect::Handled | Effect::Rejected => "Start at A".into(),
            }
        },
    )
}

fn lasso() -> Exercise {
    let items = [
        ("A", [10., 10., 10., 10.]),
        ("B", [40., 10., 10., 10.]),
        ("C", [70., 10., 10., 10.]),
    ];
    let mut select = lasso::Lasso::default();
    demo(
        "Drag from the origin over three tiles spaced 30 px apart. Pull back before releasing.",
        &[
            "Draw to 25",
            "Draw to 55",
            "Draw to 85",
            "Release",
            "Cancel",
        ],
        move |i| {
            if i < 3 {
                select.begin(1, [0.; 2], [0.; 2], items, &[], false);
                select.on(lasso::Input::Move {
                    pointer: 1,
                    at: [[25., 55., 85.][i], 22.],
                });
                select
                    .draft()
                    .map_or_else(String::new, |d| format!("Draft · {}", d.keys.join(", ")))
            } else {
                match select.on(if i == 3 {
                    lasso::Input::Up(1)
                } else {
                    lasso::Input::Escape
                }) {
                    lasso::Effect::Select(keys) => {
                        format!("Selected · {}", keys.join(", "))
                    }
                    lasso::Effect::Cancelled => "Canceled".into(),
                    lasso::Effect::Pass
                    | lasso::Effect::Capture(_)
                    | lasso::Effect::Drawing
                    | lasso::Effect::Rejected
                    | lasso::Effect::Click => "Draw first".into(),
                }
            }
        },
    )
}

fn spans() -> Exercise {
    let mut events = spans::Spans::new(
        vec![spans::Span::new("lunch", "Fri", 720., 750.)],
        spans::Options {
            max: 1440.,
            step: 15.,
            ..Default::default()
        },
    );
    demo(
        "Lunch starts at noon and lasts 30 minutes. Move or extend it in 15-minute steps.",
        &["Earlier", "Later", "Extend", "Shorten"],
        move |i| {
            events.on(
                spans::Input::Arrow {
                    id: "lunch",
                    arrow: if i == 0 || i == 3 {
                        Arrow::Up
                    } else {
                        Arrow::Down
                    },
                    shift: i >= 2,
                },
                &[spans::Track {
                    id: "Fri",
                    bounds: [0., 0., 100., 720.],
                }],
            );
            let event = &events.spans()[0];
            let time = |m: f64| format!("{:02.0}:{:02.0}", (m / 60.).floor(), m % 60.);
            format!("{} – {}", time(event.start), time(event.end))
        },
    )
}
