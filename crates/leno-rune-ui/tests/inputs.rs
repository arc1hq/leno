use leno_rune_ui::{
    NumberInput, OtpInput, PasswordInput,
    number_input::{self, Number},
    otp_input::{self, Event},
    theme,
};
use rune::{Color, Cx, El, Env, Key, Runtime, TextEdit, TouchPhase, col};

const GUESTS: Number = Number::new().range(1.0, 12.0);

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one switch of a test"
)]
struct App {
    password: TextEdit,
    shown: bool,
    guests: number_input::Model,
    changes: Vec<Option<f64>>,
    code: otp_input::Model,
    complete: Vec<String>,
    masked: bool,
    error: &'static str,
    disabled: bool,
    restyled: bool,
}

const COLORS: [u32; 3] = [0x01_02_03, 0x11_12_13, 0x21_22_23];

fn view(s: &App, _: &mut Cx<App>) -> El {
    let t = theme(false);
    let [first, second, third] = COLORS.map(|color| {
        let restyled = s.restyled;
        move |part: El| {
            if restyled {
                part.fill(Color::srgb(color))
            } else {
                part
            }
        }
    });
    let password = PasswordInput::new("password", "Password")
        .description("Use at least 12 characters.")
        .style_box(&first)
        .disabled(s.disabled)
        .build(
            t,
            &s.password,
            s.shown,
            |s: &mut App| &mut s.password,
            |_, _, _| {},
            |s, shown, _| s.shown = shown,
        );
    let guests = NumberInput::new("guests", "Guests")
        .number(GUESTS)
        .style_box(&second)
        .disabled(s.disabled)
        .build(
            t,
            &s.guests,
            |s: &mut App| &mut s.guests,
            |s, event, _| {
                if let number_input::Event::Change(value) = event {
                    s.changes.push(value);
                }
            },
        );
    let code = OtpInput::new("code", "Code")
        .split(3)
        .masked(s.masked)
        .error(s.error)
        .style_slot(&third)
        .disabled(s.disabled)
        .build(
            t,
            &s.code,
            |s: &mut App| &mut s.code,
            |s, event, _| {
                if let Event::Complete(code) = event {
                    s.complete.push(code);
                }
            },
        );
    col()
        .w_full()
        .max_w(300.0)
        .padding(20.0)
        .child(password)
        .child(guests)
        .child(code)
}

type Rt = Runtime<App>;

fn app() -> App {
    App {
        password: TextEdit::new("tulip-harbor-42").secure(),
        shown: false,
        guests: number_input::Model::new(Some(2.0), GUESTS),
        changes: Vec::new(),
        code: otp_input::Model::default(),
        complete: Vec::new(),
        masked: false,
        error: "",
        disabled: false,
        restyled: false,
    }
}

fn runtime(app: App) -> Rt {
    let mut rt = Runtime::new(app, view, (340.0, 400.0), Env::default());
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Rt, key: Key) {
    rt.key(key.into());
    rt.frame(0.0);
}

fn focus(rt: &mut Rt, target: &'static str) {
    rt.update(move |_, tx| tx.focus(target, true));
    rt.frame(0.0);
}

/// Everything assistive technology can read, as one string.
fn spoken(rt: &Rt) -> String {
    format!("{:?}", rt.accessibility_tree())
}

#[test]
fn the_reveal_button_keeps_the_caret_and_never_leaks_the_password() {
    let mut rt = runtime(app());
    focus(&mut rt, "password");
    rt.state.password.set_caret(5);
    assert!(!spoken(&rt).contains("tulip"));
    rt.click("password-reveal");
    rt.frame(0.0);
    assert!(rt.state.shown);
    assert!(rt.find_by_role("button", "Hide password").is_ok());
    assert_eq!(rt.presented_focus_key(), Some("password"));
    assert_eq!(rt.state.password.range(), (5, 5));
    assert!(!spoken(&rt).contains("tulip"), "shown on screen only");
    key(&mut rt, Key::Text("s".into()));
    assert_eq!(rt.state.password.text, "tulips-harbor-42");
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    assert!(rt.find_by_role("button", "Show password").is_ok());
    rt.click("password-reveal");
    rt.frame(0.0);
    assert!(rt.state.shown, "a disabled button does nothing");
}

#[test]
fn a_number_steps_reports_its_limits_and_skips_its_buttons_in_the_tab_order() {
    let mut rt = runtime(app());
    let field = rt.find_by_role("spinbutton", "Guests").unwrap();
    assert_eq!(field.key.as_deref(), Some("guests"));
    let tree = rt.accessibility_tree();
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("guests"))
        .unwrap();
    assert_eq!(node.numeric_value(), Some(2.0));
    assert_eq!(node.min_numeric_value(), Some(1.0));
    assert_eq!(node.max_numeric_value(), Some(12.0));
    assert_eq!(node.numeric_value_step(), Some(1.0));
    focus(&mut rt, "guests");
    rt.click("guests-increase");
    rt.frame(0.0);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.changes, [Some(3.0), Some(2.0), Some(1.0)]);
    assert!(
        rt.find_by_role("button", "Decrease Guests")
            .unwrap()
            .disabled
    );
    assert!(
        !rt.find_by_role("button", "Increase Guests")
            .unwrap()
            .disabled
    );
    assert_eq!(rt.presented_focus_key(), Some("guests"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("code"));
}

#[test]
fn a_code_is_one_field_and_a_press_goes_to_its_slot() {
    let mut rt = runtime(app());
    assert_eq!(rt.find_all_by_role("textbox", "Code").len(), 1);
    let [x, y, _, h] = rt.presented("code").unwrap().0;
    let slot = theme(false).sizes().slot;
    let press = |rt: &mut Rt, at: f32| {
        let at = (x + at, y + h / 2.0);
        rt.pointer_move(at.0, at.1);
        rt.pointer_down(at.0, at.1);
        rt.pointer_up(at.0, at.1);
        rt.frame(0.0);
    };
    press(&mut rt, 4.0 * slot.size);
    rt.paste("12-34");
    rt.frame(0.0);
    assert_eq!(rt.state.code.value(), "1234");
    press(&mut rt, slot.size / 2.0);
    key(&mut rt, Key::Text("9".into()));
    assert_eq!(rt.state.code.value(), "9234");
    rt.paste("456789");
    rt.frame(0.0);
    assert_eq!(rt.state.code.value().len(), 6);
    assert_eq!(rt.state.complete.len(), 1);
}

#[test]
fn slots_shrink_to_a_narrow_field_and_presses_still_find_them() {
    let mut rt = Runtime::new(app(), view, (200.0, 400.0), Env::default());
    rt.state.code.set("123456");
    rt.frame(0.0);
    let [x, y, w, h] = rt.presented("code").unwrap().0;
    assert!(x + w <= 200.0, "{x} {w}");
    let pitch = w / 6.0;
    for (at, typed) in [(4.5, "123496"), (0.5, "923496")] {
        rt.pointer_move(x + at * pitch, y + h / 2.0);
        rt.pointer_down(x + at * pitch, y + h / 2.0);
        rt.pointer_up(x + at * pitch, y + h / 2.0);
        rt.frame(0.0);
        key(&mut rt, Key::Text("9".into()));
        assert_eq!(rt.state.code.value(), typed);
    }
}

#[test]
fn a_masked_code_stays_private_and_an_error_is_announced() {
    let mut rt = runtime(App {
        masked: true,
        error: "That code expired",
        ..app()
    });
    focus(&mut rt, "code");
    rt.paste("123456");
    rt.frame(0.0);
    assert!(!spoken(&rt).contains("123456"));
    let tree = rt.accessibility_tree();
    let code = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("code"));
    assert!(code.is_some_and(|(_, node)| node.invalid().is_some()));
    assert!(spoken(&rt).contains("That code expired"));
}

#[test]
fn disabled_fields_take_no_input_and_leave_the_tab_order() {
    let mut rt = runtime(App {
        disabled: true,
        ..app()
    });
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), None);
    for target in ["guests-increase", "guests", "code", "password"] {
        rt.click(target);
        rt.frame(0.0);
        rt.paste("1");
        rt.frame(0.0);
    }
    assert_eq!(rt.state.guests.value(), Some(2.0));
    assert_eq!(rt.state.code.value(), "");
    assert_eq!(rt.state.changes, []);
}

#[test]
fn input_part_hooks_reach_their_parts() {
    let rt = runtime(App {
        restyled: true,
        ..app()
    });
    let elements = rt.elements();
    let counts = COLORS.map(|color| {
        let filled = elements.iter().filter(|e| e.fill == Color::srgb(color));
        filled.count()
    });
    assert_eq!(counts, [1, 1, 6]);
}

#[test]
fn a_touch_in_the_focused_code_goes_to_its_slot() {
    let mut rt = runtime(app());
    rt.state.code.set("1234");
    focus(&mut rt, "code");
    let [x, y, _, h] = rt.presented("code").unwrap().0;
    let pitch = theme(false).sizes().slot.size;
    for (at, typed) in [(0.5, "9234"), (2.5, "9294")] {
        let (x, y) = (x + at * pitch, y + h / 2.0);
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        rt.frame(0.0);
        rt.touch(1, TouchPhase::Ended, x, y, 0.05);
        rt.frame(1.0);
        key(&mut rt, Key::Text("9".into()));
        assert_eq!(rt.state.code.value(), typed);
    }
}

#[test]
fn a_press_on_a_button_at_its_limit_leaves_the_text_alone() {
    let mut rt = runtime(app());
    rt.click("guests-decrease");
    rt.frame(0.0);
    assert_eq!(rt.state.changes, [Some(1.0)]);
    let (x, y) = rt.find("guests-decrease").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), None);
}

#[test]
fn a_touch_in_a_focused_code_is_left_to_the_editor_which_calls_the_keyboard() {
    for value in ["", "12"] {
        let mut rt = runtime(app());
        rt.state.code.set(value);
        focus(&mut rt, "code");
        let (x, y) = rt.find("code").unwrap();
        assert!(!claims(&mut rt, x, y), "{value:?}");
        key(&mut rt, Key::Text("9".into()));
        assert_eq!(rt.state.code.value(), format!("{value}9"));
        key(&mut rt, Key::Text("8".into()));
        assert_eq!(rt.state.code.value(), format!("{value}98"));
    }
}

/// Whether the field takes a tap away from its editor.
fn claims(rt: &mut Rt, x: f32, y: f32) -> bool {
    rt.events.clear();
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.frame(0.0);
    rt.touch(1, TouchPhase::Ended, x, y, 0.05);
    rt.frame(1.0);
    rt.events
        .iter()
        .any(|event| event.starts_with("input press"))
}
