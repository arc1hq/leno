use std::time::Duration;

use gpui::{
    Bounds, Context, Focusable, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    ButtonKind, Controls, Panel, Popup, Theme, Toaster, theme,
    theme::TOAST,
    toast::{Direction, Kind, Toast, Toasts},
};

const LONG: &str = "The server did not answer in time. Your changes are kept on this \
    device and will be sent again once it is back.";

struct Fixture {
    toasts: Toasts,
    dialog: Popup,
    style: Theme,
    lift: f32,
    swipe: Vec<Direction>,
    words: Option<(&'static str, &'static str)>,
    acted: Vec<String>,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut toaster = Toaster::new(self.style)
            .lift(self.lift)
            .swipe(&self.swipe)
            .on_action(cx.listener(|this, id: &str, _, _| this.acted.push(id.to_owned())));
        if let Some((label, close)) = self.words {
            toaster = toaster.label(label).close_label(close);
        }
        let dialog = Panel::new(self.style, "Edit", "Details", "Change the name.", "Close").build(
            &self.dialog.clone(),
            window,
            cx,
        );
        let save = Controls::new(self.style)
            .button("save", "Save", ButtonKind::Primary, |_, _, _| {})
            .debug_selector(|| "save".into());
        div()
            .size_full()
            .p(px(8.))
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(save)
            .child(dialog)
            .child(toaster.build(&self.toasts, window, cx))
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    toasts: Toasts,
    dialog: Popup,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Fixture)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let dialog = Popup::dialog("edit", cx);
            dialog.trigger_focus().focus(window, cx);
            let mut fixture = Fixture {
                toasts: Toasts::new(cx),
                dialog,
                style: theme(false).with_motion_scale(0.),
                lift: 0.,
                swipe: vec![Direction::Down, Direction::Right],
                words: None,
                acted: Vec::new(),
            };
            change(&mut fixture);
            fixture
        });
        cx.simulate_resize(size(px(640.), px(480.)));
        cx.run_until_parked();
        let (toasts, dialog) =
            view.read_with(cx, |this, _| (this.toasts.clone(), this.dialog.clone()));
        Self {
            view,
            toasts,
            dialog,
            cx,
        }
    }

    fn add(&mut self, toast: Toast) {
        let toasts = self.toasts.clone();
        self.cx.update(|_, cx| toasts.add(toast, cx));
        self.cx.run_until_parked();
    }

    fn wait(&mut self, millis: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn click(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn key(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke {
                key: key.into(),
                ..Keystroke::default()
            },
        });
        self.cx.run_until_parked();
    }

    fn acted(&self) -> Vec<String> {
        self.view.read_with(self.cx, |this, _| this.acted.clone())
    }

    fn on_trigger(&mut self) -> bool {
        let focus = self.dialog.trigger_focus();
        self.cx.update(|window, _| focus.is_focused(window))
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

fn undo() -> Toast {
    Toast::new("Deleted").action("Undo").id("undo")
}

#[gpui::test]
fn the_action_reports_its_toast_and_leaves_it_open(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.add(undo());
    app.key("f6");
    app.key("tab");
    app.key("enter");
    assert_eq!(app.acted(), ["undo"]);
    app.click("toast-undo-action");
    assert_eq!(app.acted(), ["undo", "undo"]);
    assert!(app.toasts.is_open("undo"));
    app.click("toast-undo-close");
    assert!(!app.toasts.is_open("undo"));
}

#[gpui::test]
fn closing_from_the_keyboard_returns_focus_to_where_it_was(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.add(undo());
    assert!(app.on_trigger());
    app.key("f6");
    assert!(!app.on_trigger());
    app.key("tab");
    app.key("tab");
    app.key("space");
    assert!(!app.toasts.is_open("undo"));
    assert!(app.on_trigger());
}

#[gpui::test]
fn pressing_a_button_never_starts_a_swipe(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.add(undo().timeout(0.));
    for (key, open) in [("toast-undo-action", true), ("toast-undo", false)] {
        let from = app.rect(key).center();
        app.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for x in [20., 50., 80.] {
            app.wait(50);
            app.cx.simulate_mouse_move(
                from + point(px(x), px(0.)),
                MouseButton::Left,
                Modifiers::default(),
            );
        }
        app.cx.simulate_mouse_up(
            from + point(px(80.), px(0.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        app.cx.run_until_parked();
        assert_eq!(app.toasts.is_open("undo"), open, "{key}");
    }
}

#[gpui::test]
fn the_card_hugs_the_corner_and_grows_with_its_text(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.lift = 30.);
    app.add(Toast::new("Saved").id("undo"));
    let short = app.rect("toast-undo");
    assert_eq!(short.right(), px(640. - TOAST.inset));
    assert_eq!(short.bottom(), px(480. - TOAST.inset - 30.));
    assert_eq!(short.size.width, px(TOAST.width));
    app.add(Toast::new("Offline").description(LONG).id("undo"));
    let tall = app.rect("toast-undo");
    assert_eq!(tall.bottom(), short.bottom());
    let lines = TOAST.description.line_height * 2.;
    assert!(
        tall.size.height >= short.size.height + px(lines - 10.),
        "{tall:?}"
    );
    let close = app.rect("toast-undo-close");
    assert!((close.center().y - tall.center().y).abs() <= px(1.));
}

#[gpui::test]
fn every_kind_draws_and_loading_settles_into_an_outcome(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |this| this.style = theme(true));
    for kind in [Kind::Plain, Kind::Success, Kind::Error] {
        app.add(Toast::new("Upload").kind(kind).id("undo"));
    }
    let toasts = app.toasts.clone();
    app.cx
        .update(|_, cx| toasts.loading(Toast::new("Uploading").id("undo"), cx));
    app.wait(30_000);
    assert!(app.toasts.is_open("undo"));
    app.cx.update(|_, cx| {
        toasts.settle("undo", Toast::new("Uploaded").kind(Kind::Success), cx);
    });
    app.cx.run_until_parked();
    assert!(app.heard().contains("\"label\":\"Uploaded\""));
    app.wait(5010);
    assert!(!app.toasts.is_open("undo"));
}

#[gpui::test]
fn names_can_be_translated(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.add(undo());
    let heard = app.heard();
    assert!(heard.contains("\"label\":\"Notifications\""), "{heard}");
    assert!(heard.contains("\"label\":\"Close\""), "{heard}");
    let mut app = App::new(cx, |this| this.words = Some(("Avisos", "Cerrar")));
    app.add(undo());
    let heard = app.heard();
    assert!(heard.contains("\"label\":\"Avisos\""), "{heard}");
    assert!(heard.contains("\"label\":\"Cerrar\""), "{heard}");
    assert!(!heard.contains("\"label\":\"Notifications\""), "{heard}");
}

#[gpui::test]
fn the_stack_stays_usable_above_an_open_dialog(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    let dialog = app.dialog.clone();
    app.cx.update(|window, cx| dialog.open(window, cx));
    app.cx.run_until_parked();
    app.add(undo());
    app.click("toast-undo-action");
    assert_eq!(app.acted(), ["undo"]);
    assert!(app.dialog.is_open(), "the press is not outside the dialog");
    app.key("f6");
    app.key("escape");
    assert!(!app.toasts.is_open("undo"));
    assert!(app.dialog.is_open());
    app.key("escape");
    assert!(!app.dialog.is_open());
}

#[gpui::test]
fn motion_scale_and_reduced_motion_place_a_toast_at_once(cx: &mut TestAppContext) {
    for (scale, reduce, moves) in [(1., false, true), (0., false, false), (1., true, false)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let mut app = App::new(cx, |this| {
            this.style = theme(false).with_motion_scale(scale);
        });
        app.add(undo());
        let resting = app.rect("toast-undo").bottom() == px(480. - TOAST.inset);
        assert_eq!(resting, !moves, "{scale} {reduce}");
    }
}

#[gpui::test]
fn the_window_keeps_working_beside_the_stack(cx: &mut TestAppContext) {
    let mut app = App::new(cx, |_| {});
    app.add(undo());
    app.click("save");
    let toasts = app.toasts.clone();
    let inside = app
        .cx
        .update(|window, cx| toasts.focus_handle(cx).contains_focused(window, cx));
    assert!(!inside && !app.on_trigger());
}
