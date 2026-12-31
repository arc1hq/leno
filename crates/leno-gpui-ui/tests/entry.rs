#![cfg(test)]
//! PasswordInput, NumberInput and OtpInput.

use std::time::Duration;

use gpui::{
    Bounds, Context, Entity, EntityInputHandler, Focusable, Modifiers, MouseButton, Pixels, Point,
    Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Editor, NumberInput, OtpInput, PasswordInput,
    number_input::{self, Number},
    otp_input, theme,
};

#[derive(Clone, Copy, Default)]
struct State {
    disabled: bool,
    read_only: bool,
    invalid: bool,
}

struct Page {
    secret: Entity<Editor>,
    count: Entity<number_input::Model>,
    code: Entity<otp_input::Model>,
    number: Number,
    state: State,
    masked: bool,
    shown: bool,
    log: Vec<String>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(false).with_motion_scale(0.);
        let state = self.state;
        let error = if state.invalid { "Not right" } else { "" };
        let shown = cx.listener(|page, shown: &bool, _, cx| {
            page.shown = *shown;
            cx.notify();
        });
        let secret = PasswordInput::new("secret", "Password")
            .disabled(state.disabled)
            .read_only(state.read_only)
            .error(error)
            .build(t, &self.secret, self.shown, shown, window, cx);
        let count = NumberInput::new("count", "Count")
            .number(self.number)
            .disabled(state.disabled)
            .read_only(state.read_only)
            .error(error)
            .build(t, &self.count, window, cx);
        let code = OtpInput::new("code", "Code")
            .split(3)
            .masked(self.masked)
            .disabled(state.disabled)
            .error(error)
            .build(t, &self.code, window, cx);
        let rows = [secret, count, code];
        div()
            .p(px(20.))
            .w(px(340.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(rows)
    }
}

struct App<'a> {
    page: Entity<Page>,
    secret: Entity<Editor>,
    count: Entity<number_input::Model>,
    code: Entity<otp_input::Model>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (page, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let count = cx.new(|cx| number_input::Model::new(Some(5.), window, cx));
            cx.subscribe(&count, |page: &mut Page, count, event, cx| {
                let value = count.read(cx).value();
                page.log.push(format!("{event:?} {value:?}"));
                cx.notify();
            })
            .detach();
            let code = cx.new(|cx| otp_input::Model::new(window, cx));
            cx.subscribe(&code, |page: &mut Page, code, event, cx| {
                let value = code.read(cx).value();
                page.log.push(format!("{event:?} {value}"));
                cx.notify();
            })
            .detach();
            Page {
                secret: cx.new(|cx| Editor::new("hunter2", window, cx)),
                count,
                code,
                number: Number::new().range(0., 10.),
                state: State::default(),
                masked: false,
                shown: false,
                log: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        let (secret, count, code) = page.read_with(cx, |page, _| {
            (page.secret.clone(), page.count.clone(), page.code.clone())
        });
        Self {
            page,
            secret,
            count,
            code,
            cx,
        }
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn focus<T: Focusable>(&mut self, target: &Entity<T>) {
        self.cx
            .update(|window, cx| target.focus_handle(cx).focus(window, cx));
        self.cx.run_until_parked();
    }

    fn focused<T: Focusable>(&mut self, target: &Entity<T>) -> bool {
        self.cx
            .update(|window, cx| target.focus_handle(cx).is_focused(window))
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn press(&mut self, key: &'static str) -> Point<Pixels> {
        let at = self.rect(key).center();
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
        at
    }

    fn click(&mut self, key: &'static str) {
        let at = self.press(key);
        self.release(at);
    }

    fn release(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn wait(&mut self, ms: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.cx.run_until_parked();
    }

    fn log(&mut self) -> Vec<String> {
        self.page
            .update(self.cx, |page, _| std::mem::take(&mut page.log))
    }

    fn value(&mut self) -> Option<f64> {
        self.count.read_with(self.cx, |m, _| m.value())
    }

    fn shown(&mut self) -> String {
        self.count
            .read_with(self.cx, |m, cx| m.editor().read(cx).text().to_owned())
    }

    fn typed(&mut self) -> String {
        self.code.read_with(self.cx, |m, _| m.value())
    }

    fn active(&mut self) -> Option<usize> {
        let code = self.code.clone();
        self.cx.update(|window, cx| {
            let slots = code.read(cx).slots(window);
            slots.iter().position(|slot| slot.active)
        })
    }

    fn tree(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx.run_until_parked();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json().unwrap_or_default())
    }
}

#[gpui::test]
fn showing_a_password_keeps_focus_and_the_caret(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.secret.clone());
    app.keys("home right right");
    app.click("secret-reveal");
    assert!(app.page.read_with(app.cx, |page, _| page.shown));
    assert!(app.focused(&app.secret.clone()));
    app.write("X");
    app.click("secret-reveal");
    app.write("Y");
    let text = app.secret.read_with(app.cx, |e, _| e.text().to_owned());
    assert_eq!(text, "huXYnter2");
    let tree = app.tree();
    assert!(tree.contains("PasswordInput") && tree.contains("Show password"));
    assert!(!tree.contains("huXY"), "the password reached the tree");
}

#[gpui::test]
fn a_disabled_password_stays_hidden(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.set(|page| {
        page.shown = true;
        page.state.disabled = true;
    });
    assert!(app.cx.debug_bounds("secret-reveal").is_none());
    assert!(!app.tree().contains("hunter2"));
}

#[gpui::test]
fn arrows_step_a_number_within_its_limits(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.count.clone());
    app.keys("up up down");
    assert_eq!(app.value(), Some(6.));
    app.keys("shift-up");
    assert_eq!(app.value(), Some(10.));
    app.log();
    app.keys("up");
    assert!(app.log().is_empty(), "a step past the limit reported");
    app.keys("pagedown");
    assert_eq!((app.value(), app.shown().as_str()), (Some(0.), "0"));
    let tree = app.tree();
    for part in [
        "SpinButton",
        "max_numeric_value",
        "numeric_value_step",
        "Increase Count",
    ] {
        assert!(tree.contains(part), "{part}");
    }
    app.set(|page| page.state.read_only = true);
    app.keys("up");
    app.click("count-increase");
    assert_eq!(app.value(), Some(0.));
}

#[gpui::test]
fn number_text_settles_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.count.clone());
    app.keys("cmd-a ctrl-a");
    app.keys("end backspace");
    app.write("4x2");
    assert_eq!(app.shown(), "42", "letters are refused");
    assert!(app.log().is_empty(), "typing does not report");
    app.keys("enter");
    assert_eq!(app.log(), ["Change Some(10.0)", "Submit Some(10.0)"]);
    assert_eq!(app.shown(), "10");
    app.keys("backspace backspace");
    app.focus(&app.code.clone());
    assert_eq!(app.log(), ["Change None"]);
    app.focus(&app.count.clone());
    app.write("-");
    app.focus(&app.code.clone());
    assert_eq!(app.shown(), "", "a lone sign is not a number");
    assert_eq!(app.log(), [""; 0]);
}

#[gpui::test]
fn a_held_button_repeats_and_stops_at_the_limit(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let at = app.press("count-increase");
    assert_eq!(app.value(), Some(6.));
    assert!(!app.focused(&app.count.clone()));
    app.wait(490);
    assert_eq!(app.value(), Some(6.));
    app.wait(20);
    assert_eq!(app.value(), Some(7.));
    app.wait(60);
    assert_eq!(app.value(), Some(8.));
    for _ in 0..20 {
        app.wait(60);
    }
    assert_eq!(app.value(), Some(10.));
    app.release(at);
    let at = app.press("count-decrease");
    app.release(at + point(px(0.), px(90.)));
    app.wait(2000);
    assert_eq!(app.value(), Some(9.), "a release elsewhere ends the press");
    app.press("count-decrease");
    app.set(|page| page.state.disabled = true);
    app.wait(2000);
    assert_eq!(app.value(), Some(8.), "disabling ends the press");
}

#[gpui::test]
fn tab_visits_each_field_and_skips_the_step_buttons(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.secret.clone());
    let mut stops = Vec::new();
    for _ in 0..4 {
        app.cx.update(Window::focus_next);
        app.cx.run_until_parked();
        stops.push([
            app.focused(&app.secret.clone()),
            app.focused(&app.count.clone()),
            app.focused(&app.code.clone()),
        ]);
    }
    // The button that shows the password comes after its text.
    assert_eq!(
        stops,
        [
            [false; 3],
            [false, true, false],
            [false, false, true],
            [true, false, false],
        ]
    );
}

#[gpui::test]
fn a_code_fills_moves_and_completes(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.click("code-slot-4");
    assert_eq!(app.active(), Some(0), "a press lands on the first gap");
    app.write("12a3");
    assert_eq!((app.typed().as_str(), app.active()), ("123", Some(3)));
    app.keys("backspace");
    assert_eq!((app.typed().as_str(), app.active()), ("12", Some(2)));
    app.write("3456");
    let log = app.log();
    assert_eq!(log.iter().filter(|e| e.starts_with("Complete")).count(), 1);
    assert_eq!(log.last().map(String::as_str), Some("Complete 123456"));
    app.keys("home right");
    app.write("9");
    assert_eq!((app.typed().as_str(), app.active()), ("193456", Some(2)));
    app.click("code-slot-5");
    assert_eq!(app.active(), Some(5));
    app.log();
    app.keys("enter");
    assert_eq!(app.log(), ["Submit 193456"]);
}

#[gpui::test]
fn a_pasted_code_drops_what_does_not_fit(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.code.clone());
    app.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("Code: 987-654 321".into()));
    app.keys("secondary-v");
    assert_eq!(app.typed(), "987654");
    app.keys("secondary-c");
    let copied = |app: &mut App<'_>| {
        let item = app.cx.read_from_clipboard();
        item.and_then(|item| item.text()).unwrap_or_default()
    };
    assert_eq!(copied(&mut app), "987654");
    app.cx
        .write_to_clipboard(gpui::ClipboardItem::new_string("other".into()));
    app.set(|page| page.masked = true);
    app.keys("secondary-c");
    assert_eq!(copied(&mut app), "other", "a masked code was copied");
    assert!(
        !app.tree().contains("987654"),
        "a masked code reached the tree"
    );
}

#[gpui::test]
fn autofill_and_composition_reach_the_code(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.code.clone());
    app.code.update_in(app.cx, |code, window, cx| {
        code.replace_and_mark_text_in_range(None, "1", None, window, cx);
    });
    assert_eq!(app.typed(), "", "text in progress is not in the code");
    app.code.update_in(app.cx, |code, window, cx| {
        code.replace_text_in_range(None, "123456", window, cx);
    });
    app.cx.run_until_parked();
    assert_eq!(app.typed(), "123456");
}

#[gpui::test]
fn fields_keep_their_size_in_every_state(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    let parts = ["secret-field", "count-field", "code-slot-0"];
    let before = parts.map(|part| app.rect(part).size);
    assert_eq!(
        before,
        [
            size(px(300.), px(32.)),
            size(px(300.), px(32.)),
            app.rect("code-slot-5").size,
        ]
    );
    app.set(|page| page.state.invalid = true);
    assert_eq!(parts.map(|part| app.rect(part).size), before);
    app.set(|page| page.state.disabled = true);
    assert_eq!(parts.map(|part| app.rect(part).size), before);
    app.click("code-slot-0");
    app.write("1");
    assert_eq!(app.typed(), "");
    let gap = app.rect("code-slot-1").left() - app.rect("code-slot-0").right();
    let split = app.rect("code-slot-3").left() - app.rect("code-slot-2").right();
    assert!(split > gap, "no dash between the groups");
}

#[gpui::test]
fn new_limits_keep_the_text_in_progress(cx: &mut TestAppContext) {
    let mut app = App::new(cx);
    app.focus(&app.count.clone());
    app.keys("end");
    app.write("3");
    assert_eq!(app.shown(), "53");
    app.set(|page| page.number = Number::new().range(0., 100.));
    assert_eq!(app.shown(), "53");
    app.keys("enter");
    assert_eq!(app.value(), Some(53.));
    app.set(|page| page.number = Number::new().range(0., 100.).decimals(1));
    assert_eq!(app.shown(), "53.0", "a settled value takes the format");
}
