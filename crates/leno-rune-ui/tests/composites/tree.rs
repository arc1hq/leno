use crate::support::{center, click, fill, focused, held, node, point, press, rect, space};
use leno_rune_ui::{
    Theme, Tree, theme,
    tree::{Event, Item, Model, files, tree_from_paths},
};
use rune::{Cx, Direction, El, Env, Key, Runtime, col, el, rune_a11y::Role};

const PATHS: [&str; 7] = [
    "assets/logo.svg",
    "assets/icons/check.svg",
    "assets/icons/close.svg",
    "src/main.rs",
    "src/theme.rs",
    "archive/",
    "README.md",
];

struct App {
    style: Theme,
    dir: Direction,
    disabled: bool,
    height: f32,
    items: Vec<Item>,
    model: Model,
    changes: usize,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let tree = Tree::new(s.style, "files", "Files")
        .icon(&files)
        .disabled(s.disabled)
        .build(&s.items, &s.model, |s: &mut App, event: Event, tx| {
            if s.model.on("files", event, &s.items, tx) {
                s.changes += 1;
            }
        });
    col()
        .dir(s.dir)
        .child(el().key("before").size(20.0, 20.0).focusable(true))
        .child(col().w(240.0).h(s.height).child(tree))
        .child(el().key("after").size(20.0, 20.0).focusable(true))
}

fn build(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        dir: Direction::Ltr,
        disabled: false,
        height: 400.0,
        items: tree_from_paths(&PATHS),
        model: Model::new().opened(["assets"]).selected("src/main.rs"),
        changes: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (300.0, 500.0), Env::default());
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn row(key: &str) -> String {
    leno_rune::tree::row_key("files", key)
}

fn shown(rt: &Runtime<App>) -> Vec<String> {
    let rows = rt.state.model.rows(&rt.state.items);
    rows.iter().map(|row| row.item.label.clone()).collect()
}

fn lit(rt: &Runtime<App>) -> &str {
    rt.state.model.highlight().map_or("", String::as_str)
}

fn enter(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(rt, Key::Tab);
    assert_eq!(focused(rt), "files-rows");
}

#[test]
fn a_press_selects_and_opens_while_the_chevron_only_opens() {
    let mut rt = build(|_| {});
    assert_eq!(
        shown(&rt),
        ["assets", "icons", "logo.svg", "src", "archive", "README.md"]
    );
    click(&mut rt, &row("src"));
    assert!(rt.state.model.is_open("src") && rt.state.model.is_selected("src"));
    assert!(rt.presented(&row("src/main.rs")).is_some());
    click(&mut rt, &row("README.md"));
    assert_eq!(rt.state.model.selection(), Some("README.md"));
    let [x, y, _, h] = rect(&rt, &row("assets"));
    crate::support::click_at(&mut rt, (x + 14.0, y + h / 2.0));
    assert!(!rt.state.model.is_open("assets"));
    assert_eq!(rt.state.model.selection(), Some("README.md"));
    assert!(rt.presented(&row("assets/icons")).is_none(), "unmounted");
    assert_eq!(rt.state.changes, 2);
}

#[test]
fn keys_move_open_and_select() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    assert_eq!(
        lit(&rt),
        "assets",
        "the selected row is inside a closed branch"
    );
    let steps: [(Key, &str); 12] = [
        (Key::Down, "assets/icons"),
        (Key::Right, "assets/icons"),
        (Key::Right, "assets/icons/check.svg"),
        (Key::Left, "assets/icons"),
        (Key::Left, "assets/icons"),
        (Key::Left, "assets"),
        (Key::End, "README.md"),
        (Key::Down, "README.md"),
        (Key::Home, "assets"),
        (Key::Text("s".into()), "src"),
        (Key::Right, "src"),
        (Key::Down, "src/main.rs"),
    ];
    for (key, at) in steps {
        press(&mut rt, key.clone());
        assert_eq!(lit(&rt), at, "after {key:?}");
    }
    assert!(!rt.state.model.is_open("assets/icons"));
    assert_eq!(rt.state.changes, 0, "moving selects nothing");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.model.selection(), Some("src/theme.rs"));
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Enter);
    assert!(!rt.state.model.is_open("src"));
    held(&mut rt, rune::PhysicalKeyCode::Enter, Key::Enter);
    assert!(!rt.state.model.is_open("src"), "a held Return acts once");
    rt.frame(2.0);
    press(&mut rt, space());
    assert!(rt.state.model.is_open("src"));
    press(&mut rt, Key::Text("*".into()));
    assert!(rt.state.model.is_open("archive"));
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
}

#[test]
fn horizontal_arrows_and_the_layout_follow_the_direction() {
    let mut rt = build(|s| s.dir = Direction::Rtl);
    enter(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Left);
    assert!(rt.state.model.is_open("assets/icons"));
    press(&mut rt, Key::Right);
    assert!(!rt.state.model.is_open("assets/icons"));
    let [x, y, w, h] = rect(&rt, &row("src"));
    crate::support::click_at(&mut rt, (x + w - 14.0, y + h / 2.0));
    assert!(rt.state.model.is_open("src"), "the chevron is on the right");
}

#[test]
fn closing_a_branch_moves_the_highlight_out_of_it() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    assert_eq!(lit(&rt), "assets/logo.svg");
    let [x, y, _, h] = rect(&rt, &row("assets"));
    crate::support::click_at(&mut rt, (x + 14.0, y + h / 2.0));
    assert_eq!(lit(&rt), "assets");
    press(&mut rt, Key::Down);
    assert_eq!(lit(&rt), "src");
}

#[test]
fn rows_report_their_place_and_state() {
    let mut rt = build(|_| {});
    let tree = node(&rt, "files-rows");
    assert_eq!((tree.role(), tree.label()), (Role::Tree, Some("Files")));
    let icons = node(&rt, &row("assets/icons"));
    assert_eq!(icons.role(), Role::TreeItem);
    assert_eq!(icons.level(), Some(1), "counted from zero");
    assert_eq!(icons.is_expanded(), Some(false));
    assert_eq!(
        (icons.position_in_set(), icons.size_of_set()),
        (Some(0), Some(2))
    );
    let readme = node(&rt, &row("README.md"));
    assert_eq!(readme.is_expanded(), None);
    assert_eq!(
        (readme.position_in_set(), readme.size_of_set()),
        (Some(3), Some(4))
    );
    assert_eq!(readme.is_selected(), Some(false));
    click(&mut rt, &row("README.md"));
    assert_eq!(node(&rt, &row("README.md")).is_selected(), Some(true));
    assert!(node(&rt, "files-rows").active_descendant().is_some());
}

#[test]
fn only_a_moving_pointer_lights_a_row() {
    let mut rt = build(|s| {
        s.height = 84.0;
        s.model = Model::new();
    });
    let at = center(&rt, &row("assets"));
    point(&mut rt, at);
    let hover = rt.state.style.item_highlight;
    assert_eq!(fill(&rt, &row("assets")), Some(hover));
    enter(&mut rt);
    press(&mut rt, Key::End);
    rt.settle_all();
    rt.frame(0.0);
    assert!(
        rt.state.model.area().offset()[1] > 0.0,
        "the row scrolls into view"
    );
    let ([_, y, _, h], [_, top, _, tall]) = (rect(&rt, &row("README.md")), rect(&rt, "files-rows"));
    assert!(y >= top - 0.01 && y + h <= top + tall + 0.01);
    let hovered = ["assets", "src", "archive", "README.md"]
        .into_iter()
        .filter(|key| rt.state.model.is_hovered(key));
    assert_eq!(hovered.count(), 0);
    point(&mut rt, (at.0 + 2.0, at.1));
    point(&mut rt, (290.0, 490.0));
    assert!(!rt.state.model.is_hovered("assets") && !rt.state.model.is_hovered("src"));
}

#[test]
fn disabled_rows_and_trees_do_nothing() {
    let mut rt = build(|s| {
        for item in &mut s.items {
            item.disabled = item.value == "src";
        }
    });
    click(&mut rt, &row("src"));
    let [x, y, _, h] = rect(&rt, &row("src"));
    crate::support::click_at(&mut rt, (x + 14.0, y + h / 2.0));
    assert!(!rt.state.model.is_open("src"));
    assert!(node(&rt, &row("src")).is_disabled());
    enter(&mut rt);
    for at in ["assets/icons", "assets/logo.svg", "archive"] {
        press(&mut rt, Key::Down);
        assert_eq!(lit(&rt), at);
    }

    let mut rt = build(|s| s.disabled = true);
    click(&mut rt, &row("src"));
    assert_eq!(rt.state.changes, 0);
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
}

#[test]
fn rows_land_at_once_while_the_chevron_turns() {
    let mut rt = build(|s| s.style = theme(false));
    let before = rect(&rt, &row("src"))[1];
    click(&mut rt, &row("assets"));
    let after = rect(&rt, &row("src"))[1];
    assert!((before - after - 56.0).abs() < 0.01, "{before} {after}");
    rt.frame(0.02);
    assert!(rt.animating());
    let mut rt = build(|_| {});
    click(&mut rt, &row("assets"));
    rt.frame(0.02);
    assert!(!rt.animating(), "motion off leaves nothing running");
}

#[test]
fn removing_the_highlighted_row_keeps_the_tree_usable() {
    let mut rt = build(|_| {});
    enter(&mut rt);
    press(&mut rt, Key::End);
    rt.update(|s, _| {
        s.items.retain(|item| item.value != "README.md");
    });
    rt.frame(0.0);
    assert!(node(&rt, "files-rows").active_descendant().is_none());
    press(&mut rt, Key::Down);
    assert_ne!(lit(&rt), "");
}
