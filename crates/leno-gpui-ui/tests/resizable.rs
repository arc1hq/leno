#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, FocusHandle, KeyDownEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Render, TestAppContext, TouchDragEvent, TouchPhase,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Panel, Popup, Resizable,
    resizable::{Model, Pane},
    theme,
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Split {
    model: Model,
    popup: Option<Popup>,
    field: FocusHandle,
    vertical: bool,
    rtl: bool,
    disabled: bool,
    three: bool,
    width: f32,
    least: f32,
    saved: Vec<Vec<f32>>,
    clicks: usize,
}

impl Render for Split {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false);
        let view = cx.entity();
        let content = div()
            .size_full()
            .child(div().id("field").size(px(20.)).track_focus(&self.field));
        let press = cx.listener(|this, _, _, _| this.clicks += 1);
        let mut panes = Resizable::new(t, "split", "Project")
            .rtl(self.rtl)
            .disabled(self.disabled)
            .grip(true)
            .pane(
                "Files",
                Pane::new(0.25).min(self.least).collapsible(),
                content,
            )
            .pane(
                "Editor",
                Pane::new(0.75).min(100.),
                div().id("editor").size_full().on_click(press),
            )
            .on_resize(move |shares, _, cx| {
                let shares = shares.to_vec();
                view.update(cx, |this, _| this.saved.push(shares));
            });
        if self.vertical {
            panes = panes.vertical();
        }
        if self.three {
            panes = panes.pane("Notes", Pane::new(0.25), div().size_full());
        }
        let panes = panes.build(&self.model.clone(), window, cx);
        let framed = div().w(px(self.width)).h(px(200.)).child(panes);
        let content = match self.popup.clone() {
            Some(popup) => Panel::new(t, "Open", "Layout", "Sizes", "Close")
                .content(framed)
                .build(&popup, window, cx)
                .into_any_element(),
            None => framed.into_any_element(),
        };
        div().size_full().child(content)
    }
}

type View = Entity<Split>;

fn open(cx: &mut TestAppContext) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Split {
        model: Model::new("split"),
        popup: None,
        field: cx.focus_handle().tab_stop(true),
        vertical: false,
        rtl: false,
        disabled: false,
        three: false,
        width: 401.,
        least: 90.,
        saved: Vec::new(),
        clicks: 0,
    });
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn set(view: &View, cx: &mut VisualTestContext, change: impl FnOnce(&mut Split)) {
    view.update(cx, |v, cx| {
        change(v);
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name).unwrap()
}

/// The first pane's extent along the split.
fn first(view: &View, cx: &mut VisualTestContext) -> f32 {
    let pane = bounds(cx, "split-pane-0").size;
    let vertical = view.read_with(cx, |v, _| v.vertical);
    let long = if vertical { pane.height } else { pane.width };
    long.as_f32().round()
}

fn down(cx: &mut VisualTestContext, clicks: usize) {
    let position = bounds(cx, "split-divider-0").center();
    cx.simulate_mouse_move(position, None, Modifiers::default());
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: clicks,
        ..Default::default()
    });
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn up(cx: &mut VisualTestContext) {
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.run_until_parked();
}

fn tab(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("f13");
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

fn focus(cx: &mut VisualTestContext) {
    tab(cx);
    tab(cx);
}

#[gpui::test]
fn a_divider_follows_the_pointer_past_the_edge_and_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!((first(&view, cx) - 100.).abs() < 0.5);
    down(cx, 1);
    drag(cx, 150., 100.);
    assert!((first(&view, cx) - 150.).abs() < 1.5);
    drag(cx, 900., -40.);
    assert!(
        (first(&view, cx) - 300.).abs() < 0.5,
        "the editor keeps its minimum"
    );
    drag(cx, -200., 100.);
    assert!(first(&view, cx).abs() < 0.5, "the files collapse");
    drag(cx, 200., 100.);
    assert!((first(&view, cx) - 200.).abs() < 1.5);
    assert!(view.read_with(cx, |v, _| v.saved.is_empty()));
    up(cx);
    drag(cx, 300., 100.);
    assert!((first(&view, cx) - 200.).abs() < 1.5);
    view.read_with(cx, |v, _| {
        assert_eq!(v.saved.len(), 1);
        assert_eq!(v.clicks, 0);
        assert_eq!(v.model.dragging(), None);
    });
}

#[gpui::test]
fn a_release_that_was_missed_ends_the_drag(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    down(cx, 1);
    drag(cx, 150., 100.);
    cx.simulate_mouse_move(point(px(250.), px(100.)), None, Modifiers::default());
    cx.run_until_parked();
    assert!((first(&view, cx) - 150.).abs() < 1.5);
    assert_eq!(view.read_with(cx, |v, _| v.saved.len()), 1);
}

#[gpui::test]
fn the_grip_can_be_dragged_over_the_next_pane(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let grip = bounds(cx, "split-divider-0-grip");
    let line = bounds(cx, "split-divider-0-line");
    assert_eq!(grip.size, size(px(6.), px(24.)));
    assert_eq!(line.size, size(px(1.), px(200.)));
    assert!((grip.center().x - line.center().x).abs() < px(0.6));
    let edge = point(line.right() + px(3.), grip.center().y);
    cx.simulate_mouse_move(edge, None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    drag(cx, 200., 100.);
    assert!(first(&view, cx) > 190.);
}

#[gpui::test]
fn escape_puts_a_dragged_divider_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    down(cx, 1);
    drag(cx, 250., 100.);
    cx.simulate_keystrokes("escape");
    assert!((first(&view, cx) - 100.).abs() < 0.5);
    drag(cx, 300., 100.);
    up(cx);
    assert!((first(&view, cx) - 100.).abs() < 0.5);
    assert!(view.read_with(cx, |v, _| v.saved.is_empty()));
}

#[gpui::test]
fn escape_in_a_dialog_ends_the_drag_before_the_dialog(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |v, cx| {
        v.popup = Some(Popup::dialog("layout", cx));
        cx.notify();
    });
    cx.run_until_parked();
    let popup = view.read_with(cx, |v, _| v.popup.clone().unwrap());
    cx.update(|window, cx| popup.open(window, cx));
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
    let start = first(&view, cx);
    down(cx, 1);
    let at = bounds(cx, "split-divider-0").center();
    drag(cx, at.x.as_f32() + 40., at.y.as_f32());
    assert!(first(&view, cx) > start + 30.);
    cx.simulate_keystrokes("escape");
    assert!((first(&view, cx) - start).abs() < 0.5);
    assert!(popup.is_open());
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("escape").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
    assert!(popup.is_open(), "a held Escape acts once");
    cx.simulate_keystrokes("escape");
    assert!(!popup.is_open());
}

#[gpui::test]
fn keys_move_the_divider_and_return_toggles_the_pane(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    focus(cx);
    assert!(cx.update(|window, cx| view.read(cx).model.is_focus_visible(0, window)));
    let press = |cx: &mut VisualTestContext, keys: &str| {
        cx.simulate_keystrokes(keys);
        first(&view, cx)
    };
    assert!((press(cx, "right") - 110.).abs() < 0.5);
    assert!((press(cx, "shift-right") - 160.).abs() < 0.5);
    assert!((press(cx, "left") - 150.).abs() < 0.5);
    assert!((press(cx, "up") - 150.).abs() < 0.5);
    assert!((press(cx, "home") - 90.).abs() < 0.5);
    assert!((press(cx, "end") - 300.).abs() < 0.5);
    assert!(press(cx, "enter").abs() < 0.5);
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.run_until_parked();
    assert!(first(&view, cx).abs() < 0.5, "a held Return acts once");
    assert!((press(cx, "enter") - 300.).abs() < 0.5);
}

#[gpui::test]
fn arrows_follow_the_reading_direction_and_the_axis(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.rtl = true);
    let files = bounds(cx, "split-pane-0");
    assert_eq!(files.right(), px(401.));
    let line = bounds(cx, "split-divider-0-line");
    assert!((line.right() - files.left()).abs() < px(0.6));
    focus(cx);
    cx.simulate_keystrokes("left");
    assert!((first(&view, cx) - 110.).abs() < 0.5);
    down(cx, 1);
    drag(cx, 200., 100.);
    assert!((first(&view, cx) - 200.).abs() < 1.5);
    up(cx);
    set(&view, cx, |v| {
        v.rtl = false;
        v.vertical = true;
        v.model = Model::new("split");
    });
    let before = first(&view, cx);
    down(cx, 1);
    let at = bounds(cx, "split-divider-0").center();
    drag(cx, 0., at.y.as_f32() + 5.);
    up(cx);
    assert!((first(&view, cx) - before - 5.).abs() < 0.5);
    cx.simulate_keystrokes("up");
    assert!((first(&view, cx) - before).abs() < 5.5);
}

#[gpui::test]
fn a_double_click_collapses_the_pane_and_brings_it_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    for expected in [0., 100.] {
        down(cx, 1);
        up(cx);
        down(cx, 2);
        up(cx);
        assert!((first(&view, cx) - expected).abs() < 0.5);
    }
    assert_eq!(view.read_with(cx, |v, _| v.saved.len()), 2);
}

#[gpui::test]
fn focus_leaves_a_pane_that_collapses(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    tab(cx);
    let field = view.read_with(cx, |v, _| v.field.clone());
    assert!(cx.update(|window, _| field.is_focused(window)));
    let model = view.read_with(cx, |v, _| v.model.clone());
    cx.update(|window, _| assert!(model.toggle(0, window)));
    cx.run_until_parked();
    assert!(model.is_collapsed(0));
    assert!(cx.update(|window, _| model.is_focus_visible(0, window)));
    cx.simulate_keystrokes("enter");
    assert!(!model.is_collapsed(0));
}

#[gpui::test]
fn a_disabled_divider_stays_put(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    down(cx, 1);
    drag(cx, 200., 100.);
    set(&view, cx, |v| v.disabled = true);
    assert!((first(&view, cx) - 100.).abs() < 0.5, "the drag is undone");
    up(cx);
    down(cx, 2);
    drag(cx, 250., 100.);
    up(cx);
    focus(cx);
    cx.simulate_keystrokes("right enter");
    assert!((first(&view, cx) - 100.).abs() < 0.5);
}

#[gpui::test]
fn sizes_follow_the_window_and_the_panes(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    set(&view, cx, |v| v.width = 201.);
    assert!(
        (first(&view, cx) - 90.).abs() < 0.5,
        "a pane keeps its minimum"
    );
    set(&view, cx, |v| v.width = 60.);
    let (files, editor) = (bounds(cx, "split-pane-0"), bounds(cx, "split-pane-1"));
    assert!(files.size.width > px(20.) && editor.right() < px(60.5));
    set(&view, cx, |v| {
        v.width = 402.;
        v.three = true;
    });
    assert!((bounds(cx, "split-pane-2").right() - px(402.)).abs() < px(0.5));
    let shares = view.read_with(cx, |v, _| v.model.shares());
    let restored = Model::restored("split", shares.clone());
    set(&view, cx, |v| v.model = restored);
    assert_eq!(view.read_with(cx, |v, _| v.model.shares()), shares);
}

#[gpui::test]
fn a_touch_after_a_key_drags_the_divider(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    down(cx, 1);
    up(cx);
    cx.simulate_keystrokes("right left");
    let start = bounds(cx, "split-divider-0").center();
    for (phase, x) in [
        (TouchPhase::Started, start.x),
        (TouchPhase::Moved, px(180.)),
        (TouchPhase::Ended, px(180.)),
    ] {
        cx.simulate_event(TouchDragEvent {
            position: point(x, start.y),
            start_position: start,
            phase,
        });
        cx.run_until_parked();
    }
    assert!((first(&view, cx) - 180.).abs() < 1.5);
    assert_eq!(view.read_with(cx, |v, _| v.saved.len()), 3);
}

#[gpui::test]
fn new_limits_keep_a_drag_and_the_size_to_return_to(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let model = view.read_with(cx, |v, _| v.model.clone());
    let at = bounds(cx, "split-divider-0").center();
    down(cx, 1);
    drag(cx, at.x.as_f32() + 60., at.y.as_f32());
    assert_eq!(first(&view, cx).to_bits(), 160_f32.to_bits());
    set(&view, cx, |v| v.least = 80.);
    assert_eq!(model.dragging(), Some(0));
    drag(cx, at.x.as_f32() + 80., at.y.as_f32());
    assert_eq!(first(&view, cx).to_bits(), 180_f32.to_bits());
    up(cx);
    cx.update(|window, _| model.toggle(0, window));
    cx.run_until_parked();
    set(&view, cx, |v| v.least = 90.);
    cx.update(|window, _| model.toggle(0, window));
    cx.run_until_parked();
    assert_eq!(first(&view, cx).to_bits(), 180_f32.to_bits());
}
