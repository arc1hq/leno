use std::time::Duration;

use gpui::{
    Anchor, Context, Div, FocusHandle, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, Render, Stateful, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    Window, div, point, prelude::*, px, size,
};
use leno_gpui::{
    Status,
    choices::button,
    panels::{self, Popup},
    tooltip::{Surface, Tooltip},
};

struct Fixture {
    tip: Tooltip,
    dialog: Popup,
    root: FocusHandle,
    focus: [FocusHandle; 3],
    disabled: bool,
    removed: bool,
    shifted: bool,
    fade: f32,
    presses: usize,
    under: usize,
}

impl Fixture {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.activate_window();
        let focus = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        let dialog = Popup::dialog("dialog", cx);
        dialog.set_initial_focus(Some(focus[2].clone()));
        let root = cx.focus_handle();
        root.focus(window, cx);
        Self {
            root,
            tip: Tooltip::new("tip", cx),
            dialog,
            focus,
            disabled: false,
            removed: false,
            shifted: false,
            fade: 0.,
            presses: 0,
            under: 0,
        }
    }

    fn button(&self, index: usize, cx: &Context<Self>) -> Stateful<Div> {
        let key = KEYS[index];
        let face = div()
            .id(key)
            .w(px(60.))
            .h(px(30.))
            .flex_none()
            .debug_selector(|| key.into());
        let status = if self.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        button(face, status, cx.listener(|this, _, _, _| this.presses += 1))
            .when(!self.disabled, |el| el.track_focus(&self.focus[index]))
    }

    fn hinted(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let control = self.button(index, cx);
        let fade = self.fade;
        self.tip.render(
            KEYS[index],
            control,
            |_| {
                let body = div().id("bubble").w(px(120.)).h(px(24.));
                Surface::new(body.debug_selector(|| "bubble".into()))
                    .placement(Anchor::TopCenter, px(4.))
                    .motion(fade, fade)
            },
            window,
            cx,
        )
    }
}

const KEYS: [&str; 3] = ["bold", "italic", "save"];

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = div()
            .flex()
            .when(!self.removed, |row| {
                row.child(self.hinted(0, window, cx))
                    .child(self.hinted(1, window, cx))
            })
            .when(self.shifted, |row| row.mt(px(80.)));
        let save = self.hinted(2, window, cx);
        let trigger = div().id("open").size(px(30.));
        let dialog = self.dialog.clone().render(
            trigger,
            false,
            |_| {
                panels::Surface::new(
                    div()
                        .id("panel")
                        .w(px(300.))
                        .h(px(200.))
                        .p(px(80.))
                        .debug_selector(|| "panel".into())
                        .child(save),
                )
            },
            window,
            cx,
        );
        div()
            .size_full()
            .track_focus(&self.root)
            .pt(px(100.))
            .pl(px(100.))
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            })
            .child(
                div()
                    .id("under")
                    .absolute()
                    .top(px(40.))
                    .left(px(40.))
                    .w(px(300.))
                    .h(px(55.))
                    .on_click(cx.listener(|this, _, _, _| this.under += 1)),
            )
            .child(tools)
            .child(dialog)
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (view, cx) = cx.add_window_view(Fixture::new);
        cx.simulate_resize(size(px(480.), px(400.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Fixture)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn tip(&self) -> Tooltip {
        self.view.read_with(self.cx, |this, _| this.tip.clone())
    }

    fn active(&self) -> Option<String> {
        self.tip().active().map(|key| key.to_string())
    }

    fn center(&mut self, key: &'static str) -> Point<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default().center()
    }

    fn move_to(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
    }

    fn hover(&mut self, key: &'static str) {
        let at = self.center(key);
        self.move_to(at);
    }

    fn away(&mut self) {
        self.move_to(point(px(5.), px(390.)));
        self.wait(50);
    }

    fn wait(&mut self, millis: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.cx.run_until_parked();
    }

    fn key(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke {
                key: key.to_owned(),
                ..Keystroke::default()
            },
        });
    }

    fn presses(&self) -> usize {
        self.view.read_with(self.cx, |this, _| this.presses)
    }

    fn focused(&mut self, index: usize) -> bool {
        let view = self.view.clone();
        self.cx
            .update(|window, cx| view.read(cx).focus[index].is_focused(window))
    }
}

#[gpui::test]
fn opens_after_a_rest_then_follows_the_pointer_to_the_next_trigger(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(590);
    assert_eq!(app.active(), None);
    app.wait(20);
    assert_eq!(app.active().as_deref(), Some("bold"));
    let (bubble, trigger) = (
        app.cx.debug_bounds("bubble").unwrap(),
        app.cx.debug_bounds("bold").unwrap(),
    );
    assert_eq!(bubble.bottom() + px(4.), trigger.top());
    assert_eq!(bubble.center().x, trigger.center().x);
    app.hover("italic");
    assert_eq!(app.active().as_deref(), Some("italic"));
    app.away();
    assert_eq!(app.active(), None);
    app.wait(200);
    app.hover("bold");
    assert_eq!(app.active().as_deref(), Some("bold"), "still warm");
    app.away();
    app.wait(500);
    app.hover("bold");
    assert_eq!(app.active(), None, "cold again");
}

#[gpui::test]
fn a_press_closes_until_the_pointer_returns_and_still_reaches_the_control(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(610);
    let at = app.center("bold");
    app.cx.simulate_click(at, Modifiers::default());
    assert_eq!((app.active(), app.presses()), (None, 1));
    app.move_to(at + point(px(8.), px(0.)));
    app.wait(1000);
    assert_eq!(app.active(), None);
    app.away();
    app.hover("bold");
    app.wait(610);
    assert_eq!(app.active().as_deref(), Some("bold"));
}

#[gpui::test]
fn a_press_or_an_early_close_cancels_the_pending_open(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(300);
    let at = app.center("bold");
    app.cx
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    app.wait(1000);
    assert_eq!(app.active(), None);
    app.cx
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    app.away();
    app.hover("italic");
    app.wait(300);
    let tip = app.tip();
    app.cx
        .update(|window, cx| tip.close(leno_gpui::Reason::Imperative, window, cx));
    app.wait(1000);
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn keyboard_focus_opens_at_once_and_follows_focus(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.key("tab");
    assert_eq!(app.active().as_deref(), Some("bold"));
    app.key("tab");
    assert_eq!(app.active().as_deref(), Some("italic"));
    app.key("enter");
    assert_eq!((app.active(), app.presses()), (None, 1));
    assert!(app.focused(1));
    app.key("tab");
    app.key("shift-tab");
    assert_eq!(app.active().as_deref(), Some("italic"));
    app.key("escape");
    assert_eq!(app.active(), None);
    assert!(app.focused(1), "Escape leaves focus alone");
}

#[gpui::test]
fn a_pointer_press_focuses_without_opening(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let at = app.center("bold");
    app.cx.simulate_click(at, Modifiers::default());
    assert!(app.focused(0));
    app.wait(1000);
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn escape_closes_only_the_hint_inside_a_dialog(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let dialog = app.view.read_with(app.cx, |this, _| this.dialog.clone());
    for _ in 0..3 {
        app.key("tab");
    }
    app.key("enter");
    assert!(dialog.is_open());
    assert_eq!(app.active().as_deref(), Some("save"), "focus arrived");
    let bubble = app.cx.debug_bounds("bubble").unwrap();
    let panel = app.cx.debug_bounds("panel").unwrap();
    assert!(panel.contains(&bubble.center()));
    app.key("escape");
    assert_eq!(app.active(), None);
    assert!(dialog.is_open() && app.focused(2));

    // Hovering while focus is elsewhere behaves the same.
    app.hover("save");
    app.wait(610);
    assert_eq!(app.active().as_deref(), Some("save"));
    app.key("escape");
    assert_eq!(app.active(), None);
    assert!(dialog.is_open());
    app.key("escape");
    assert!(!dialog.is_open());
}

#[gpui::test]
fn losing_the_window_closes_an_open_hint_and_cancels_a_pending_one(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(610);
    assert!(app.tip().is_open());
    app.cx.deactivate_window();
    app.cx.run_until_parked();
    assert_eq!(app.active(), None);

    app.cx.update(|window, _| window.activate_window());
    app.cx.run_until_parked();
    app.away();
    app.wait(500);
    app.hover("bold");
    app.wait(300);
    app.cx.deactivate_window();
    app.wait(1000);
    assert_eq!(app.active(), None);

    app.cx.update(|window, _| window.activate_window());
    app.cx.run_until_parked();
    app.key("tab");
    assert_eq!(app.active().as_deref(), Some("bold"));
    app.cx.deactivate_window();
    app.cx.run_until_parked();
    assert_eq!(app.active(), None);
    app.cx.update(|window, _| window.activate_window());
    app.cx.run_until_parked();
    assert_eq!(app.active(), None, "returning does not reopen it");
}

#[gpui::test]
fn removing_the_trigger_leaves_nothing_open_or_pending(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    for wait in [610, 300] {
        app.hover("bold");
        app.wait(wait);
        assert_eq!(app.tip().is_open(), wait > 600);
        app.set(|this| this.removed = true);
        assert!(!app.tip().is_open());
        app.wait(1000);
        assert!(!app.tip().is_open());
        app.set(|this| this.removed = false);
        app.away();
        app.wait(500);
    }
    app.key("tab");
    assert!(app.tip().is_open());
    app.set(|this| this.removed = true);
    assert!(!app.tip().is_open());
}

#[gpui::test]
fn a_disabled_control_explains_itself_on_hover_and_drops_a_focus_hint(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.key("tab");
    assert!(app.tip().is_open());
    app.set(|this| this.disabled = true);
    assert!(!app.tip().is_open());
    app.wait(500);
    app.hover("bold");
    app.wait(610);
    assert_eq!(app.active().as_deref(), Some("bold"));
    app.away();
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn moving_the_trigger_from_under_the_pointer_closes_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(610);
    assert!(app.tip().is_open());
    app.set(|this| this.shifted = true);
    app.wait(50);
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn touch_never_opens_it(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let position = app.center("bold");
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        app.cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position,
            predicted_position: None,
            force: None,
        });
    }
    assert_eq!(app.presses(), 1);
    app.wait(1000);
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn the_bubble_is_hoverable_across_the_gap_and_passes_presses_below(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.hover("bold");
    app.wait(610);
    let trigger = app.cx.debug_bounds("bold").unwrap();
    let bubble = app.cx.debug_bounds("bubble").unwrap();
    app.move_to(point(trigger.center().x, trigger.top() - px(2.)));
    app.wait(20);
    app.move_to(bubble.center());
    app.wait(1000);
    assert_eq!(app.active().as_deref(), Some("bold"));

    // The bubble overlaps the next trigger's column but not the trigger.
    app.cx.simulate_click(bubble.center(), Modifiers::default());
    let under = app.view.read_with(app.cx, |this, _| this.under);
    assert_eq!((app.active(), under), (None, 1));

    app.away();
    app.wait(500);
    app.hover("bold");
    app.wait(610);
    app.move_to(bubble.center());
    app.wait(100);
    assert!(app.tip().is_open());
    app.away();
    assert_eq!(app.active(), None);
}

#[gpui::test]
fn it_fades_unless_the_change_is_instant_or_motion_is_reduced(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.set(|this| this.fade = 0.1);
    app.hover("bold");
    app.wait(610);
    assert!(app.cx.debug_bounds("bubble").is_some());
    app.wait(200);
    app.cx.update(Window::simulate_next_frame);
    app.cx.run_until_parked();
    app.away();
    assert!(!app.tip().is_open());
    assert!(
        app.cx.debug_bounds("bubble").is_some(),
        "an unhurried close fades out"
    );
    app.wait(200);
    app.cx.update(Window::simulate_next_frame);
    app.cx.run_until_parked();
    assert!(app.cx.debug_bounds("bubble").is_none());

    app.wait(500);
    app.hover("bold");
    app.wait(610);
    app.key("escape");
    assert!(app.cx.debug_bounds("bubble").is_none(), "Escape is instant");

    app.away();
    app.wait(500);
    app.cx.update(|_, cx| cx.set_reduce_motion(true));
    app.hover("bold");
    app.wait(610);
    app.away();
    assert!(app.cx.debug_bounds("bubble").is_none());
}

/// Every layout a control may bring keeps its bounds once wrapped.
struct Shapes {
    tip: Option<Tooltip>,
    column: bool,
}

const SHAPES: [&str; 9] = [
    "fixed", "grow", "full", "margin", "text", "capped", "end", "pinned", "clipped",
];

fn shape(name: &'static str) -> Stateful<Div> {
    let el = div().id(name).debug_selector(|| name.into());
    match name {
        "fixed" => el.w(px(40.)).h(px(20.)),
        "grow" => el.flex_1().min_w(px(0.)).child("grow"),
        "full" => el.w_full().h(px(12.)),
        "margin" => el.m(px(6.)).p(px(3.)).child("margin"),
        "capped" => el.max_w(px(30.)).child("a label that wraps when capped"),
        "end" => el.self_end().h(px(10.)).w(px(10.)),
        "pinned" => el.absolute().top(px(7.)).right(px(9.)).size(px(11.)),
        "clipped" => el
            .overflow_hidden()
            .child("clipped to the room that is left"),
        _ => el.flex_none().child(name),
    }
}

impl Render for Shapes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().relative().flex().w(px(360.)).h(px(300.));
        if self.column {
            root = root.flex_col();
        }
        for name in SHAPES {
            let control = shape(name);
            root = match &self.tip {
                Some(tip) => root.child(tip.render(
                    name,
                    control,
                    |_| Surface::new(div().id("bubble").size(px(10.))),
                    window,
                    cx,
                )),
                None => root.child(control),
            };
        }
        root
    }
}

#[gpui::test]
fn wrapping_keeps_the_controls_layout(cx: &mut TestAppContext) {
    for column in [false, true] {
        let measure = |wrapped: bool, cx: &mut TestAppContext| {
            let (_, cx) = cx.add_window_view(|_, cx| Shapes {
                tip: wrapped.then(|| Tooltip::new("tip", cx)),
                column,
            });
            SHAPES.map(|name| cx.debug_bounds(name).unwrap())
        };
        let plain = measure(false, cx);
        let wrapped = measure(true, cx);
        for ((name, plain), wrapped) in SHAPES.iter().zip(plain).zip(wrapped) {
            assert_eq!(plain, wrapped, "{name} column={column}");
        }
    }
}
