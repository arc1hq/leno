use crate::support::{click, focused, node, press, rect};
use leno_rune_ui::{
    ButtonKind, Controls, Stepper,
    stepper::{Mark, Step},
    theme,
};
use rune::{Cx, Direction, El, Env, Key, Runtime, Tx, col, rune_a11y::Role};

#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct App {
    current: String,
    asked: Vec<String>,
    refuse: bool,
    free: bool,
    vertical: bool,
    rtl: bool,
    /// Steps that are disabled, failed and missing.
    off: &'static str,
    failed: &'static str,
    gone: &'static str,
    /// The last step has a long description.
    long: bool,
}

const STEPS: [(&str, &str); 4] = [
    ("cart", "Cart"),
    ("address", "Address"),
    ("payment", "Payment"),
    ("review", "Review"),
];

fn go(s: &mut App, key: &str, _: &mut Tx) {
    s.asked.push(key.into());
    if !s.refuse {
        s.current = key.into();
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let style = theme(false).with_motion_scale(0.0);
    let steps = STEPS.into_iter().filter(|(key, _)| *key != s.gone);
    let steps: Vec<_> = steps
        .map(|(key, title)| {
            let step = Step::new(key, title)
                .disabled(key == s.off)
                .mark(if key == s.failed {
                    Mark::Failed
                } else {
                    Mark::Auto
                });
            if key == "address" {
                step.description("Where it goes")
            } else if s.long && key == "review" {
                step.description("Read everything once more before you pay for it")
            } else {
                step
            }
        })
        .collect();
    let stepper = Stepper::new(style, "checkout", "Checkout", &steps).linear(!s.free);
    let stepper = if s.vertical {
        stepper.vertical()
    } else {
        stepper
    };
    let after = Controls::new(style);
    col()
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .w_full()
        .padding(20.0)
        .child(stepper.build(&s.current, go))
        .child(after.button("after", "After", ButtonKind::Ghost, |_: &mut App, _| {}))
}

fn runtime(change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        current: "address".into(),
        ..App::default()
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (900.0, 400.0), Env::default());
    rt.frame(0.0);
    rt
}

fn keys(rt: &mut Runtime<App>, keys: &[Key]) -> String {
    for key in keys {
        press(rt, key.clone());
    }
    focused(rt).replace("checkout-", "")
}

#[test]
fn presses_go_back_and_one_step_ahead() {
    let mut rt = runtime(|_| {});
    click(&mut rt, "checkout-review");
    click(&mut rt, "checkout-address");
    assert!(
        rt.state.asked.is_empty(),
        "one is too far and one is current"
    );
    click(&mut rt, "checkout-payment");
    assert_eq!(rt.state.current, "payment");
    click(&mut rt, "checkout-cart");
    click(&mut rt, "checkout-review");
    assert_eq!(rt.state.current, "cart");
    rt.update(|s, _| s.free = true);
    rt.frame(0.0);
    click(&mut rt, "checkout-review");
    assert_eq!(rt.state.current, "review");
}

#[test]
fn one_tab_stop_enters_at_the_current_step() {
    let mut rt = runtime(|s| s.refuse = true);
    assert_eq!(keys(&mut rt, &[Key::Tab]), "address");
    assert_eq!(keys(&mut rt, &[Key::Right]), "payment");
    assert_eq!(keys(&mut rt, &[Key::Enter, Key::Right]), "review");
    assert_eq!(
        keys(&mut rt, &[Key::Enter, Key::Right]),
        "review",
        "the ends stop"
    );
    assert_eq!(rt.state.asked, ["payment"], "a locked step does nothing");
    assert_eq!(keys(&mut rt, &[Key::Home, Key::Down]), "cart");
    assert_eq!(keys(&mut rt, &[Key::Tab]), "after");
}

#[test]
fn a_vertical_or_mirrored_stepper_moves_along_its_own_axis() {
    let mut rt = runtime(|s| s.vertical = true);
    assert_eq!(keys(&mut rt, &[Key::Tab, Key::Right]), "address");
    assert_eq!(keys(&mut rt, &[Key::Down]), "payment");
    let (cart, address) = (rect(&rt, "checkout-cart"), rect(&rt, "checkout-address"));
    assert!((cart[0] - address[0]).abs() < 0.1);
    assert!(cart[1] + cart[3] < address[1]);
    let mut rt = runtime(|s| s.rtl = true);
    assert!(rect(&rt, "checkout-cart")[0] > rect(&rt, "checkout-address")[0]);
    assert_eq!(keys(&mut rt, &[Key::Tab, Key::Home, Key::Left]), "address");
}

#[test]
fn focus_stays_in_the_steps_when_its_step_goes() {
    let mut rt = runtime(|s| s.refuse = true);
    keys(&mut rt, &[Key::Tab, Key::Right]);
    rt.update(|s, _| s.off = "payment");
    rt.frame(0.0);
    assert_ne!(keys(&mut rt, &[]), "");
    assert_ne!(keys(&mut rt, &[]), "after");
    assert_eq!(
        keys(&mut rt, &[Key::Home, Key::Right, Key::Right]),
        "review"
    );
    rt.update(|s, _| s.gone = "review");
    rt.frame(0.0);
    let held = keys(&mut rt, &[]);
    assert!(["cart", "address"].contains(&held.as_str()), "{held}");
}

#[test]
fn each_step_says_its_name_place_and_state() {
    let mut rt = runtime(|s| s.failed = "cart");
    let list = node(&rt, "checkout");
    assert_eq!((list.role(), list.label()), (Role::List, Some("Checkout")));
    for (key, name, state) in [
        ("cart", "Cart", "Failed"),
        ("address", "Address", "Where it goes. Current step"),
        ("payment", "Payment", "Not started"),
        ("review", "Review", "Not available yet"),
    ] {
        let step = node(&rt, &format!("checkout-{key}"));
        assert_eq!(step.role(), Role::Button);
        assert_eq!(step.label(), Some(name));
        assert_eq!(step.description(), Some(state));
        assert_eq!(step.aria_current().is_some(), key == "address");
    }
    rt.update(|s, _| s.off = "review");
    rt.frame(0.0);
    assert!(node(&rt, "checkout-review").is_disabled());
}

#[test]
fn steps_in_a_narrow_row_do_not_cover_each_other() {
    for (rtl, width) in [(false, 400.0), (true, 400.0), (false, 900.0)] {
        let mut rt = runtime(|s| (s.long, s.rtl) = (true, rtl));
        rt.set_viewport((width, 900.0), 1.0);
        rt.frame(0.0);
        let mut steps = STEPS.map(|(key, _)| rect(&rt, &format!("checkout-{key}")));
        if rtl {
            steps.reverse();
        }
        for pair in steps.windows(2) {
            assert!(pair[0][0] + pair[0][2] < pair[1][0], "{width} {pair:?}");
        }
        assert!(steps[3][0] + steps[3][2] <= width - 19.5, "{steps:?}");
    }
}

#[test]
fn each_step_is_as_tall_as_its_own_text() {
    let rt = runtime(|_| {});
    let (cart, address) = (rect(&rt, "checkout-cart"), rect(&rt, "checkout-address"));
    assert!(cart[3] < address[3] && (cart[1] - address[1]).abs() < 0.1);
}
