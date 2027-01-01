use super::{Exercise, demo};
use leno::behavior::{
    focus, focus_recovery::FocusRecovery, layer, popup_controller as popup, presence,
    roving::Arrow, spatial,
};
use leno::{Handle, Ms, Reason};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "handle" => handle(),
        "focus" => focus(),
        "focus_recovery" => focus_recovery(),
        "layer" => layer(),
        "popup_controller" => popup_controller(),
        "presence" => presence(),
        "spatial" => spatial(),
        _ => return None,
    })
}

fn handle() -> Exercise {
    let mut details = Handle::new();
    details.register("Files", "Project files");
    details.register("Notes", "Team notes");
    demo(
        "Switch the shared inspector and close it. The payload stays available during exit.",
        &["Files", "Notes", "Close"],
        move |i| {
            if i == 2 {
                details.close(Reason::ClosePress);
            } else {
                details.open(["Files", "Notes"][i], Reason::TriggerPress);
            }
            format!(
                "{} · {}",
                if details.is_open() { "Open" } else { "Closed" },
                details.payload().unwrap_or(&"No file")
            )
        },
    )
}

fn focus() -> Exercise {
    demo(
        "Compare where focus goes when a panel opens from a press or a hover.",
        &["Press", "Empty panel", "Hover"],
        |i| {
            let reason = if i == 2 {
                Reason::TriggerHover
            } else {
                Reason::TriggerPress
            };
            format!("Initial focus · {:?}", focus::initial(reason, i != 1))
        },
    )
}

fn focus_recovery() -> Exercise {
    demo(
        "Delete a focused chip. The previous chip is the fallback unless another control gained focus.",
        &["Remove", "Remove after blur"],
        |i| {
            let mut model = FocusRecovery::new();
            model.bind(20, "Settings", 10, &[]);
            model.focus_in(&[20]);
            model.unbind(&20, &[]);
            let target = model.flush(
                if i == 0 { &[] } else { &[40] },
                |id| [10, 40].contains(id),
                |lost| Some(lost.props),
            );
            if target.is_some() {
                "Focus previous chip".into()
            } else {
                "Keep external focus".into()
            }
        },
    )
}

fn layer() -> Exercise {
    let mut layers = layer::Layers::default();
    demo(
        "Open the dialog, then its menu. Escape dismisses one layer at a time.",
        &["Open dialog", "Open menu", "Escape"],
        move |i| {
            use layer::{Effect, Input, Layer};
            if i == 1 && !layers.is_open(&"Dialog") {
                return "Open the dialog first".into();
            }
            let input = match i {
                0 => Input::Open(Layer::kept("Dialog").modal(true)),
                1 => Input::Open(Layer::transient("Menu").inside("Dialog")),
                _ => Input::Escape { deaf: vec![] },
            };
            for e in layers.on(input) {
                if let Effect::Dismiss(k, _) = e {
                    layers.on(Input::Close(k));
                }
            }
            format!("Top layer · {}", layers.top().unwrap_or(&"None"))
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

fn presence() -> Exercise {
    let mut model = presence::Presence::new(presence::Timing {
        delay: Ms(100),
        at_least: Ms(200),
        exit: Ms(100),
        ..Default::default()
    });
    let mut now = 0;
    demo(
        "Show waits 100 ms. A visible spinner stays for at least 200 ms before exit.",
        &["Show", "Hide", "+100 ms"],
        move |i| {
            use presence::Input;
            model.on(
                match i {
                    0 => Input::Show,
                    1 => Input::Hide,
                    _ => {
                        now += 100;
                        Input::Wake
                    }
                },
                Ms(now),
            );
            let state = if model.coming() {
                "Waiting"
            } else if model.leaving() {
                "Exiting"
            } else if model.shown() {
                "Visible"
            } else {
                "Hidden"
            };
            format!("{now} ms · {state}")
        },
    )
}

fn spatial() -> Exercise {
    demo(
        "Find the closest tile from the center. There is no tile to the left.",
        &["Left", "Up", "Right", "Down"],
        |i| {
            let rects = [
                [18., 60., 40., 40.],
                [110., 0., 40., 40.],
                [0., -70., 40., 40.],
            ];
            let arrow = [Arrow::Left, Arrow::Up, Arrow::Right, Arrow::Down][i];
            spatial::nearest_in_direction([0., 0., 40., 40.], &rects, arrow)
                .map_or("No target", |j| ["Next shelf", "Same shelf", "Above"][j])
                .to_owned()
        },
    )
}
