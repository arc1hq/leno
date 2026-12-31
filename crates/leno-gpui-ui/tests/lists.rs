#![cfg(test)]

use gpui::{
    Context, Focusable, KeyUpEvent, Keystroke, Modifiers, MouseButton, Render, SharedString,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    dropdown::{Dropdown, Menu, Row, Selection},
    select::{Item, Model, Select},
    theme,
};

struct Lists {
    menu: Dropdown,
    field: Model,
    items: Vec<Item>,
    value: SharedString,
    actions: Vec<Vec<usize>>,
    bubbled: Vec<String>,
    disabled: bool,
    compact: bool,
    motion_scale: f32,
}

impl Lists {
    fn new(cx: &Context<Self>) -> Self {
        Self {
            menu: Dropdown::new(
                "tools",
                vec![
                    Row::label("Tools"),
                    Row::item("Cut").enabled(false),
                    Row::checkbox("Wrap", false),
                    Row::submenu("Export", vec![Row::item("Image"), Row::item("PDF")]),
                    Row::radio("Light", true),
                    Row::radio("Dark", false),
                ],
                cx,
            ),
            field: Model::new("format", cx),
            items: vec![
                Item::new("a", "Plain"),
                Item::new("b", "Broken").enabled(false),
                Item::new("c", "Script"),
                Item::new("d", "Table"),
            ],
            value: "a".into(),
            actions: Vec::new(),
            bubbled: Vec::new(),
            disabled: false,
            compact: false,
            motion_scale: 1.,
        }
    }
}

impl Render for Lists {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(false).with_motion_scale(self.motion_scale);
        let menu = Menu::new(colors, "Tools")
            .disabled(self.disabled)
            .compact(self.compact)
            .build(
                &self.menu,
                cx.listener(|this, action: &Selection, _, _| {
                    this.actions.push(action.path.clone());
                }),
                window,
                cx,
            );
        let field = Select::new(colors, "Format")
            .disabled(self.disabled)
            .compact(self.compact)
            .build(
                &self.field,
                &self.items,
                Some(&self.value),
                cx.listener(|this, value: &SharedString, _, _| this.value.clone_from(value)),
                window,
                cx,
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, _| {
                this.bubbled.push(event.keystroke.key.clone());
            }))
            .child(menu)
            .child(field)
    }
}

#[gpui::test]
fn menu_handles_nested_keys_and_checked_rows(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = Lists::new(cx);
        state.menu.focus_handle(cx).focus(window, cx);
        state
    });
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    cx.simulate_keystrokes("down");
    assert_eq!(menu.highlight(0), Some(4));
    cx.simulate_keystrokes("home");
    assert_eq!(menu.highlight(0), Some(2));
    cx.simulate_keystrokes("space");
    assert!(menu.rows()[2].checked);
    cx.simulate_keystrokes("end enter");
    assert!(menu.rows()[5].checked && !menu.rows()[4].checked);
    cx.simulate_keystrokes("home down right");
    assert_eq!(menu.highlight(1), Some(0));
    cx.simulate_keystrokes("escape");
    assert!(menu.is_open());
    assert_eq!(menu.highlight(1), None);
    cx.simulate_keystrokes("right down enter");
    assert!(!menu.is_open());
    assert_eq!(
        view.read_with(cx, |v, _| v.actions.clone()),
        [vec![2], vec![5], vec![3, 1]]
    );
    cx.update(|window, cx| assert!(menu.focus_handle(cx).is_focused(window)));
}

#[gpui::test]
fn select_reconciles_changes_and_keeps_navigation_separate_from_commit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = Lists::new(cx);
        state.field.focus_handle(cx).focus(window, cx);
        state
    });
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.simulate_keystrokes("down down");
    assert_eq!(field.highlight(), Some(2));
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "a");
    view.update(cx, |v, cx| {
        v.items.swap(2, 3);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(field.highlight(), Some(3));
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "c");
    assert!(!field.is_open());
    cx.simulate_keystrokes("t");
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "d");
    cx.simulate_keystrokes("up home escape");
    assert!(!field.is_open());
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "d");
}

#[gpui::test]
fn outside_press_dismisses_without_stealing_focus_from_the_next_field(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    let click = |x, y| point(px(x), px(y));
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.simulate_click(click(16., 15.), Modifiers::default());
    assert!(menu.is_open());
    cx.simulate_click(click(26., 100.), Modifiers::default());
    assert!(menu.rows()[2].checked);
    cx.simulate_click(click(208., 60.), Modifiers::default());
    assert!(!menu.is_open());
    assert!(field.is_open());
    cx.simulate_click(click(18., 150.), Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "c");
    assert!(!field.is_open());
}

fn press(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn shortcuts_bubble_and_keyboard_activation_runs_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = Lists::new(cx);
        state.menu.focus_handle(cx).focus(window, cx);
        state
    });
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    press(cx, "w");
    assert!(!menu.is_open());
    press(cx, "enter");
    assert!(menu.is_open());
    press(cx, "home");
    press(cx, "space");
    assert_eq!(view.read_with(cx, |v, _| v.actions.clone()), [vec![2]]);
    press(cx, "escape");
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.update(|window, cx| field.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    press(cx, "space");
    assert!(field.is_open());
    press(cx, "right");
    press(cx, "down");
    press(cx, "enter");
    assert!(!field.is_open());
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "c");
    assert_eq!(view.read_with(cx, |v, _| v.bubbled.clone()), ["w", "right"]);
}

fn submenu(cx: &mut VisualTestContext) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds("tools:menu:1")
}

fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.run_until_parked();
}

fn advance(cx: &mut VisualTestContext, ms: u64) {
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(ms));
    cx.update(Window::simulate_next_frame);
    cx.run_until_parked();
}

#[gpui::test]
fn hovering_a_submenu_requires_an_uninterrupted_delay(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    cx.simulate_click(point(px(16.), px(15.)), Modifiers::default());
    hover(cx, 30., 128.);
    assert_eq!(menu.highlight(0), Some(3));
    advance(cx, 60);
    hover(cx, 420., 280.);
    assert_eq!(menu.highlight(0), None);
    hover(cx, 30., 128.);
    advance(cx, 50);
    assert!(submenu(cx).is_none());
    advance(cx, 55);
    let child = submenu(cx).unwrap();
    hover(cx, 172., 146.);
    assert!(submenu(cx).is_some());
    cx.simulate_mouse_move(
        child.origin + point(px(16.), px(14.)),
        None,
        Modifiers::default(),
    );
    assert_eq!(menu.highlight(1), Some(0));
    cx.simulate_keystrokes("escape");
    assert!(menu.is_open());
    assert!(submenu(cx).is_none());
    cx.simulate_click(child.center(), Modifiers::default());
    assert!(!menu.is_open());
}

#[gpui::test]
fn keyboard_navigation_cancels_hover_and_moving_away_closes_only_the_child(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    cx.simulate_click(point(px(16.), px(15.)), Modifiers::default());
    hover(cx, 32., 128.);
    advance(cx, 60);
    press(cx, "down");
    advance(cx, 60);
    assert_eq!(menu.highlight(0), Some(4));
    assert!(submenu(cx).is_none());
    hover(cx, 33., 128.);
    advance(cx, 105);
    assert!(submenu(cx).is_some());
    hover(cx, 33., 158.);
    assert_eq!(menu.highlight(0), Some(4));
    assert!(submenu(cx).is_none());
    assert!(menu.is_open());
}

#[gpui::test]
fn outside_press_in_the_old_child_bounds_dismisses_the_parent(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = Lists::new(cx);
        state.menu.focus_handle(cx).focus(window, cx);
        state
    });
    let menu = view.read_with(cx, |v, _| v.menu.clone());
    cx.simulate_keystrokes("home down right");
    let child = submenu(cx).unwrap();
    cx.simulate_keystrokes("left");
    assert!(menu.is_open());
    cx.simulate_click(child.center(), Modifiers::default());
    assert!(!menu.is_open());
}

#[gpui::test]
fn disabling_an_open_control_drops_focus_and_wont_restore_it(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    for id in ["format", "tools"] {
        let trigger = cx.debug_bounds(id).unwrap();
        cx.simulate_click(trigger.center(), Modifiers::default());
        assert!(view.read_with(cx, |v, _| v.menu.is_open() || v.field.is_open()));
        view.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let v = view.read(cx);
            assert!(!v.menu.is_open() && !v.field.is_open());
            assert!(!v.menu.focus_handle(cx).is_focused(window));
            assert!(!v.field.focus_handle(cx).is_focused(window));
        });
        view.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        assert!(view.read_with(cx, |v, _| !v.menu.is_open() && !v.field.is_open()));
    }
}

#[gpui::test]
fn replacing_a_pressed_option_cannot_commit_a_different_key(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    let trigger = cx.debug_bounds("format").unwrap();
    cx.simulate_click(trigger.center(), Modifiers::default());
    let target = cx.debug_bounds("format:option:2").unwrap().center();
    cx.simulate_mouse_down(target, MouseButton::Left, Modifiers::default());
    view.update(cx, |v, cx| {
        v.items.swap(2, 3);
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "a");
    assert!(view.read_with(cx, |v, _| v.field.is_open()));
    cx.simulate_click(target, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "d");
}

#[gpui::test]
fn select_shows_eight_rows_and_scrolls_to_the_last_choice(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    for compact in [false, true] {
        view.update(cx, |v, cx| {
            v.items = (0..14)
                .map(|i| Item::new(i.to_string(), format!("Format {i}")))
                .collect();
            v.value = "13".into();
            v.compact = compact;
            cx.notify();
        });
        cx.run_until_parked();
        let trigger = cx.debug_bounds("format").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::default());
        let panel = cx.debug_bounds("format:list").unwrap();
        let item = cx.debug_bounds("format:option:13").unwrap();
        assert_eq!(trigger.size.width, px(if compact { 188. } else { 216. }));
        assert_eq!(item.size.height, px(if compact { 24. } else { 28. }));
        assert_eq!(panel.size.width, trigger.size.width);
        assert_eq!(panel.size.height, item.size.height * 8. + px(8.));
        assert!(panel.contains(&item.center()));
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn menu_uses_trigger_width_and_aligns_submenu_with_parent_row(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = Lists::new(cx);
        state.menu.focus_handle(cx).focus(window, cx);
        state
    });
    for compact in [false, true] {
        view.update(cx, |v, cx| {
            v.compact = compact;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("down home down right");
        let trigger = cx.debug_bounds("tools").unwrap();
        let root = cx.debug_bounds("tools:menu:0").unwrap();
        let row = cx.debug_bounds("tools:item:0:3").unwrap();
        let child = submenu(cx).unwrap();
        assert_eq!(trigger.size.width, px(if compact { 158. } else { 176. }));
        assert_eq!(root.size.width, trigger.size.width);
        assert_eq!(child.size.width, root.size.width);
        assert_eq!(row.size.height, px(if compact { 23. } else { 26. }));
        assert_eq!(child.origin.y, row.origin.y);
        assert_eq!(child.origin.x, row.right());
        cx.simulate_keystrokes("escape escape");
    }
}

#[gpui::test]
fn paging_and_modified_arrows_move_the_highlight_without_committing(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut state = Lists::new(cx);
        state.items = (0..24)
            .map(|i| Item::new(i.to_string(), format!("Item {i}")))
            .collect();
        state.value = "0".into();
        state.field.focus_handle(cx).focus(window, cx);
        state
    });
    let field = view.read_with(cx, |v, _| v.field.clone());
    cx.simulate_keystrokes("enter pagedown");
    assert!(field.highlight().unwrap() > 1);
    cx.simulate_keystrokes("pageup");
    assert_eq!(field.highlight(), Some(0));
    cx.simulate_keystrokes("secondary-down");
    assert_eq!(field.highlight(), Some(23));
    cx.simulate_keystrokes("secondary-up");
    assert_eq!(field.highlight(), Some(0));
    cx.simulate_keystrokes("escape");
    assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "0");
}

#[gpui::test]
fn select_hover_yields_to_the_focus_ring(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let painted = |cx: &mut VisualTestContext, color| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.border_color == color)
        })
    };
    let t = theme(false);
    let position = cx.debug_bounds("format").unwrap().center();
    cx.simulate_mouse_move(position, None, Modifiers::default());
    assert!(painted(cx, t.field_hover));
    cx.update(|window, cx| view.read(cx).field.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    assert!(painted(cx, t.field_focus));
    hover(cx, 340., 240.);
    assert!(painted(cx, t.field_focus));
    cx.update(Window::blur);
    cx.run_until_parked();
    assert!(painted(cx, t.field_edge));
}

#[gpui::test]
fn custom_width_and_leading_graphics_apply_to_the_trigger_and_menu(cx: &mut TestAppContext) {
    struct Swatches(Dropdown);
    impl Render for Swatches {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Menu::new(theme(false), "Color")
                .value("Ruby")
                .width(144.)
                .leading(|name| {
                    div()
                        .size(px(12.))
                        .debug_selector(|| format!("mark-{name}"))
                })
                .build(&self.0, |_, _, _| {}, window, cx)
        }
    }
    let (_, cx) = cx.add_window_view(|_, cx| {
        Swatches(Dropdown::new(
            "color",
            vec![
                Row::label("Colors"),
                Row::item("Blue"),
                Row::separator(),
                Row::item("Vermilion"),
            ],
            cx,
        ))
    });
    let trigger = cx.debug_bounds("color").unwrap();
    assert_eq!(trigger.size.width, px(144.));
    assert!(trigger.contains(&cx.debug_bounds("mark-Ruby").unwrap().center()));
    cx.simulate_click(trigger.center(), Modifiers::default());
    let list = cx.debug_bounds("color:menu:0").unwrap();
    assert_eq!(list.size.width, trigger.size.width);
    assert!(list.contains(&cx.debug_bounds("mark-Blue").unwrap().center()));
    assert!(cx.debug_bounds("mark-Colors").is_none());
}

fn panel_opacity(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|q| {
                q.bounds.size.height.0 > 70. * scale && q.bounds.size.width.0 > 140. * scale
            })
            .filter_map(|q| q.background.as_solid())
            .find(|color| color.l > 0.99)
            .map_or(0., |color| color.a)
    })
}

#[gpui::test]
fn list_entries_fade_without_changing_bounds_or_blocking_input(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    for (id, panel) in [("tools", "tools:menu:0"), ("format", "format:list")] {
        let trigger = cx.debug_bounds(id).unwrap();
        cx.simulate_click(trigger.center(), Modifiers::default());
        let before = cx.debug_bounds(panel).unwrap();
        advance(cx, 25);
        let opacity = panel_opacity(cx);
        assert!((opacity - 0.58).abs() < 0.02, "{id} at 25ms: {opacity}");
        if id == "tools" {
            cx.simulate_keystrokes("home space");
            assert!(view.read_with(cx, |v, _| v.menu.rows()[2].checked));
        } else {
            cx.simulate_keystrokes("down");
            assert_eq!(view.read_with(cx, |v, _| v.field.highlight()), Some(2));
        }
        advance(cx, 80);
        assert!(panel_opacity(cx) > 0.99);
        assert_eq!(cx.debug_bounds(panel).unwrap(), before);
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn list_motion_obeys_theme_duration_and_os_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Lists::new(cx));
    for (scale, reduced) in [(2., false), (0., false), (1., true)] {
        view.update(cx, |v, cx| {
            v.motion_scale = scale;
            cx.notify();
        });
        cx.update(|_, cx| cx.set_reduce_motion(reduced));
        cx.run_until_parked();
        let trigger = cx.debug_bounds("format").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::default());
        if reduced || scale < f32::EPSILON {
            assert!(panel_opacity(cx) > 0.99);
        } else {
            advance(cx, 100);
            let opacity = panel_opacity(cx);
            assert!((opacity - 0.875).abs() < 0.02, "{opacity}");
        }
        let point = cx.debug_bounds("format:option:3").unwrap().center();
        cx.simulate_click(point, Modifiers::default());
        assert_eq!(view.read_with(cx, |v, _| v.value.clone()), "d");
        assert!(!view.read_with(cx, |v, _| v.field.is_open()));
    }
}
