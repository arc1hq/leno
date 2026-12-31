use crate::support::{center, click, focused, node, press, rect, space};
use leno_rune_ui::{ButtonKind, Controls, Density, Theme, Toolbar, theme};
use rune::{
    Cx, Direction, El, Env, Key, Runtime, col,
    rune_a11y::{Orientation, Role},
};

struct App {
    style: Theme,
    dir: Direction,
    vertical: bool,
    disabled: bool,
    /// Bold and italic.
    on: [bool; 2],
    undone: usize,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let mut bar = Toolbar::new(s.style, "bar", "Formatting")
        .group(
            "Style",
            [
                ui.toggle("bold", "Bold", s.on[0], |s: &mut App, on, _| s.on[0] = on),
                ui.toggle("italic", "Italic", s.on[1], |s: &mut App, on, _| {
                    s.on[1] = on;
                }),
            ],
        )
        .separator()
        .button(
            ui.button("undo", "Undo", ButtonKind::Ghost, |s: &mut App, _| {
                s.undone += 1;
            }),
        )
        .button(
            ui.disabled(true)
                .button("redo", "Redo", ButtonKind::Ghost, |_: &mut App, _| {}),
        )
        .toggle(ui.toggle("pin", "Pin", false, |_: &mut App, _, _| {}))
        .disabled(s.disabled);
    if s.vertical {
        bar = bar.vertical();
    }
    col()
        .dir(s.dir)
        .w_full()
        .child(ui.button("before", "Before", ButtonKind::Ghost, |_: &mut App, _| {}))
        .child(bar.build())
        .child(ui.button("after", "After", ButtonKind::Ghost, |_: &mut App, _| {}))
}

fn runtime(dir: Direction, vertical: bool, width: f32) -> Runtime<App> {
    let app = App {
        style: theme(false).with_motion_scale(0.0),
        dir,
        vertical,
        disabled: false,
        on: [true, false],
        undone: 0,
    };
    let mut rt = Runtime::new(app, view, (width, 300.0), Env::default());
    rt.frame(0.0);
    rt
}

fn walk(rt: &mut Runtime<App>, keys: &[(Key, &str)]) {
    for (key, stop) in keys {
        press(rt, key.clone());
        assert_eq!(focused(rt), *stop, "after {key:?}");
    }
}

#[test]
fn the_bar_is_one_tab_stop_and_arrows_reach_every_enabled_control() {
    let mut rt = runtime(Direction::Ltr, false, 500.0);
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    walk(
        &mut rt,
        &[
            (Key::Tab, "bold"),
            (Key::Right, "italic"),
            (Key::Right, "undo"),
            (Key::Right, "pin"),
            (Key::Home, "bold"),
            (Key::End, "pin"),
            (Key::Left, "undo"),
            (Key::Down, "undo"),
            (Key::Tab, "after"),
        ],
    );
    assert!(!rt.state.on[1], "moving does not press");
    rt.key(rune::KeyEvent {
        key: Key::Tab,
        mods: rune::Mods {
            shift: true,
            ..rune::Mods::default()
        },
    });
    rt.frame(0.0);
    assert_eq!(
        focused(&rt),
        "bold",
        "Shift+Tab enters at the start as well"
    );
    press(&mut rt, Key::End);
    press(&mut rt, Key::Left);
    press(&mut rt, space());
    assert_eq!(rt.state.undone, 1);
}

#[test]
fn arrows_follow_the_layout() {
    let mut rt = runtime(Direction::Rtl, false, 500.0);
    assert!(rect(&rt, "bold")[0] > rect(&rt, "undo")[0]);
    rt.update(|_, tx| tx.focus("bold", true));
    rt.frame(0.0);
    walk(&mut rt, &[(Key::Left, "italic"), (Key::Right, "bold")]);

    let mut rt = runtime(Direction::Ltr, true, 500.0);
    assert!(rect(&rt, "undo")[1] > rect(&rt, "italic")[1]);
    rt.update(|_, tx| tx.focus("bold", true));
    rt.frame(0.0);
    walk(
        &mut rt,
        &[
            (Key::Down, "italic"),
            (Key::Right, "italic"),
            (Key::Up, "bold"),
        ],
    );
}

#[test]
fn the_bar_reports_its_role_name_and_orientation() {
    let rt = runtime(Direction::Ltr, false, 500.0);
    let bar = node(&rt, "bar");
    assert_eq!(bar.role(), Role::Toolbar);
    assert_eq!(bar.label(), Some("Formatting"));
    assert_eq!(bar.orientation(), Some(Orientation::Horizontal));
    assert!(rt.find_by_role("group", "Style").is_ok());
    let rt = runtime(Direction::Ltr, true, 500.0);
    let bar = node(&rt, "bar");
    assert_eq!(bar.orientation(), Some(Orientation::Vertical));
}

#[test]
fn controls_nest_inside_the_well_and_wrap_when_narrow() {
    let rt = runtime(Direction::Ltr, false, 500.0);
    let inset = rt.state.style.metrics.toolbar.inset;
    let (bar, bold) = (rect(&rt, "bar"), rect(&rt, "bold"));
    assert!((bold[0] - bar[0] - inset).abs() < 0.01);
    assert!((bar[3] - bold[3] - inset * 2.0).abs() < 0.01);
    assert!(bar[2] < 499.0, "the bar hugs its controls");

    let rt = runtime(Direction::Ltr, false, 150.0);
    let bar = rect(&rt, "bar");
    for key in ["bold", "italic", "undo", "redo", "pin"] {
        let [x, y, w, h] = rect(&rt, key);
        assert!(x >= bar[0] && x + w <= bar[0] + bar[2], "{key}");
        assert!(y >= bar[1] && y + h <= bar[1] + bar[3], "{key}");
    }
}

#[test]
fn a_disabled_bar_ignores_the_pointer_and_leaves_the_tab_order() {
    let mut rt = runtime(Direction::Ltr, false, 500.0);
    click(&mut rt, "undo");
    assert_eq!(rt.state.undone, 1);
    rt.update(|s, _| {
        s.disabled = true;
        s.style = s.style.with_density(Density::Compact);
    });
    rt.frame(0.0);
    let (x, y) = center(&rt, "undo");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!((focused(&rt), rt.state.undone), ("after", 1));
}
