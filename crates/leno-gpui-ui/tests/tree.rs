#![cfg(test)]

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Bounds, Context, Entity, Focusable, KeyDownEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Tree, theme,
    tree::{Item, Light, Model, files, tree_from_paths},
};

const PATHS: [&str; 6] = [
    "assets/fonts/inter.ttf",
    "assets/logo.svg",
    "docs/guide.md",
    "src/main.rs",
    "src/theme.rs",
    "README.md",
];

struct Files {
    model: Model,
    items: Vec<Item>,
    rtl: bool,
    disabled: bool,
    height: f32,
    motion: f32,
    chosen: Vec<String>,
    hot: Rc<RefCell<Vec<String>>>,
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let hot = self.hot.clone();
        hot.borrow_mut().clear();
        let tree = Tree::new(
            theme(false).with_motion_scale(self.motion),
            "files",
            "Files",
        )
        .rtl(self.rtl)
        .disabled(self.disabled)
        .icon(move |row| {
            if row.light == Light::Pointer {
                hot.borrow_mut().push(row.item.value.clone());
            }
            files(row)
        })
        .build(
            &self.items,
            &self.model.clone(),
            move |key, _, cx| view.update(cx, |this, _| this.chosen.push(key.to_owned())),
            window,
            cx,
        );
        div()
            .size_full()
            .child(div().w(px(240.)).h(px(self.height)).child(tree))
    }
}

type View = Entity<Files>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Files {
        model: Model::new(cx).opened(["assets"]).selected("src/main.rs"),
        items: tree_from_paths(&PATHS),
        rtl: false,
        disabled: false,
        height: 400.,
        motion: 0.,
        chosen: Vec::new(),
        hot: Rc::default(),
    });
    cx.simulate_resize(size(px(500.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Files)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn row(cx: &mut VisualTestContext, key: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(String::leak(format!("files:{key}")))
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn focus(view: &View, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("f13");
    cx.update(|window, cx| view.read(cx).model.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

fn lit(view: &View, cx: &VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.model.highlight())
}

fn is_open(view: &View, cx: &VisualTestContext, key: &str) -> bool {
    view.read_with(cx, |v, _| v.model.is_open(key))
}

fn hold(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_press_selects_a_row_and_toggles_a_branch(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!(row(cx, "assets/logo.svg").is_some());
    assert!(row(cx, "src/main.rs").is_none(), "closed content is gone");
    let src = row(cx, "src").unwrap();
    click(cx, src.center());
    let main = row(cx, "src/main.rs").unwrap();
    assert_eq!(main.top(), src.bottom());
    assert_eq!(main.size, size(px(240.), px(28.)));
    click(cx, main.center());
    click(cx, main.center());
    view.read_with(cx, |v, _| {
        assert_eq!(v.chosen, ["src", "src/main.rs"]);
        assert!(v.model.is_selected("src/main.rs"));
    });
    click(cx, src.center());
    assert!(row(cx, "src/main.rs").is_none());
}

#[gpui::test]
fn the_chevron_toggles_without_selecting(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let src = row(cx, "src").unwrap();
    let chevron = point(src.left() + px(16.), src.center().y);
    click(cx, chevron);
    assert!(is_open(&view, cx, "src"));
    click(cx, chevron);
    assert!(!is_open(&view, cx, "src"));
    view.read_with(cx, |v, _| {
        assert_eq!(v.chosen, [] as [std::string::String; 0]);
        assert!(v.model.is_selected("src/main.rs"));
    });
    // The row still takes the next press.
    click(cx, src.center());
    assert_eq!(view.read_with(cx, |v, _| v.chosen.clone()), ["src"]);
}

#[gpui::test]
fn arrows_open_enter_and_leave_branches(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    let at = |cx: &mut VisualTestContext, keys: &str| {
        cx.simulate_keystrokes(keys);
        lit(&view, cx).unwrap()
    };
    assert_eq!(at(cx, "home"), "assets");
    assert_eq!(at(cx, "right"), "assets/fonts");
    assert_eq!(at(cx, "right"), "assets/fonts");
    assert!(is_open(&view, cx, "assets/fonts"));
    assert_eq!(at(cx, "right"), "assets/fonts/inter.ttf");
    assert_eq!(at(cx, "right"), "assets/fonts/inter.ttf");
    assert_eq!(at(cx, "left"), "assets/fonts");
    assert_eq!(at(cx, "left left"), "assets");
    assert!(!is_open(&view, cx, "assets/fonts"));
    assert_eq!(at(cx, "end"), "README.md");
    assert_eq!(at(cx, "down"), "README.md");
    assert_eq!(at(cx, "s"), "src");
    cx.simulate_keystrokes("*");
    assert!(is_open(&view, cx, "docs") && is_open(&view, cx, "src"));
    set(&view, cx, |v| v.rtl = true);
    assert_eq!(at(cx, "left"), "src/main.rs");
    assert_eq!(at(cx, "right"), "src");
}

#[gpui::test]
fn focus_starts_at_the_selected_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| {
        v.model = v.model.clone().opened(["src"]);
    });
    focus(&view, cx);
    assert_eq!(lit(&view, cx).as_deref(), Some("src/main.rs"));
}

#[gpui::test]
fn return_and_space_act_once_while_held(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    cx.simulate_keystrokes("s enter");
    hold(cx, "enter");
    assert!(is_open(&view, cx, "src"));
    assert!(view.read_with(cx, |v, _| v.model.is_selected("src")));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.simulate_keystrokes("space");
    hold(cx, "space");
    assert!(!is_open(&view, cx, "src"));
    cx.simulate_keystrokes("home");
    hold(cx, "down");
    hold(cx, "down");
    assert_eq!(lit(&view, cx).as_deref(), Some("assets/logo.svg"));
}

#[gpui::test]
fn a_branch_that_closes_over_the_highlight_takes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    cx.simulate_keystrokes("l");
    assert_eq!(lit(&view, cx).as_deref(), Some("assets/logo.svg"));
    set(&view, cx, |v| {
        v.model = v.model.clone().opened(["src"]);
    });
    assert_eq!(lit(&view, cx).as_deref(), Some("assets"));
    cx.simulate_keystrokes("down");
    assert_eq!(lit(&view, cx).as_deref(), Some("docs"));
}

#[gpui::test]
fn a_removed_row_leaves_the_highlight_beside_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(&view, cx);
    cx.simulate_keystrokes("d");
    assert_eq!(lit(&view, cx).as_deref(), Some("docs"));
    set(&view, cx, |v| v.items.retain(|item| item.value != "docs"));
    assert_eq!(lit(&view, cx).as_deref(), Some("src"));
    set(&view, cx, |v| v.items.truncate(1));
    assert_eq!(lit(&view, cx).as_deref(), Some("assets/logo.svg"));
    set(&view, cx, |v| v.items.clear());
    cx.simulate_keystrokes("down enter");
    assert_eq!(lit(&view, cx), None);
}

#[gpui::test]
fn keys_scroll_a_short_tree_and_the_pointer_does_not(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.height = 90.);
    assert_eq!(cx.debug_bounds("files").unwrap().size.height, px(90.));
    let y = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.model.area().handle().offset().y);
    let edge = row(cx, "docs").unwrap();
    assert!(edge.bottom() > px(90.));
    cx.simulate_mouse_move(point(px(100.), px(88.)), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(y(cx), px(0.));
    focus(&view, cx);
    cx.simulate_keystrokes("end");
    let last = row(cx, "README.md").unwrap();
    assert_eq!(last.bottom(), px(90.));
    cx.simulate_keystrokes("home");
    assert_eq!(y(cx), px(0.));
    assert_eq!(row(cx, "assets").unwrap().top(), px(0.));
}

#[gpui::test]
fn a_disabled_tree_and_item_ignore_everything(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.items[2].disabled = true);
    let src = row(cx, "src").unwrap();
    click(cx, src.center());
    click(cx, point(src.left() + px(16.), src.center().y));
    assert!(!is_open(&view, cx, "src"));
    focus(&view, cx);
    cx.simulate_keystrokes("end up");
    assert_eq!(lit(&view, cx).as_deref(), Some("docs"), "skips the row");
    set(&view, cx, |v| v.disabled = true);
    let focus = view.read_with(cx, |v, cx| v.model.focus_handle(cx));
    assert!(!cx.update(|window, _| focus.is_focused(window)));
    let assets = row(cx, "assets").unwrap().center();
    click(cx, assets);
    assert!(is_open(&view, cx, "assets"));
}

#[gpui::test]
fn rows_indent_by_their_level(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.motion = 1.);
    let toggle = |cx: &mut VisualTestContext, x: f32| {
        let y = row(cx, "assets/fonts").unwrap().center().y;
        cx.simulate_mouse_move(point(px(x), y), None, Modifiers::default());
        cx.simulate_mouse_down(point(px(x), y), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(point(px(x), y), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        view.read_with(cx, |v, _| (v.model.is_open("assets/fonts"), v.chosen.len()))
    };
    assert_eq!(toggle(cx, 8. + 16. + 8.), (true, 0), "on the chevron");
    assert_eq!(toggle(cx, 8. + 8.), (false, 1), "on the indent");
    set(&view, cx, |v| v.rtl = true);
    assert_eq!(toggle(cx, 240. - 8. - 16. - 8.), (true, 1));
}

#[gpui::test]
fn only_a_pointer_that_moves_lights_a_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let hot = view.read_with(cx, |v, _| v.hot.clone());
    let hot = || hot.borrow().clone();
    let to = |cx: &mut VisualTestContext, at| {
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.run_until_parked();
    };
    let assets = row(cx, "assets").unwrap().center();
    to(cx, assets);
    assert_eq!(hot(), ["assets"]);
    // The branch closes, and another row comes under the pointer.
    let logo = row(cx, "assets/logo.svg").unwrap().center();
    to(cx, logo);
    assert_eq!(hot(), ["assets/logo.svg"]);
    set(&view, cx, |v| v.model = v.model.clone().opened(["src"]));
    assert_eq!(hot(), [] as [std::string::String; 0]);
    to(cx, logo + point(px(1.), px(0.)));
    assert_eq!(hot(), ["src"]);
    focus(&view, cx);
    cx.simulate_keystrokes("down");
    assert!(hot().is_empty(), "a key takes the light away");
    to(cx, point(px(400.), px(400.)));
    to(cx, assets);
    to(cx, point(px(400.), px(400.)));
    assert_eq!(hot(), [] as [std::string::String; 0]);
}
