use crate::support::{center, chord, close, fill, focused, held, node, press, rect};
use leno_rune_ui::{
    ButtonKind, Controls, Resizable, Theme,
    resizable::{Event, Model, Pane},
    theme,
};
use rune::{
    Cursor, Cx, Direction, El, Env, Key, Mods, Runtime, col,
    rune_a11y::{Orientation, Role},
};

struct App {
    style: Theme,
    dir: Direction,
    vertical: bool,
    disabled: bool,
    third: bool,
    files: Pane,
    model: Model,
    saved: Vec<Vec<f32>>,
}

fn files() -> Pane {
    Pane::new(0.25).min(90.0)
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let open = ui.button("open", "Open", ButtonKind::Ghost, |_: &mut App, _| {});
    let mut panes = Resizable::new(s.style, "split", "Workspace")
        .grip(true)
        .disabled(s.disabled)
        .pane("Files", s.files, open)
        .pane("Editor", Pane::new(0.75).min(60.0), col());
    if s.third {
        panes = panes.pane("Notes", Pane::new(0.25).min(40.0), col());
    }
    if s.vertical {
        panes = panes.vertical();
    }
    let split = panes.build(&s.model, |s: &mut App, event: Event, tx| {
        if s.model.on(event, tx) {
            s.saved.push(s.model.shares().to_vec());
        }
    });
    col()
        .dir(s.dir)
        .w_full()
        .h_full()
        .child(split.grow(1.0).w_full())
}

fn build(size: (f32, f32), setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false),
        dir: Direction::Ltr,
        vertical: false,
        disabled: false,
        third: false,
        files: files().collapsible(),
        model: Model::default(),
        saved: Vec::new(),
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

const DIVIDER: &str = "split-divider-0";
const WIDE: (f32, f32) = (401.0, 200.0);

fn width(rt: &Runtime<App>, pane: usize) -> f32 {
    rect(rt, &format!("split-pane-{pane}"))[2]
}

fn drag(rt: &mut Runtime<App>, from: (f32, f32), by: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(from.0 + by.0, from.1 + by.1);
    rt.frame(0.0);
}

#[test]
fn dragging_follows_the_pointer_and_saves_once_on_release() {
    let mut rt = build(WIDE, |_| {});
    assert!(close(width(&rt, 0), 100.0) && close(width(&rt, 1), 300.0));
    let (x, y) = center(&rt, DIVIDER);
    drag(&mut rt, (x, y), (60.0, 5.0));
    assert!(close(width(&rt, 0), 160.0), "{}", width(&rt, 0));
    rt.pointer_move(x + 900.0, y);
    rt.frame(0.0);
    assert!(
        close(width(&rt, 1), 60.0),
        "the next pane keeps its minimum"
    );
    rt.pointer_move(x + 40.0, y);
    rt.frame(0.0);
    assert!(close(width(&rt, 0), 140.0), "coming back retraces the way");
    assert_eq!(rt.state.saved, Vec::<Vec<f32>>::new());
    rt.pointer_up(x + 40.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.saved.len(), 1);
    rt.pointer_down(x + 40.0, y);
    rt.pointer_up(x + 40.0, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.saved.len(),
        1,
        "a press without movement saves nothing"
    );
    assert_eq!(focused(&rt), DIVIDER);
}

#[test]
fn escape_returns_the_panes_to_where_the_drag_began() {
    let mut rt = build(WIDE, |_| {});
    let at = center(&rt, DIVIDER);
    drag(&mut rt, at, (60.0, 0.0));
    press(&mut rt, Key::Escape);
    assert!(close(width(&rt, 0), 100.0));
    rt.pointer_move(at.0 + 80.0, at.1);
    rt.pointer_up(at.0 + 80.0, at.1);
    rt.frame(0.0);
    assert!(close(width(&rt, 0), 100.0));
    assert!(rt.state.saved.is_empty() && rt.state.model.dragging().is_none());
}

#[test]
fn the_whole_hit_area_drags_and_shows_the_resize_cursor() {
    let mut rt = build(WIDE, |_| {});
    let ([x, y, w, h], line) = (rect(&rt, DIVIDER), rect(&rt, "split-divider-0-line"));
    let sizes = rt.state.style.metrics.divider;
    assert!((w - sizes.hit).abs() < 0.01 && (line[2] - sizes.line).abs() < 0.01);
    for (side, at) in [("before", x + 0.5), ("after", x + w - 0.5)] {
        let mut rt = build(WIDE, |_| {});
        rt.pointer_move(at, y + h / 4.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::ResizeColumn, "{side}");
        let near = (at, y + h / 4.0);
        drag(&mut rt, near, (30.0, 0.0));
        assert!(close(width(&rt, 0), 130.0), "{side}");
    }
    let near = (x + w / 2.0, y + 3.0);
    drag(&mut rt, near, (30.0, 0.0));
    assert_eq!(
        fill(&rt, "split-divider-0-line"),
        Some(rt.state.style.focus)
    );
}

#[test]
fn double_click_and_return_collapse_a_pane_and_bring_it_back() {
    let mut rt = build(WIDE, |_| {});
    let (x, y) = center(&rt, DIVIDER);
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    rt.frame(0.0);
    assert!(rt.state.model.collapsed(0) && width(&rt, 0) < 0.01);
    assert_eq!(rt.state.saved.len(), 1);
    assert!(rt.find_by_role("button", "Open").is_err());
    press(&mut rt, Key::Enter);
    assert!(close(width(&rt, 0), 100.0));
    press(&mut rt, Key::Enter);
    held(&mut rt, rune::PhysicalKeyCode::Enter, Key::Enter);
    assert!(rt.state.model.collapsed(0), "a held Return acts once");
    let (x, y) = center(&rt, DIVIDER);
    drag(&mut rt, (x, y), (70.0, 0.0));
    assert!(
        close(width(&rt, 0), 90.0),
        "dragging opens it at its minimum"
    );
}

#[test]
fn arrow_keys_resize_and_follow_the_layout() {
    let mut rt = build(WIDE, |_| {});
    rt.update(|_, tx| tx.focus(DIVIDER, true));
    rt.frame(0.0);
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    press(&mut rt, Key::Right);
    assert!(close(width(&rt, 0), 110.0));
    chord(&mut rt, Key::Right, shift);
    assert!(close(width(&rt, 0), 160.0));
    press(&mut rt, Key::Down);
    assert!(close(width(&rt, 0), 160.0));
    press(&mut rt, Key::Home);
    assert!(close(width(&rt, 0), 90.0));
    press(&mut rt, Key::End);
    assert!(close(width(&rt, 0), 340.0));
    assert_eq!(rt.state.saved.len(), 4);

    let mut rt = build(WIDE, |s| s.dir = Direction::Rtl);
    assert!(rect(&rt, "split-pane-0")[0] > rect(&rt, "split-pane-1")[0]);
    rt.update(|_, tx| tx.focus(DIVIDER, true));
    rt.frame(0.0);
    press(&mut rt, Key::Left);
    assert!(close(width(&rt, 0), 110.0));
    let at = center(&rt, DIVIDER);
    drag(&mut rt, at, (-20.0, 0.0));
    assert!(close(width(&rt, 0), 130.0));
}

#[test]
fn stacked_panes_resize_by_height() {
    let mut rt = build((300.0, 401.0), |s| s.vertical = true);
    let height = |rt: &Runtime<App>| rect(rt, "split-pane-0")[3];
    assert!(close(height(&rt), 100.0));
    assert_eq!(
        node(&rt, DIVIDER).orientation(),
        Some(Orientation::Horizontal)
    );
    let at = center(&rt, DIVIDER);
    drag(&mut rt, at, (0.0, 25.0));
    assert_eq!(rt.cursor(), Cursor::ResizeRow);
    assert!(close(height(&rt), 125.0));
    rt.pointer_up(at.0, at.1 + 25.0);
    rt.frame(0.0);
    press(&mut rt, Key::Up);
    assert!(close(height(&rt), 115.0));
}

#[test]
fn the_divider_reports_its_pane_value_and_limits() {
    let rt = build(WIDE, |_| {});
    let divider = node(&rt, DIVIDER);
    assert_eq!(divider.role(), Role::Splitter);
    assert_eq!(divider.label(), Some("Files"));
    assert_eq!(divider.orientation(), Some(Orientation::Vertical));
    assert_eq!(divider.numeric_value(), Some(100.0));
    assert_eq!(divider.min_numeric_value(), Some(0.0));
    assert_eq!(divider.max_numeric_value(), Some(340.0));
    assert_eq!(divider.controls().len(), 1);
}

#[test]
fn panes_scale_with_the_window_and_share_a_small_one() {
    let mut rt = build(WIDE, |_| {});
    rt.set_viewport((801.0, 200.0), 1.0);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(close(width(&rt, 0), 200.0), "{}", width(&rt, 0));
    assert_eq!(node(&rt, DIVIDER).numeric_value(), Some(200.0));
    rt.set_viewport((76.0, 200.0), 1.0);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(close(width(&rt, 0), 45.0) && close(width(&rt, 1), 30.0));
    assert!(!rt.animating());
}

#[test]
fn a_saved_layout_survives_and_added_panes_start_over() {
    let mut rt = build(WIDE, |s| s.model = Model::restored(vec![0.5, 0.5]));
    assert!(close(width(&rt, 0), 200.0));
    rt.update(|s, _| s.third = true);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(rect(&rt, "split-pane-2")[2] > 40.0);
    let at = center(&rt, "split-divider-1");
    drag(&mut rt, at, (-20.0, 0.0));
    assert_eq!(rt.state.model.dragging(), Some(1));
    assert_eq!(rt.state.model.shares().len(), 3);
}

#[test]
fn a_disabled_divider_stays_put() {
    let mut rt = build(WIDE, |s| s.disabled = true);
    let at = center(&rt, DIVIDER);
    drag(&mut rt, at, (60.0, 0.0));
    assert!(close(width(&rt, 0), 100.0));
    assert!(node(&rt, DIVIDER).is_disabled());
    rt.pointer_up(at.0, at.1);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "open");
    press(&mut rt, Key::Tab);
    assert_ne!(focused(&rt), DIVIDER);
}

#[test]
fn new_limits_keep_the_drag_and_the_size_to_return_to() {
    let mut rt = build(WIDE, |_| {});
    let (x, y) = center(&rt, DIVIDER);
    drag(&mut rt, (x, y), (60.0, 0.0));
    rt.update(|s, _| s.files = files().min(80.0).collapsible());
    rt.frame(0.0);
    rt.pointer_move(x + 40.0, y);
    rt.frame(0.0);
    assert!(close(width(&rt, 0), 140.0), "{}", width(&rt, 0));
    rt.pointer_up(x + 40.0, y);
    rt.frame(0.0);
    assert_eq!(rt.state.saved.len(), 1);
    rt.update(|s, tx| {
        s.model.toggle(0, tx);
        s.files = files().min(70.0).collapsible();
    });
    rt.frame(0.0);
    rt.update(|s, tx| {
        s.model.toggle(0, tx);
    });
    rt.frame(0.0);
    rt.frame(1.0);
    assert!(close(width(&rt, 0), 140.0), "{}", width(&rt, 0));
}

#[test]
fn whether_a_pane_collapses_can_change_between_events() {
    let mut rt = build(WIDE, |s| s.files = files());
    rt.update(|s, _| s.files = files().collapsible());
    rt.frame(0.0);
    rt.update(|s, tx| assert!(s.model.toggle(0, tx)));
    rt.frame(0.0);
    assert!(rt.state.model.collapsed(0) && width(&rt, 0) < 0.01);
    rt.update(|s, _| s.files = files());
    rt.frame(0.0);
    rt.frame(1.0);
    assert!(close(width(&rt, 0), 90.0), "{}", width(&rt, 0));
    assert!(!rt.state.model.collapsed(0));
    rt.update(|_, tx| tx.focus("open", true));
    rt.frame(0.0);
    assert_eq!(focused(&rt), "open", "its content is back");
}

#[test]
fn a_new_model_on_the_same_area_knows_its_size() {
    let mut rt = build(WIDE, |_| {});
    let (before, x) = (width(&rt, 0), center(&rt, "split-divider-0"));
    rt.update(|s, _| s.model = Model::default());
    rt.frame(0.0);
    rt.pointer_move(x.0, x.1);
    rt.pointer_down(x.0, x.1);
    rt.pointer_move(x.0 + 40.0, x.1);
    rt.pointer_up(x.0 + 40.0, x.1);
    rt.frame(0.0);
    rt.frame(1.0);
    assert!(
        close(width(&rt, 0), before + 40.0),
        "{} {before}",
        width(&rt, 0)
    );
}
