use crate::support::{center, click, close, fill, focused, held, node, point, press, rect};
use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, Controls, Menubar, Theme,
    menubar::{Model, Row},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, PhysicalKeyCode, Runtime, col, rune_a11y::Role};

struct App {
    style: Theme,
    bar: Model,
    dir: Direction,
    disabled: bool,
    menus: usize,
    edit: bool,
    wrap: bool,
    chosen: Vec<(usize, Vec<usize>)>,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let button = |key: &'static str| ui.button(key, key, ButtonKind::Outline, |_: &mut App, _| {});
    let export = vec![Row::item("PDF"), Row::item("Text")];
    let mut bar = Menubar::new(s.style, "bar", "Document")
        .shortcut("New", "⌘N")
        .danger("Close")
        .disabled(s.disabled)
        .menu(
            "File",
            vec![
                Row::item("New"),
                Row::submenu("Export", export),
                Row::item("Close"),
            ],
        )
        .menu_enabled("Edit", vec![Row::item("Undo")], s.edit)
        .menu(
            "View",
            vec![Row::checkbox("Wrap", s.wrap), Row::item("Zoom")],
        );
    if s.menus == 4 {
        bar = bar.menu("Help", vec![Row::item("About")]);
    }
    let bar = bar.build(
        &s.bar,
        |s: &mut App| &mut s.bar,
        |s, menu, path, _| {
            if (menu, path) == (2, &[0][..]) {
                s.wrap = !s.wrap;
            }
            s.chosen.push((menu, path.to_vec()));
        },
    );
    let page = col()
        .w_full()
        .h_full()
        .padding(40.0)
        .items_start()
        .gap(20.0)
        .dir(s.dir)
        .child(button("before"))
        .child(bar)
        .child(button("after"));
    overlay::root(page)
}

fn sized(setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        bar: Model::new("bar"),
        dir: Direction::Ltr,
        disabled: false,
        menus: 4,
        edit: true,
        wrap: false,
        chosen: vec![],
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, (700.0, 500.0), Env::default());
    rt.frame(0.0);
    rt
}

fn build() -> Runtime<App> {
    sized(|_| {})
}

fn tap(rt: &mut Runtime<App>, key: Key) {
    press(rt, key);
    rt.frame(0.0);
}

fn lit(rt: &Runtime<App>) -> Option<usize> {
    let menu = rt.state.bar.menu();
    menu.menu().highlight(0, menu.rows())
}

fn focus(rt: &mut Runtime<App>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, true));
    rt.frame(0.0);
}

fn over(rt: &mut Runtime<App>, key: &str) {
    let at = center(rt, key);
    point(rt, at);
    rt.frame(0.0);
}

#[test]
fn the_bar_is_one_tab_stop_that_remembers_its_trigger() {
    let mut rt = build();
    focus(&mut rt, "before");
    tap(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "bar:0");
    for (key, to) in [
        (Key::Right, "bar:1"),
        (Key::End, "bar:3"),
        (Key::Right, "bar:0"),
        (Key::Left, "bar:3"),
        (Key::Home, "bar:0"),
        (Key::Right, "bar:1"),
    ] {
        tap(&mut rt, key);
        assert_eq!(focused(&rt), to);
        assert_eq!(rt.state.bar.open(), None);
    }
    tap(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "after");
    focus(&mut rt, "before");
    tap(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "bar:1");
}

#[test]
fn keys_open_a_menu_at_either_end() {
    for (key, row) in [
        (Key::Down, 0),
        (Key::Enter, 0),
        (Key::Text(" ".into()), 0),
        (Key::Up, 2),
    ] {
        let mut rt = build();
        focus(&mut rt, "bar:0");
        tap(&mut rt, key);
        assert_eq!((rt.state.bar.open(), lit(&rt)), (Some(0), Some(row)));
        tap(&mut rt, Key::Escape);
        assert_eq!(rt.state.bar.open(), None);
        assert_eq!(focused(&rt), "bar:0");
    }
}

#[test]
fn arrows_move_between_open_menus_and_through_submenus() {
    let mut rt = build();
    focus(&mut rt, "bar:0");
    tap(&mut rt, Key::Down);
    tap(&mut rt, Key::Left);
    assert_eq!((rt.state.bar.open(), lit(&rt)), (Some(3), Some(0)));
    assert!(rt.presented("bar:0:panel:0").is_none());
    tap(&mut rt, Key::Right);
    assert_eq!(rt.state.bar.open(), Some(0));
    tap(&mut rt, Key::Down);
    tap(&mut rt, Key::Right);
    assert!(rt.presented("bar:0:panel:1").is_some());
    tap(&mut rt, Key::Left);
    assert_eq!(rt.state.bar.open(), Some(0), "the submenu closes first");
    assert!(rt.presented("bar:0:panel:1").is_none());
    tap(&mut rt, Key::Right);
    tap(&mut rt, Key::Down);
    tap(&mut rt, Key::Right);
    assert_eq!((rt.state.bar.open(), lit(&rt)), (Some(1), Some(0)));
    tap(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [(1, vec![0])]);
    assert_eq!(rt.state.bar.open(), None);
    assert_eq!(focused(&rt), "bar:1");
}

#[test]
fn the_pointer_opens_with_a_press_and_then_by_hover() {
    let mut rt = build();
    over(&mut rt, "bar:1");
    rt.frame(1.0);
    assert_eq!(rt.state.bar.open(), None, "hover alone opens nothing");
    click(&mut rt, "bar:0");
    rt.frame(0.0);
    assert_eq!((rt.state.bar.open(), lit(&rt)), (Some(0), None));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    let m = rt.state.style.metrics.menubar;
    let (panel, bar) = (rect(&rt, "bar:0:panel:0"), rect(&rt, "bar"));
    let trigger = rect(&rt, "bar:0");
    assert!(close(panel[1], bar[1] + bar[3] + 4.0), "{panel:?} {bar:?}");
    assert!(close(panel[0], trigger[0] - 4.0));
    assert!(close(bar[3], 32.0) && close(trigger[0], bar[0] + m.inset));
    over(&mut rt, "bar:2");
    assert_eq!(rt.state.bar.open(), Some(2));
    assert!(rt.presented("bar:0:panel:0").is_none());
    click(&mut rt, "bar:2");
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), Some(2), "a press repeats the hover");
    rt.frame(0.6);
    click(&mut rt, "bar:2");
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), None);
    assert_eq!(focused(&rt), "bar:2");
    over(&mut rt, "bar:0");
    assert_eq!(rt.state.bar.open(), None);
}

#[test]
fn an_outside_press_closes_and_a_choice_reports_its_menu() {
    let mut rt = build();
    click(&mut rt, "bar:0");
    rt.frame(0.0);
    let at = (650.0, 450.0);
    rt.pointer_move(at.0, at.1);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), None);
    click(&mut rt, "bar:2");
    rt.frame(0.0);
    let row = node(&rt, "bar:2:item:0:0");
    assert_eq!(row.role(), Role::MenuItemCheckBox);
    click(&mut rt, "bar:2:item:0:0");
    rt.frame(0.0);
    assert!(rt.state.wrap);
    assert_eq!(rt.state.chosen, [(2, vec![0])]);
}

#[test]
fn disabled_menus_are_skipped_and_an_open_one_closes() {
    let mut rt = sized(|s| s.edit = false);
    assert!(node(&rt, "bar:1").is_disabled());
    focus(&mut rt, "bar:0");
    tap(&mut rt, Key::Right);
    assert_eq!(focused(&rt), "bar:2");
    tap(&mut rt, Key::Down);
    over(&mut rt, "bar:1");
    assert_eq!(rt.state.bar.open(), Some(2));
    tap(&mut rt, Key::Left);
    assert_eq!(rt.state.bar.open(), Some(0));
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), None);
    click(&mut rt, "bar:0");
    assert_eq!(rt.state.bar.open(), None);
}

#[test]
fn an_open_menu_that_leaves_the_bar_closes() {
    let mut rt = build();
    click(&mut rt, "bar:3");
    rt.frame(0.0);
    rt.update(|s, _| s.menus = 3);
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), None);
    click(&mut rt, "after");
    assert_eq!(focused(&rt), "after");
}

#[test]
fn the_bar_follows_a_right_to_left_layout() {
    let mut rt = sized(|s| {
        s.dir = Direction::Rtl;
        s.bar = s.bar.clone().rtl(true);
    });
    assert!(rect(&rt, "bar:0")[0] > rect(&rt, "bar:1")[0]);
    focus(&mut rt, "bar:0");
    tap(&mut rt, Key::Left);
    assert_eq!(focused(&rt), "bar:1");
    tap(&mut rt, Key::Right);
    tap(&mut rt, Key::Down);
    let (panel, trigger) = (rect(&rt, "bar:0:panel:0"), rect(&rt, "bar:0"));
    assert!(close(panel[0] + panel[2], trigger[0] + trigger[2] + 4.0));
    tap(&mut rt, Key::Down);
    tap(&mut rt, Key::Left);
    assert!(rect(&rt, "bar:0:panel:1")[0] < panel[0]);
    tap(&mut rt, Key::Left);
    assert_eq!(rt.state.bar.open(), Some(1));
    over(&mut rt, "bar:2");
    assert_eq!(rt.state.bar.open(), Some(2));
}

#[test]
fn roles_states_and_the_raised_trigger() {
    let mut rt = build();
    let bar = node(&rt, "bar");
    assert_eq!((bar.role(), bar.label()), (Role::MenuBar, Some("Document")));
    let file = node(&rt, "bar:0");
    assert_eq!((file.role(), file.label()), (Role::MenuItem, Some("File")));
    assert_eq!(file.is_expanded(), Some(false));
    click(&mut rt, "bar:0");
    rt.frame(0.0);
    for _ in 0..8 {
        rt.frame(0.1);
    }
    assert_eq!(node(&rt, "bar:0").is_expanded(), Some(true));
    assert_eq!(fill(&rt, "bar:0"), Some(rt.state.style.key_surface));
    let row = node(&rt, "bar:0:item:0:0");
    assert_eq!(row.keyboard_shortcut(), Some("⌘N"));
}

#[test]
fn a_held_return_opens_and_chooses_nothing_more() {
    let mut rt = build();
    focus(&mut rt, "bar:0");
    tap(&mut rt, Key::Enter);
    held(&mut rt, PhysicalKeyCode::Enter, Key::Enter);
    rt.frame(0.0);
    assert_eq!(rt.state.bar.open(), Some(0));
    assert_eq!(rt.state.chosen, []);
    tap(&mut rt, Key::Enter);
    assert_eq!(rt.state.chosen, [(0, vec![0])]);
    held(&mut rt, PhysicalKeyCode::Enter, Key::Enter);
    assert_eq!(rt.state.bar.open(), None);
}
