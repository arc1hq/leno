use super::*;
use rune::{Env, Key, KeyEvent, Runtime};

fn runtime() -> Runtime<State> {
    let mut rt = Runtime::new(State::new(), view, SIZE, Env::default());
    rt.frame(0.0);
    rt
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

#[test]
fn choosing_a_pattern_restores_focus_and_leaves_other_controls_usable() {
    let mut rt = runtime();
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("pattern"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Text("c".into()));
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.background.pattern, 2);
    assert!(!rt.state.menu.is_open());
    assert_eq!(rt.presented_focus_key(), Some("pattern"));
    click(&mut rt, "color-2");
    assert_eq!(rt.state.background.color, 2);
    click(&mut rt, "inverted");
    assert!(rt.state.background.inverted);
    click(&mut rt, "reset");
    assert_eq!(rt.state.background.pattern, 0);
    assert_eq!(rt.state.background.color, 0);
    assert!(!rt.state.background.inverted);
}

#[test]
fn popover_stays_in_bounds_and_escape_restores_trigger_focus() {
    let mut rt = runtime();
    click(&mut rt, "help-trigger");
    assert!(rt.state.help.is_open());
    let [x, y, w, h] = rt.presented("help").unwrap().0;
    assert!(x >= 0.0 && y >= 0.0 && x + w <= SIZE.0 && y + h <= SIZE.1);
    key(&mut rt, Key::Escape);
    assert!(!rt.state.help.is_open());
    assert_eq!(rt.presented_focus_key(), Some("help-trigger"));
    click(&mut rt, "next");
    assert_eq!(rt.state.background.pattern, 1);
}

#[test]
fn slider_cancellation_rolls_back_the_preview_and_keyboard_commits() {
    let mut rt = runtime();
    let original = rt.state.image.rgba();
    let (x, y) = rt.find("density").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.background.density, 40);
    assert!(rt.state.image.rgba() != original);
    key(&mut rt, Key::Escape);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.background.density, 48);
    assert!(rt.state.image.rgba() == original);
    key(&mut rt, Key::End);
    assert_eq!(rt.state.background.density, 72);
}

fn paint_index(snapshot: &rune::FrameSnapshot, key: &str) -> usize {
    snapshot
        .commands
        .iter()
        .position(|command| {
            matches!(command,
                rune::PaintCommand::Fill {key: Some(id), ..} if id.as_ref() == key
            )
        })
        .unwrap_or_else(|| panic!("no fill for {key}"))
}

#[test]
fn open_menu_covers_later_controls_and_owns_their_hit_area() {
    let mut rt = runtime();
    click(&mut rt, "pattern");
    let snapshot = rt.frame_snapshot(0.5).snapshot;
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    let panel = paint_index(&snapshot, "pattern:panel:0");
    assert!(panel > paint_index(&snapshot, "color-dot-2"));
    let (x, y) = rt.find("color-2").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.background.pattern, 1);
    assert_eq!(rt.state.background.color, 0);
    assert!(!rt.state.menu.is_open());
}

#[test]
fn help_is_above_the_form_and_wraps_inside_its_panel() {
    let mut rt = runtime();
    click(&mut rt, "help-trigger");
    let snapshot = rt.frame_snapshot(0.5).snapshot;
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    assert!(paint_index(&snapshot, "help") > paint_index(&snapshot, "color-dot-0"));
    let [x, y, w, h] = rt.presented("help").unwrap().0;
    let [left, top, width, height] = rt.presented("help-copy").unwrap().0;
    assert!(height > 36.0);
    assert!(left >= x && left + width <= x + w && top >= y && top + height <= y + h);
    let (button_x, button_y) = rt.find("pattern").unwrap();
    assert!(button_x > x && button_x < x + w && button_y > y && button_y < y + h);
    click(&mut rt, "pattern");
    assert!(!rt.state.menu.is_open());
    assert!(rt.state.help.is_open());
    click(&mut rt, "help-close");
    assert!(!rt.state.help.is_open());
    assert!(!rt.state.menu.is_open());
}

#[test]
#[ignore = "requires Rune tooling and an offscreen GPU"]
fn capture_open_panels() {
    let spec = AppSpec::new("Studio", SIZE, State::new, view);
    let mut renderer = rune::App::new(spec)
        .headless_stepper(rune::tooling::HeadlessStepperConfig::default())
        .unwrap();
    renderer.step_frame().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    click(renderer.runtime_mut(), "color-2");
    for (button, file) in [
        ("pattern", "studio-menu.png"),
        ("help-trigger", "studio-popover.png"),
    ] {
        click(renderer.runtime_mut(), button);
        renderer.step_by(0.5).unwrap();
        let image = renderer.read_rgba_buffer().unwrap();
        rune::render::write_png(&dir.join(file), image.width, image.height, &image.bytes).unwrap();
        key(renderer.runtime_mut(), Key::Escape);
        renderer.step_by(0.5).unwrap();
    }
}
