use super::*;
use crate::{alert_dialog, dialog, popover};
use rune::{Cx, Env, Key, KeyEvent, Runtime, TouchPhase, col, el};

fn bind(state: &mut Popup) -> &mut Popup {
    state
}

fn view(popup: &Popup, _: &mut Cx<Popup>) -> El {
    let trigger = el().size(96.0, 32.0).focusable(true).label("Details");
    let mut root = col()
        .size(400.0, 320.0)
        .padding(50.0)
        .child(popup.trigger(trigger, bind))
        .child(
            el().key("other")
                .size(48.0, 30.0)
                .absolute(340.0, 8.0)
                .focusable(true),
        );
    if popup.is_open() {
        let close = el().size(64.0, 28.0).label("Close");
        let panel = col()
            .size(140.0, 94.0)
            .label("Details")
            .child(popup.close_button(close, bind));
        root = root.child(popup.surface(panel, bind));
    }
    crate::overlay::root(root)
}

fn runtime(state: Popup) -> Runtime<Popup> {
    let mut rt = Runtime::new(state, view, (400.0, 320.0), Env::default());
    rt.poll = Some(|state, _, tx| state.poll(tx));
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<Popup>, key: Key) {
    rt.key(KeyEvent::from(key));
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<Popup>, id: &str) {
    let (x, y) = rt.find(id).unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn tap(rt: &mut Runtime<Popup>, id: &str) {
    let (x, y) = rt.find(id).unwrap();
    let now = rt.clock();
    rt.touch(1, TouchPhase::Started, x, y, now);
    rt.touch(1, TouchPhase::Ended, x, y, now + 0.05);
    rt.frame(1.0);
}

#[test]
fn popover_trigger_toggles_and_dismisses_on_an_outside_press() {
    let mut rt = runtime(popover::new("p").placement(Side::Bottom, Align::Start, 4.0));
    click(&mut rt, "p-trigger");
    let panel = rt.find("p").unwrap();
    assert!(panel.1 > rt.find("p-trigger").unwrap().1);
    click(&mut rt, "p-trigger");
    assert!(!rt.state.is_open());
    click(&mut rt, "p-trigger");
    click(&mut rt, "other");
    assert!(!rt.state.is_open());
    assert_eq!(rt.state.reason(), Reason::OutsidePress);
}

#[test]
fn a_second_press_on_the_trigger_closes_wherever_the_popover_hangs() {
    let place = |popup: Popup| popup.placement(Side::Bottom, Align::Start, 4.0);
    for anchored in [false, true] {
        for touch in [false, true] {
            let popup = place(popover::new("p"));
            let mut rt = runtime(if anchored {
                popup.anchored_to("other")
            } else {
                popup
            });
            for open in [true, false, true] {
                if touch {
                    tap(&mut rt, "p-trigger");
                } else {
                    click(&mut rt, "p-trigger");
                }
                assert_eq!(
                    rt.state.is_open(),
                    open,
                    "anchored {anchored}, touch {touch}, {:?}",
                    rt.state.reason()
                );
            }
        }
    }
}

#[test]
fn keyboard_focus_returns_to_trigger_after_escape_and_close() {
    for popup in [popover::new("p"), dialog::new("p"), alert_dialog::new("p")] {
        let mut rt = runtime(popup.initial_focus("p-close"));
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Enter);
        assert!(rt.state.is_open());
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.reason(), Reason::EscapeKey);
        assert!(!rt.state.is_open());
        key(&mut rt, Key::Enter);
        assert!(rt.state.is_open());
        key(&mut rt, Key::Enter);
        assert!(!rt.state.is_open());
        assert_eq!(rt.state.reason(), Reason::ClosePress);
    }
}

#[test]
fn alert_requires_an_explicit_choice_but_a_dialog_allows_outside_dismissal() {
    let mut rt = runtime(alert_dialog::new("p"));
    click(&mut rt, "p-trigger");
    click(&mut rt, "other");
    assert!(rt.state.is_open());
    click(&mut rt, "p-close");
    assert!(!rt.state.is_open());
    let mut rt = runtime(dialog::new("p"));
    click(&mut rt, "p-trigger");
    click(&mut rt, "other");
    assert_eq!(rt.state.reason(), Reason::OutsidePress);
    assert!(!rt.state.is_open());
}

#[test]
fn disabling_dismissal_does_not_disable_the_close_button() {
    let mut dialog = dialog::new("p");
    dialog.set_dismissible(false);
    let mut rt = runtime(dialog);
    click(&mut rt, "p-trigger");
    key(&mut rt, Key::Escape);
    click(&mut rt, "other");
    assert!(rt.state.is_open());
    click(&mut rt, "p-close");
    assert!(!rt.state.is_open());
}

#[test]
fn hover_opened_popover_survives_the_gap_and_closes_when_pointer_leaves_both() {
    let delays = Delays {
        open: Ms(70),
        close: Ms(80),
    };
    let mut rt = runtime(popover::with_delays("p", delays));
    let (x, y) = rt.find("p-trigger").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    rt.frame(0.05);
    assert!(!rt.state.is_open());
    rt.frame(0.03);
    assert!(rt.state.is_open());
    let (px, py) = rt.find("p").unwrap();
    rt.pointer_move(x, y + 18.0);
    rt.frame(0.03);
    rt.pointer_move(px, py);
    rt.frame(0.0);
    rt.frame(0.09);
    assert!(rt.state.is_open());
    rt.pointer_move(2.0, 2.0);
    rt.frame(0.0);
    rt.frame(0.09);
    assert!(!rt.state.is_open());
}

#[test]
fn pressing_a_hover_opened_popover_pins_it_until_explicit_dismissal() {
    let mut rt = runtime(popover::with_delays(
        "p",
        Delays {
            open: Ms(20),
            close: Ms(25),
        },
    ));
    let (x, y) = rt.find("p-trigger").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    rt.frame(0.04);
    assert_eq!(rt.state.reason(), Reason::TriggerHover);
    click(&mut rt, "p-trigger");
    rt.pointer_move(5.0, 5.0);
    rt.frame(0.0);
    rt.frame(0.04);
    assert!(rt.state.is_open());
    key(&mut rt, Key::Escape);
    assert!(!rt.state.is_open());
}

#[test]
fn escape_targets_the_open_popover_before_its_parent_dialog() {
    struct Nested {
        outer: Popup,
        inner: Popup,
    }

    fn view(state: &Nested, _: &mut Cx<Nested>) -> El {
        let mut root = col().size(400.0, 320.0).child(state.outer.trigger(
            el().label("Open outer").size(80.0, 32.0),
            |s: &mut Nested| &mut s.outer,
        ));
        if state.outer.is_open() {
            let mut panel = col().size(250.0, 180.0).child(state.inner.trigger(
                el().label("Open inner").size(80.0, 32.0),
                |s: &mut Nested| &mut s.inner,
            ));
            if state.inner.is_open() {
                panel = panel.child(
                    state
                        .inner
                        .surface(el().size(100.0, 40.0), |s: &mut Nested| &mut s.inner),
                );
            }
            root = root.child(state.outer.surface(panel, |s: &mut Nested| &mut s.outer));
        }
        crate::overlay::root(root)
    }

    let mut rt = Runtime::new(
        Nested {
            outer: dialog::new("parent").initial_focus("child-trigger"),
            inner: popover::new("child"),
        },
        view,
        (400.0, 320.0),
        Env::default(),
    );
    rt.frame(0.0);
    for k in [Key::Tab, Key::Enter, Key::Enter] {
        rt.key(KeyEvent::from(k));
        rt.frame(0.0);
    }
    assert!(rt.state.outer.is_open() && rt.state.inner.is_open());
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.0);
    assert!(rt.state.outer.is_open());
    assert!(!rt.state.inner.is_open());
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.0);
    assert!(!rt.state.outer.is_open());
}

#[test]
fn dialog_backdrop_covers_the_viewport_from_a_small_owner() {
    fn view(popup: &Popup, _: &mut Cx<Popup>) -> El {
        let mut owner = col()
            .size(90., 40.)
            .child(popup.trigger(el().label("Open").size(80., 32.), bind));
        if popup.is_open() {
            owner = owner
                .child(popup.backdrop(el()))
                .child(popup.surface(col().size(160., 120.), bind));
        }
        crate::overlay::root(col().size(400., 320.).child(owner))
    }
    let mut rt = Runtime::new(dialog::new("p"), view, (400., 320.), Env::default());
    rt.frame(0.);
    click(&mut rt, "p-trigger");
    assert_eq!(
        rt.presented("p-backdrop").unwrap().0.to_vec(),
        vec![0., 0., 400., 320.]
    );
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn tab_out_of_popover_keeps_the_new_focus_target() {
    let mut rt = runtime(popover::new("p").initial_focus("p-close"));
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.presented_focus_key(), Some("p-close"));
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("p-trigger"));
    assert!(rt.state.is_open());
    key(&mut rt, Key::Tab);
    assert_eq!(rt.presented_focus_key(), Some("other"));
    assert!(!rt.state.is_open());
    assert_eq!(rt.state.reason(), Reason::FocusOut);
}

#[test]
fn escape_on_the_trigger_closes_a_popover_after_tabbing_back() {
    let mut rt = runtime(popover::new("p").initial_focus("p-close"));
    for k in [Key::Tab, Key::Enter, Key::Tab, Key::Escape] {
        key(&mut rt, k);
    }
    assert!(!rt.state.is_open());
    assert_eq!(rt.presented_focus_key(), Some("p-trigger"));
}

#[test]
fn closing_a_pending_hover_open_prevents_late_mount() {
    let mut rt = runtime(popover::with_delays(
        "p",
        Delays {
            open: Ms(60),
            close: Ms(40),
        },
    ));
    let (x, y) = rt.find("p-trigger").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.);
    rt.update(|s, tx| s.close(Reason::Disabled, tx));
    rt.frame(0.1);
    assert!(!rt.state.is_open());
}
