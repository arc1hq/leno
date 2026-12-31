use super::{Exercise, demo};
use leno::behavior::{
    auto_close as timer, disclosure, focus, focus_recovery::FocusRecovery, group::Group, hover,
    layer, presence, roving::Arrow, spatial,
};
use leno::{Handle, Ms, Reason};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "auto_close" => auto_close(),
        "disclosure" => disclosure(),
        "group" => group(),
        "handle" => handle(),
        "focus" => focus(),
        "focus_recovery" => focus_recovery(),
        "hover" => hover(),
        "layer" => layer(),
        "presence" => presence(),
        "spatial" => spatial(),
        _ => return None,
    })
}

fn auto_close() -> Exercise {
    let mut model = timer::AutoClose::new();
    let mut now = 0;
    demo(
        "Start a 300 ms timer. Pause it, advance time and resume to keep the remaining delay.",
        &["Start", "Pause", "+100 ms", "Resume"],
        move |i| {
            use timer::{Hold, Input};
            let input = match i {
                0 => Input::Start { after: Ms(300) },
                2 => {
                    now += 100;
                    Input::Wake
                }
                _ => Input::Hold(Hold::Hover, i == 1),
            };
            let effects = model.on(input, Ms(now));
            let status = if !effects.is_empty() {
                "Close".into()
            } else if let Some(due) = model.wake_at() {
                format!("Due {} ms", due.0)
            } else if model.held() {
                "Paused".into()
            } else {
                "Idle".into()
            };
            format!("{now} ms · {status}")
        },
    )
}

fn disclosure() -> Exercise {
    let mut state = disclosure::Disclosure::default();
    demo(
        "Open twice. The second request leaves the panel open and reports no change.",
        &["Open", "Close", "Toggle"],
        move |i| {
            use disclosure::Input;
            let changed = state.on([Input::Open, Input::Close, Input::Toggle][i]);
            format!("Open {} · Changed {changed}", state.is_open())
        },
    )
}

fn group() -> Exercise {
    let mut hints = Group::new();
    let mut now = 0;
    demo(
        "Switch hints while warm. Close the current hint and wait for the group to cool.",
        &["Open Copy", "Open Paste", "Close", "+500 ms"],
        move |i| {
            let instant = hints.instant(Ms(now));
            if i < 2 {
                let name = ["Copy", "Paste"][i];
                hints.open(name, Ms(now));
                format!(
                    "{name} · {}",
                    if instant { "Instant" } else { "Normal delay" }
                )
            } else {
                if i == 3 {
                    now += 500;
                } else if let Some(current) = hints.open_member().copied() {
                    hints.close(&current, Ms(now));
                }
                format!("Next delay · {} ms", hints.delay(Ms(now), Ms(600)).0)
            }
        },
    )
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

fn hover() -> Exercise {
    let mut model = hover::Hover::new(hover::Delays {
        open: Ms(300),
        close: Ms(100),
    });
    let mut seen = hover::Seen {
        reason: Reason::TriggerHover,
        ..Default::default()
    };
    let mut now = 0;
    demo(
        "Enter and advance 300 ms to open. Leaving early cancels the pending hint.",
        &["Enter", "+100 ms", "Leave"],
        move |i| {
            use hover::{Input, Part};
            let input = match i {
                0 => Input::Enter(Part::Trigger),
                1 => {
                    now += 100;
                    Input::Wake
                }
                _ => Input::Leave(Part::Trigger),
            };
            for effect in model.on(input, Ms(now), seen) {
                seen.open = effect == hover::Effect::Open;
            }
            let state = if seen.open { "Open" } else { "Closed" };
            let next = model
                .wake_at()
                .map_or_else(String::new, |due| format!(" · Wake {} ms", due.0));
            format!("{now} ms · {state}{next}")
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
