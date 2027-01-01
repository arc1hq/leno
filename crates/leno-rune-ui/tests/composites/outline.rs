//! A tree whose rows move.

use crate::support::{center, click, focused, node, press, rect, space};
use leno_rune_ui::{
    Tree, theme,
    tree::{Event, Item, Model, MoveEvent, tree_from_paths},
};
use rune::{Cx, Direction, El, Env, Key, Runtime, TouchPhase, col, el};

const PATHS: [&str; 6] = [
    "assets/fonts/inter.ttf",
    "assets/logo.svg",
    "docs/guide.md",
    "src/main.rs",
    "src/theme.rs",
    "README.md",
];
const START: &str = "assets ( fonts ( inter.ttf ) logo.svg ) docs ( guide.md ) \
                     src ( main.rs theme.rs ) README.md";

struct App {
    model: Model,
    items: Vec<Item>,
    dir: Direction,
    disabled: bool,
    accept: bool,
    apply: bool,
    deepest: usize,
    height: f32,
    moves: Vec<String>,
    chosen: usize,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let style = theme(false).with_motion_scale(0.0);
    let tree = Tree::new(style, "files", "Files")
        .disabled(s.disabled)
        .deepest(s.deepest)
        .build_reorder(
            &s.items,
            &s.model,
            |s: &mut App, event: Event, tx| {
                if s.model.on("files", event, &s.items, tx) {
                    s.chosen += 1;
                }
            },
            |s: &mut App, event: MoveEvent, tx| {
                let accept = s.accept;
                let moved = s.model.on_move_with(event, |_| accept, &s.items, tx);
                let Some(moved) = moved else {
                    return;
                };
                let parent = moved.parent.as_deref().unwrap_or("top");
                let place = format!("{} in {parent} at {}", moved.key, moved.index);
                s.moves.push(place);
                if s.apply {
                    s.items = moved.items;
                }
            },
        );
    leno_rune::overlay::root(
        col()
            .dir(s.dir)
            .child(el().key("before").size(20.0, 20.0).focusable(true))
            .child(col().w(240.0).h(s.height).child(tree))
            .child(el().key("after").size(20.0, 20.0).focusable(true)),
    )
}

fn build(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        model: Model::new().opened(["assets"]),
        items: tree_from_paths(&PATHS),
        dir: Direction::Ltr,
        disabled: false,
        accept: true,
        apply: true,
        deepest: 9,
        height: 400.0,
        moves: Vec::new(),
        chosen: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (300.0, 500.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn set(rt: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    rt.update(|s, _| change(s));
    rt.frame(0.0);
    rt.frame(0.0);
}

fn row(key: &str) -> String {
    leno_rune::tree::row_key("files", key)
}

fn text(rt: &Runtime<App>) -> String {
    fn write(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            out.push(item.label.clone());
            if let Some(children) = &item.children {
                out.push("(".into());
                write(children, out);
                out.push(")".into());
            }
        }
    }
    let mut out = Vec::new();
    write(&rt.state.items, &mut out);
    out.join(" ")
}

/// The box of the line or the highlight.
fn mark(rt: &Runtime<App>) -> Option<[f32; 4]> {
    rt.presented("files-target").map(|found| found.0)
}

/// Where the line shows: under this row, at this level.
fn assert_after(rt: &Runtime<App>, key: &str, level: u8) {
    let [left, top, _, height] = rect(rt, &row(key));
    let [_, y, _, h] = mark(rt).unwrap_or([f32::NAN; 4]);
    assert!((y + h - top - height).abs() < 1.0, "{y} under {top}");
    let elements = rt.elements();
    let bar = elements
        .iter()
        .filter(|e| (e.rect[1] - y).abs() < 0.5 && (e.rect[3] - h).abs() < 0.5)
        .filter(|e| e.effective_fill.is_some())
        .map(|e| e.rect[0])
        .fold(f32::INFINITY, f32::min);
    let m = theme(false).metrics.tree;
    let start = left + m.padding + m.indent * (f32::from(level) - 1.0);
    assert!((bar - start).abs() < 1.0, "{bar} is not level {level}");
}

fn enter(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(rt, Key::Tab);
    assert_eq!(focused(rt), "files-rows");
}

fn lit(rt: &Runtime<App>) -> &str {
    rt.state.model.highlight().map_or("", String::as_str)
}

fn grab(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
}

fn drag(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
}

fn release(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn under(rt: &Runtime<App>, key: &str) -> f32 {
    let [_, y, _, h] = rect(rt, &row(key));
    y + h
}

#[test]
fn a_row_drops_between_rows_at_the_level_of_the_pointer() {
    let mut rt = build(|_| {});
    let (x, y) = center(&rt, &row("README.md"));
    grab(&mut rt, (x, y));
    // The edge between logo.svg and docs takes either level.
    let edge = under(&rt, "assets/logo.svg");
    drag(&mut rt, (x, edge));
    assert_after(&rt, "assets/logo.svg", 1);
    assert!(rt.presented("files-dragged").is_some(), "its name follows");
    drag(&mut rt, (x + 20.0, edge));
    assert_after(&rt, "assets/logo.svg", 2);
    drag(&mut rt, (x + 200.0, edge));
    assert_after(&rt, "assets/logo.svg", 2);
    assert_eq!(text(&rt), START);
    release(&mut rt, (x + 20.0, edge));
    assert_eq!(rt.state.moves, ["README.md in assets at 2"]);
    assert_eq!(
        text(&rt),
        "assets ( fonts ( inter.ttf ) logo.svg README.md ) docs ( guide.md ) \
         src ( main.rs theme.rs )"
    );
    assert!(mark(&rt).is_none() && rt.presented("files-dragged").is_none());
    assert_eq!(rt.state.chosen, 0, "no press");
    assert_eq!(lit(&rt), "README.md");
    assert_eq!(focused(&rt), "files-rows");
}

#[test]
fn a_row_drops_into_a_closed_branch_which_opens() {
    let mut rt = build(|_| {});
    let (from, to) = (center(&rt, &row("README.md")), center(&rt, &row("src")));
    grab(&mut rt, from);
    assert!(rt.state.model.is_hovered("README.md"));
    drag(&mut rt, to);
    assert_eq!(mark(&rt), Some(rect(&rt, &row("src"))));
    assert!(!rt.state.model.is_hovered("src"), "only the target shows");
    release(&mut rt, to);
    assert_eq!(rt.state.moves, ["README.md in src at 2"]);
    assert!(rt.presented(&row("src/main.rs")).is_some(), "it opened");

    // A branch also opens under a pointer that rests on it.
    let (from, to) = (center(&rt, &row("docs")), center(&rt, &row("assets/fonts")));
    grab(&mut rt, from);
    drag(&mut rt, to);
    assert!(rt.presented(&row("assets/fonts/inter.ttf")).is_none());
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.presented(&row("assets/fonts/inter.ttf")).is_some());
    press(&mut rt, Key::Escape);
    assert!(mark(&rt).is_none());
    release(&mut rt, to);
    assert_eq!(rt.state.moves.len(), 1);
}

#[test]
fn a_branch_never_drops_into_itself() {
    let mut rt = build(|_| {});
    let (from, to) = (
        center(&rt, &row("assets")),
        center(&rt, &row("assets/fonts")),
    );
    grab(&mut rt, from);
    drag(&mut rt, to);
    assert!(rt.presented("files-dragged").is_some());
    assert!(mark(&rt).is_none());
    release(&mut rt, to);
    assert_eq!(text(&rt), START);
    assert_eq!(rt.state.moves, [] as [String; 0]);
}

#[test]
fn keys_move_a_row_and_change_its_level() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    for key in [Key::End, space(), Key::Up, Key::Up] {
        press(&mut rt, key);
    }
    assert_after(&rt, "assets/logo.svg", 1);
    press(&mut rt, Key::Right);
    assert_after(&rt, "assets/logo.svg", 2);
    press(&mut rt, space());
    assert_eq!(rt.state.moves, ["README.md in assets at 2"]);
    assert_eq!(rt.state.chosen, 0);
    assert_eq!(lit(&rt), "README.md");
    assert_eq!(focused(&rt), "files-rows");
    // The tree goes on as before.
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Enter);
    assert!(rt.state.model.is_selected("assets/logo.svg"));
    for key in [space(), Key::Up, Key::Escape] {
        press(&mut rt, key);
    }
    assert!(mark(&rt).is_none());
    assert_eq!(rt.state.moves.len(), 1);
    press(&mut rt, space());
    press(&mut rt, Key::Home);
    assert!(mark(&rt).is_some());
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
    assert!(mark(&rt).is_none());
    assert_eq!(rt.state.moves.len(), 1);
}

#[test]
fn a_move_is_announced_with_its_branch() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    press(&mut rt, Key::End);
    let words = [space(), Key::Up, Key::Up, Key::Right, Key::Enter].map(|key| {
        press(&mut rt, key);
        let said = rt.take_announcements();
        said.into_iter().map(|(words, _)| words).collect::<String>()
    });
    assert_eq!(
        words,
        [
            "Picked up README.md, level 1, position 4 of 4.",
            "README.md, level 1, position 3 of 4.",
            "README.md, level 1, position 2 of 4.",
            "README.md, level 2 in assets, position 3 of 3.",
            "Dropped README.md at level 2 in assets, position 3 of 3.",
        ]
    );
    let tree = node(&rt, "files-rows");
    assert!(
        tree.description()
            .is_some_and(|text| text.contains("Space"))
    );
}

#[test]
fn a_tree_refuses_moves() {
    let mut rt = build(|s| s.accept = false);
    enter(&mut rt);
    for key in [Key::End, space(), Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.moves, [] as [String; 0]);
    set(&mut rt, |s| (s.accept, s.apply) = (true, false));
    for key in [Key::End, space(), Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.moves.len(), 1);
    assert_eq!(text(&rt), START);
    assert!(mark(&rt).is_none());
    // Nothing lands below the deepest level.
    set(&mut rt, |s| s.deepest = 1);
    for key in [Key::End, space(), Key::Up, Key::Up, Key::Right] {
        press(&mut rt, key);
    }
    assert_after(&rt, "assets/logo.svg", 1);
    set(&mut rt, |s| s.disabled = true);
    let (from, to) = (center(&rt, &row("README.md")), center(&rt, &row("docs")));
    grab(&mut rt, from);
    drag(&mut rt, to);
    assert!(rt.presented("files-dragged").is_none());
    release(&mut rt, to);
    set(&mut rt, |s| s.disabled = false);
    enter(&mut rt);
    assert!(mark(&rt).is_none(), "the earlier move is over");
    assert_eq!(rt.state.moves.len(), 1);
}

#[test]
fn a_moving_row_can_go_away() {
    let mut rt = build(|_| {});
    let (from, to) = (center(&rt, &row("README.md")), center(&rt, &row("docs")));
    grab(&mut rt, from);
    drag(&mut rt, to);
    set(&mut rt, |s| drop(s.items.pop()));
    assert!(rt.presented("files-dragged").is_none());
    release(&mut rt, to);
    assert_eq!(rt.state.moves, [] as [String; 0]);
    enter(&mut rt);
    for key in [Key::End, space(), Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.moves, ["src in top at 1"]);
}

#[test]
fn a_drag_reads_levels_from_the_right() {
    let mut rt = build(|s| s.dir = Direction::Rtl);
    let (x, y) = center(&rt, &row("README.md"));
    grab(&mut rt, (x, y));
    let edge = under(&rt, "assets/logo.svg");
    drag(&mut rt, (x - 20.0, edge));
    release(&mut rt, (x - 20.0, edge));
    assert_eq!(rt.state.moves, ["README.md in assets at 2"]);
    enter(&mut rt);
    for key in [space(), Key::Right, Key::Enter] {
        press(&mut rt, key);
    }
    assert_eq!(rt.state.moves[1], "README.md in top at 1");
}

#[test]
fn a_finger_scrolls_and_drags_once_it_has_rested() {
    let mut rt = build(|s| s.height = 120.0);
    let [x, y, ..] = rect(&rt, "files-rows");
    let (x, y) = (x + 100.0, y + 100.0);
    let touch = |rt: &mut Runtime<App>, phase, y, at| {
        rt.touch(1, phase, x, y, at);
        rt.frame(0.0);
    };
    touch(&mut rt, TouchPhase::Started, y, 0.0);
    touch(&mut rt, TouchPhase::Moved, y - 20.0, 0.05);
    touch(&mut rt, TouchPhase::Moved, y - 40.0, 0.1);
    assert!(rt.presented("files-dragged").is_none());
    assert!(rt.state.model.area().offset()[1] > 10.0, "it scrolled");
    touch(&mut rt, TouchPhase::Ended, y - 40.0, 0.15);
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    touch(&mut rt, TouchPhase::Started, y, 4.0);
    for _ in 0..50 {
        rt.frame(1.0 / 60.0);
    }
    touch(&mut rt, TouchPhase::Moved, y - 30.0, 5.0);
    assert!(rt.presented("files-dragged").is_some());
    touch(&mut rt, TouchPhase::Cancelled, y - 30.0, 5.1);
    assert_eq!(rt.state.moves, [] as [String; 0]);
}

#[test]
fn a_drag_near_an_edge_scrolls() {
    let mut rt = build(|s| s.height = 120.0);
    let (x, y) = center(&rt, &row("assets"));
    let [_, top, _, height] = rect(&rt, "files-rows");
    grab(&mut rt, (x, y));
    drag(&mut rt, (x, top + height - 3.0));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.model.area().offset()[1] > 30.0);
    release(&mut rt, (x, top + height - 3.0));
    assert_eq!(rt.state.moves, ["assets in top at 3"]);
}

#[test]
fn a_press_still_selects() {
    let mut rt = build(|_| {});
    click(&mut rt, &row("src"));
    assert!(rt.state.model.is_selected("src") && rt.state.model.is_open("src"));
    assert_eq!(rt.state.chosen, 1);
}
