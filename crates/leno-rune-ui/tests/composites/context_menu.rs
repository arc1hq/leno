use crate::support::{center, chord, close, fill, focused, node, point, press, rect};
use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, ContextMenu, Controls, Theme,
    context_menu::{Dropdown, Row},
    theme,
};
use rune::{
    Cx, Direction, El, Env, Key, Mods, Runtime, ScrollSpec, TouchPhase, col, rune_a11y::Role,
};

struct App {
    style: Theme,
    menu: Dropdown,
    disabled: bool,
    rtl: bool,
    /// Leave the area in a column that is wider than it.
    wide: bool,
    chosen: Vec<Vec<usize>>,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let button = |key: &'static str| ui.button(key, key, ButtonKind::Outline, |_: &mut App, _| {});
    let area = col()
        .size(260.0, 140.0)
        .padding(12.0)
        .border(3.0, s.style.border)
        .center()
        .child(button("inside"));
    let menu = ContextMenu::new(s.style, "Clip")
        .shortcut("Copy", "⌘C")
        .danger("Delete")
        .disabled(s.disabled)
        .build(
            area,
            &s.menu,
            |s: &mut App| &mut s.menu,
            |s, path, _| s.chosen.push(path.to_vec()),
        );
    let page = col()
        .w_full()
        .h_full()
        .padding(40.0)
        .gap(20.0)
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(button("before"))
        .child(menu);
    let page = if s.wide { page } else { page.items_start() };
    overlay::root(page)
}

fn rows() -> Vec<Row> {
    vec![
        Row::item("Copy"),
        Row::item("Paste").enabled(false),
        Row::submenu("Share", vec![Row::item("Link")]),
        Row::checkbox("Pinned", false),
        Row::item("Delete"),
    ]
}

fn sized(size: (f32, f32), setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        menu: Dropdown::new("clip", rows()),
        disabled: false,
        rtl: false,
        wide: false,
        chosen: vec![],
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.frame(0.0);
    rt
}

fn build() -> Runtime<App> {
    sized((700.0, 500.0), |_| {})
}

fn right_click(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn press_at(rt: &mut Runtime<App>, (x, y): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.frame(0.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

/// Whether the panel hangs from `(x, y)`.
fn hangs(rt: &Runtime<App>, (x, y): (f32, f32)) -> bool {
    let [left, top, ..] = rect(rt, "clip:panel:0");
    (left - x).abs() < 1.0 && (top - y).abs() < 1.0
}

#[test]
fn a_right_click_opens_it_at_the_pointer_and_another_moves_it() {
    let mut rt = build();
    let [x, y, w, h] = rect(&rt, "clip");
    assert!(close(w, 260.0) && close(h, 140.0));
    right_click(&mut rt, (x + 20.0, y + 30.0));
    assert!(hangs(&rt, (x + 20.0, y + 30.0)));
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    right_click(&mut rt, (x + 10.0, y + 10.0));
    assert!(rt.state.menu.is_open());
    assert!(hangs(&rt, (x + 10.0, y + 10.0)));
    right_click(&mut rt, (650.0, 480.0));
    assert!(!rt.state.menu.is_open(), "outside the area it only closes");
    let area = node(&rt, "clip");
    assert_eq!((area.role(), area.label()), (Role::Group, Some("Clip")));
}

#[test]
fn a_menu_near_the_window_edge_stays_inside() {
    let mut rt = sized((330.0, 240.0), |_| {});
    let [x, y, w, h] = rect(&rt, "clip");
    right_click(&mut rt, (x + w - 6.0, y + h - 6.0));
    let [left, top, wide, tall] = rect(&rt, "clip:panel:0");
    assert!(left >= -0.5 && top >= -0.5, "{left} {top}");
    assert!(left + wide <= 330.5 && top + tall <= 240.5, "{wide} {tall}");
}

#[test]
fn a_menu_longer_than_the_window_scrolls_to_its_rows() {
    let rows = (0..30).map(|at| Row::item(format!("Row {at}"))).collect();
    let mut rt = sized((330.0, 240.0), |app| app.menu = Dropdown::new("clip", rows));
    let at = center(&rt, "clip");
    right_click(&mut rt, at);
    press(&mut rt, Key::End);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [_, top, _, tall] = rect(&rt, "clip:panel:0");
    let [_, y, _, h] = rect(&rt, "clip:item:0:29");
    assert!(top >= -0.5 && top + tall <= 240.5, "{top} {tall}");
    assert!(y >= top && y + h <= top + tall, "{y} {h}");
}

#[test]
fn a_long_press_opens_it_and_lifting_chooses_nothing() {
    let mut rt = build();
    let [x, y, ..] = rect(&rt, "clip");
    let (x, y) = (x + 20.0, y + 20.0);
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.frame(0.3);
    assert!(!rt.state.menu.is_open());
    rt.frame(0.3);
    rt.frame(0.0);
    assert!(rt.state.menu.is_open());
    rt.touch(1, TouchPhase::Ended, x, y, 0.7);
    rt.frame(0.0);
    assert!(rt.state.menu.is_open());
    assert_eq!(rt.state.chosen, Vec::<Vec<usize>>::new());
}

#[test]
fn keys_open_it_below_what_has_focus_and_return_there() {
    let mut rt = build();
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    for key in ["clip", "inside"] {
        rt.update(move |_, tx| tx.focus(key, true));
        rt.frame(0.0);
        for (shortcut, mods) in [
            (Key::ContextMenu, Mods::default()),
            (Key::Function(10), shift),
        ] {
            chord(&mut rt, shortcut, mods);
            rt.frame(0.0);
            assert!(rt.state.menu.is_open());
            let [x, y, _, h] = rect(&rt, key);
            assert!(hangs(&rt, (x, y + h)), "{key}");
            let rows = rt.state.menu.rows().to_vec();
            assert_eq!(rt.state.menu.menu().highlight(0, &rows), Some(0));
            press(&mut rt, Key::Escape);
            rt.frame(0.0);
            assert_eq!(focused(&rt), key);
        }
    }
}

#[test]
fn a_pointer_menu_lights_nothing_and_rows_show_their_details() {
    let mut rt = build();
    let at = center(&rt, "clip");
    right_click(&mut rt, (at.0 - 100.0, at.1 - 50.0));
    let rows = rt.state.menu.rows().to_vec();
    assert_eq!(rt.state.menu.menu().highlight(0, &rows), None);
    assert_eq!(node(&rt, "clip:item:0:0").keyboard_shortcut(), Some("⌘C"));
    let at = center(&rt, "clip:item:0:4");
    point(&mut rt, at);
    for _ in 0..8 {
        rt.frame(0.1);
    }
    assert_eq!(fill(&rt, "clip:item:0:4"), Some(rt.state.style.error_soft));
    press(&mut rt, Key::Enter);
    rt.frame(0.0);
    assert_eq!(rt.state.chosen, [vec![4]]);
    assert_eq!(focused(&rt), "clip");
}

#[test]
fn submenus_and_checks_work_in_both_directions() {
    for rtl in [false, true] {
        let mut rt = sized((700.0, 500.0), |s| {
            s.rtl = rtl;
            s.menu = s.menu.clone().rtl(rtl);
        });
        let [x, y, w, _] = rect(&rt, "clip");
        let at = if rtl { x + w - 10.0 } else { x + 10.0 };
        right_click(&mut rt, (at, y + 10.0));
        press(&mut rt, Key::End);
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        press(&mut rt, if rtl { Key::Left } else { Key::Right });
        rt.frame(0.0);
        let (parent, child) = (rect(&rt, "clip:panel:0"), rect(&rt, "clip:panel:1"));
        assert_eq!(child[0] < parent[0], rtl);
        press(&mut rt, Key::Enter);
        rt.frame(0.0);
        right_click(&mut rt, (at, y + 10.0));
        press(&mut rt, Key::Text("p".into()));
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.chosen, [vec![2, 0], vec![3]]);
        assert!(rt.state.menu.rows()[3].checked);
    }
}

#[test]
fn a_disabled_area_has_no_menu_and_keeps_its_content() {
    let mut rt = build();
    let at = center(&rt, "clip");
    right_click(&mut rt, (at.0 - 100.0, at.1 - 50.0));
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(!rt.state.menu.is_open());
    assert!(rt.presented("clip:panel:0").is_none());
    right_click(&mut rt, (at.0 - 100.0, at.1 - 50.0));
    assert!(!rt.state.menu.is_open());
    assert!(!node(&rt, "inside").is_disabled());
}

#[test]
fn a_submenu_is_pressed_where_it_is_drawn() {
    for rtl in [false, true] {
        let mut rt = sized((700.0, 500.0), |s| {
            s.rtl = rtl;
            s.menu = s.menu.clone().rtl(rtl);
        });
        let [x, y, w, _] = rect(&rt, "clip");
        let at = if rtl { x + w - 10.0 } else { x + 10.0 };
        right_click(&mut rt, (at, y + 10.0));
        let share = center(&rt, "clip:item:0:2");
        press_at(&mut rt, share);
        let link = center(&rt, "clip:item:1:0");
        assert!(rt.state.menu.is_open());
        press_at(&mut rt, link);
        assert_eq!(rt.state.chosen, [vec![2, 0]], "right to left: {rtl}");
        assert!(!rt.state.menu.is_open());
    }
}

#[test]
fn a_menu_opens_at_the_pointer_and_below_focus_in_a_wider_column() {
    for (rtl, wide) in [(false, true), (true, false), (true, true)] {
        let mut rt = sized((700.0, 500.0), |s| {
            s.rtl = rtl;
            s.wide = wide;
            s.menu = s.menu.clone().rtl(rtl);
        });
        let start = |rt: &Runtime<App>| {
            let [left, top, wide, _] = rect(rt, "clip:panel:0");
            (if rtl { left + wide } else { left }, top)
        };
        let near = |(a, b): (f32, f32), (x, y): (f32, f32)| {
            assert!(
                (a - x).abs() < 1.0 && (b - y).abs() < 1.0,
                "{rtl} {wide}: {a} {b}, not {x} {y}"
            );
        };
        let [x, y, w, _] = rect(&rt, "clip");
        for (across, down) in [(w - 20.0, 30.0), (w - 60.0, 10.0)] {
            let at = if rtl { x + across } else { x + w - across };
            right_click(&mut rt, (at, y + down));
            near(start(&rt), (at, y + down));
        }
        press(&mut rt, Key::Escape);
        rt.update(|_, tx| tx.focus("inside", true));
        rt.frame(0.0);
        chord(&mut rt, Key::ContextMenu, Mods::default());
        rt.frame(0.0);
        let [x, y, _, h] = rect(&rt, "inside");
        near(start(&rt), (x, y + h));
    }
}

#[test]
fn a_menu_in_a_scrolled_area_opens_at_the_pointer() {
    let mut rt = Runtime::new(
        (Dropdown::new("clip", rows()), theme(false)),
        |s: &(Dropdown, Theme), _| {
            let area = col().size(200.0, 100.0).scroll(ScrollSpec::default());
            let area = area.child(col().size(200.0, 600.0));
            let menu = ContextMenu::new(s.1.with_motion_scale(0.0), "Clip");
            let menu = menu.build(
                area,
                &s.0,
                |s: &mut (Dropdown, Theme)| &mut s.0,
                |_, _, _| {},
            );
            overlay::root(col().w_full().h_full().child(menu))
        },
        (700.0, 500.0),
        Env::default(),
    );
    rt.frame(0.0);
    rt.wheel(100.0, 50.0, -200.0);
    rt.settle_all();
    rt.frame(1.0);
    rt.pointer_move(80.0, 40.0);
    rt.secondary_down(80.0, 40.0);
    rt.secondary_up(80.0, 40.0);
    rt.frame(0.0);
    rt.frame(0.0);
    let [left, top, ..] = rt.presented("clip:panel:0").unwrap().0;
    assert!(
        (left - 80.0).abs() < 1.0 && (top - 40.0).abs() < 1.0,
        "{left} {top}"
    );
}
